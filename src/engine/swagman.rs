use super::*;
use crate::cards::PassiveRule;
use crate::worker_movement_ops::WorkerMovementLedger;
use crate::worker_relocation::{relocate_worker, PlacementStatus, WorkerRelocationMode};

fn destination(space: Space) -> Option<Space> {
    match space {
        Space::FarmExpansion => Some(Space::GrainSeeds),
        Space::GrainSeeds => Some(Space::FarmExpansion),
        _ => None,
    }
}

impl Action {
    // Lower both steps to ordinary details. Neither one can request another move.
    pub(super) fn swagman_step(&self, space: Space) -> Option<Action> {
        let Detail::WithConstructionPayment { detail, payment } = &self.detail else {
            return None;
        };
        match payment {
            ConstructionPayment::SwagmanBuild => {
                let construction = match detail.as_ref() {
                    Detail::Build { .. } => true,
                    Detail::WithConstructionPayment {
                        detail: build,
                        payment: ConstructionPayment::Rooms { .. },
                    } => matches!(build.as_ref(), Detail::Build { .. }),
                    _ => false,
                };
                if destination(space).is_none() || !construction {
                    return None;
                }
                Some(Action {
                    space,
                    detail: if space == Space::FarmExpansion {
                        detail.as_ref().clone()
                    } else {
                        Detail::None
                    },
                })
            }
            // B150: `space == self.space` is the first-step lowering used by
            // the execution/post-work paths. The follow-up step is carried
            // verbatim in the payment instead of being derived from the
            // destination, and is committed in `commit_work_action` below.
            ConstructionPayment::B150MoveToOther { .. } if space == self.space => {
                crate::cards::per_card_generated::b150::first_step(self)
            }
            ConstructionPayment::B150MoveToOther { .. } => None,
            // C023: `space == self.space` is the first-step lowering (the
            // plain Day Laborer action); the Lessons follow-up is carried
            // verbatim in the payment and committed in
            // `commit_work_action` below.
            ConstructionPayment::JobContractUseLessons { .. } if space == self.space => {
                crate::cards::per_card_generated::c023::first_step(self)
            }
            ConstructionPayment::JobContractUseLessons { .. } => None,
            // Construction payments (Rooms/Renovation) are executed by the
            // ordinary construction path, never lowered to a second step.
            _ => None,
        }
    }
}

impl Game {
    pub(crate) fn offers_swagman(&self, player: usize, space: Space) -> bool {
        self.config.players >= 3
            && destination(space).is_some()
            && self.player_has_passive(player, PassiveRule::Swagman)
    }

    pub(crate) fn is_swagman_arrival(&self, player: usize, space: Space) -> bool {
        self.public
            .round_placement_history
            .last_placement_overall()
            .is_some_and(|p| {
                p.player == player
                    && destination(p.space) == Some(space)
                    && p.status == PlacementStatus::Relocated { target: space }
                    && self.player_has_passive(player, PassiveRule::Swagman)
            })
    }

    pub(crate) fn commit_work_action(&mut self, player: usize, action: &Action) -> Result<()> {
        let from = action.space;
        self.commit_worker_placement(player, from);
        // B150 大規模農家: the combined action carries its follow-up step in
        // the construction-payment wrapper, so it commits here instead of
        // through the A129 destination derivation below.
        if let Some(second) = crate::cards::per_card_generated::b150::second_action(action) {
            return self.commit_b150_second_step(player, from, &second);
        }
        // C023 雇用契約: the combined action carries its Lessons follow-up
        // in the construction-payment wrapper, so it commits here instead
        // of through the A129 destination derivation below.
        if let Some(second) = crate::cards::per_card_generated::c023::second_action(action) {
            return self.commit_c023_second_step(player, from, &second);
        }
        let Some(to) = destination(from) else {
            return Ok(());
        };
        let Some(second) = action.swagman_step(to) else {
            return Ok(());
        };
        if !self.player_has_passive(player, PassiveRule::Swagman) {
            return Err("A129 must be in play".into());
        }
        // Project the two affected stacks, including any existing sharers.
        let mut ledger = WorkerMovementLedger::default();
        for space in [from, to] {
            for token in self.public.space_occupancy_ledger.occupants_of(space) {
                ledger.board_occupants.push((space, token.player));
            }
        }
        ledger
            .move_worker(player, from, to, true)
            .map_err(|e| format!("A129 movement failed: {e:?}"))?;
        let outcome = relocate_worker(
            &mut self.public,
            player,
            from,
            to,
            WorkerRelocationMode::MoveAndVacate {
                ignore_occupancy: true,
            },
        )?;
        self.public
            .space_occupancy_ledger
            .move_latest_worker(from, to, player);
        if outcome.source_vacated == ledger.is_space_occupied(from) {
            return Err("A129 occupancy mismatch".into());
        }
        let before = self.public.players[player].clone();
        let goods = self.public.accumulations.clone();
        let animals = self.public.animal_accumulations.clone();
        self.execute_worker_with_field_gains(&before, &second)?;
        let (transition, _) = self.apply_post_work_card_effects(
            player,
            &second,
            &before,
            PostWorkMode::Commit(false),
            &goods,
            &animals,
        )?;
        if !matches!(transition, Transition::Completed) {
            return Err("unresolved A129 follow-up choice".into());
        }
        Ok(())
    }

    /// B150 大規模農家 (Large-Scale Farmer) second step: pay 1 food, move
    /// the same person from `from` onto the other space of the
    /// Farm Expansion / Major Improvement pair (which must be empty), and
    /// execute `second` there. The first step has already resolved at this
    /// commit boundary (the A129 ordering), so the printed 「その後でもう一方
    /// が空いていれば」 is judged on the post-first-step board. A `second`
    /// carrying its own B150 wrapper is refused: the printed cap is once
    /// per turn, and one combined action is one turn, so the follow-up can
    /// never chain a second move back. Runs on the caller's transactional
    /// clone, so any error here leaves the submitted action unapplied.
    fn commit_b150_second_step(
        &mut self,
        player: usize,
        from: Space,
        second: &Action,
    ) -> Result<()> {
        use crate::cards::per_card_generated::b150;
        if !self.player_has_passive(player, PassiveRule::LargeScaleFarmer) {
            return Err("B150 must be in play".into());
        }
        let to =
            b150::other_space(from).ok_or("B150 requires Farm Expansion or Major Improvement")?;
        if second.space != to {
            return Err("B150 second step must target the other space".into());
        }
        if b150::second_action(second).is_some() {
            return Err("B150 allows at most one move per turn".into());
        }
        let food = self.public.players[player]
            .supply
            .get(crate::model::Good::Food);
        if food < b150::MOVE_FOOD_COST {
            return Err("B150 requires 1 food to move to the other space".into());
        }
        // Project the two affected stacks, including any existing sharers.
        let mut ledger = WorkerMovementLedger::default();
        for space in [from, to] {
            for token in self.public.space_occupancy_ledger.occupants_of(space) {
                ledger.board_occupants.push((space, token.player));
            }
        }
        ledger
            .move_worker(player, from, to, false)
            .map_err(|e| format!("B150 movement failed: {e:?}"))?;
        let outcome = relocate_worker(
            &mut self.public,
            player,
            from,
            to,
            WorkerRelocationMode::MoveAndVacate {
                ignore_occupancy: false,
            },
        )?;
        self.public
            .space_occupancy_ledger
            .move_latest_worker(from, to, player);
        if outcome.source_vacated == ledger.is_space_occupied(from) {
            return Err("B150 occupancy mismatch".into());
        }
        self.public.players[player]
            .supply
            .set(crate::model::Good::Food, food - b150::MOVE_FOOD_COST);
        self.public.card_uses.insert(
            crate::pending::b150_turn_key(
                player,
                self.public.round,
                self.public.workers_placed[player] + 1,
            ),
            1,
        );
        let before = self.public.players[player].clone();
        let goods = self.public.accumulations.clone();
        let animals = self.public.animal_accumulations.clone();
        self.execute_worker_with_field_gains(&before, second)?;
        let (transition, _) = self.apply_post_work_card_effects(
            player,
            second,
            &before,
            PostWorkMode::Commit(false),
            &goods,
            &animals,
        )?;
        if !matches!(transition, Transition::Completed) {
            return Err("unresolved B150 follow-up choice".into());
        }
        Ok(())
    }

    /// C023 雇用契約 (Job Contract) second step: after Day Laborer has
    /// resolved, use the adjacent Lessons space with the same person while
    /// Day Laborer stays occupied by them. Both spaces must have been
    /// unoccupied for the printed permission: Day Laborer by the placement
    /// just committed, Lessons by the `ignore_occupancy: false` dual
    /// relocation below (the first step cannot occupy Lessons, so judging
    /// it here is the same board the printed 「両方とも未占有」 describes).
    /// A `second` carrying its own C023 wrapper is refused: one combined
    /// action is one person's turn, so the Lessons step can never chain
    /// into another dual use. Runs on the caller's transactional clone, so
    /// any error here leaves the submitted action unapplied.
    fn commit_c023_second_step(
        &mut self,
        player: usize,
        from: Space,
        second: &Action,
    ) -> Result<()> {
        use crate::cards::per_card_generated::c023;
        if !self.player_has_passive(player, PassiveRule::JobContract) {
            return Err("C023 must be in play".into());
        }
        if from != c023::FIRST_SPACE {
            return Err("C023 requires Day Laborer as the first space".into());
        }
        if second.space != c023::SECOND_SPACE {
            return Err("C023 second step must target Lessons".into());
        }
        if c023::second_action(second).is_some() {
            return Err("C023 second step cannot chain another dual use".into());
        }
        // Project the two affected stacks, including any existing occupants.
        let mut ledger = WorkerMovementLedger::default();
        for space in [from, second.space] {
            for token in self.public.space_occupancy_ledger.occupants_of(space) {
                ledger.board_occupants.push((space, token.player));
            }
        }
        ledger
            .use_second_space_keeping_origin(player, from, second.space, false)
            .map_err(|e| format!("C023 dual-space use failed: {e:?}"))?;
        let outcome = relocate_worker(
            &mut self.public,
            player,
            from,
            second.space,
            WorkerRelocationMode::DualSpaceKeepOccupied {
                ignore_occupancy: false,
            },
        )?;
        // The same worker now also stands on Lessons in the occupancy
        // ledger (Day Laborer's token stays), mirroring the dual occupant
        // counts `relocate_worker` just recorded.
        let token_kind = self
            .public
            .space_occupancy_ledger
            .occupants_of(from)
            .iter()
            .rev()
            .find(|token| token.player == player)
            .map(|token| token.kind.clone())
            .ok_or("C023 occupancy mismatch")?;
        self.public.space_occupancy_ledger.record_validated_worker(
            second.space,
            player,
            token_kind,
        );
        if outcome.source_vacated
            || !ledger.is_space_occupied(from)
            || !ledger.is_space_occupied(second.space)
        {
            return Err("C023 occupancy mismatch".into());
        }
        let before = self.public.players[player].clone();
        let goods = self.public.accumulations.clone();
        let animals = self.public.animal_accumulations.clone();
        self.execute_worker_with_field_gains(&before, second)?;
        let (transition, _) = self.apply_post_work_card_effects(
            player,
            second,
            &before,
            PostWorkMode::Commit(false),
            &goods,
            &animals,
        )?;
        if !matches!(transition, Transition::Completed) {
            return Err("unresolved C023 follow-up choice".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Config;

    fn setup() -> Game {
        let set = crate::cards::card_set_for_game(3, true);
        assert!(set.definition("A129").is_some());
        let mut hands = vec![vec!["A129".to_owned()], vec![], vec![]];
        use crate::cards::CardKind;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && c.id != "A129")
                .map(|c| c.id.clone());
            let count = if kind == CardKind::Occupation { 6 } else { 7 };
            hands[0].extend(ids.by_ref().take(count));
            hands[1].extend(ids.by_ref().take(7));
            hands[2].extend(ids.take(7));
        }
        let config = Config {
            players: 3,
            ..Config::default()
        };
        let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A129".into(),
            },
        })
        .unwrap();
        game
    }

    #[test]
    fn a129_occupied_destination_both_directions() {
        for from in [Space::FarmExpansion, Space::GrainSeeds] {
            let mut game = setup();
            let to = destination(from).unwrap();
            let action = Action {
                space: from,
                detail: Detail::WithConstructionPayment {
                    detail: Box::new(Detail::Build {
                        rooms: vec![],
                        stables: vec![2],
                    }),
                    payment: ConstructionPayment::SwagmanBuild,
                },
            };
            game.public.players[1].supply.wood = 2;
            assert!(game.apply(action.clone()).is_err());
            game.apply(action.swagman_step(to).unwrap()).unwrap();
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            let before = game.public.clone();
            assert!(game.apply(action.clone()).is_err());
            assert_eq!(game.public, before);
            game.public.players[0].supply.wood = 2;
            game.apply(action).unwrap();
            let p = &game.public;
            assert_eq!(p.players[0].supply.grain, 1);
            assert_eq!(p.players[0].supply.wood, 0);
            assert_eq!(p.workers_placed[0], 2);
            assert_eq!(p.active_player, 1);
            assert!(!p.used.contains(&from));
            assert_eq!(p.space_occupants[&to], 2);
            assert_eq!(p.space_occupant_owner[&to], 1);
            assert_eq!(p.space_occupancy_ledger.occupant_count(to), 2);
            assert!(!p.space_occupancy_ledger.is_occupied(from));
            assert!(game.is_swagman_arrival(0, to));
            game.validate().unwrap();
        }
    }
}
