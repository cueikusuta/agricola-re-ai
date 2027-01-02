use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RenovateCost};
use crate::model::{Player, Space};
use crate::pending::{PendingDecision, PendingKind};
use crate::turn_flow_ops::GrantedActionKind;

/// Hash-visible per-game receipt recording that B088 itself executed a free
/// renovation during the current play. Consumed by the post-play or
/// returning-home follow-up scan so unrelated house changes cannot grant fences.
pub(crate) const RENOVATION_RECEIPT_KEY: &str = "B088:renovated";

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B088".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayRenovate {
            cost: RenovateCost::FreeBuildingResources,
            optional: false,
            target_house: None,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// The two-room condition gates the effect, never the occupation itself.
/// Returns `true` only when B088 itself successfully renovated the house.
pub(crate) fn renovate(player: &mut Player) -> Result<bool, String> {
    let cost = RenovateCost::FreeBuildingResources;
    if player.rooms() == 2 && crate::engine::can_renovate_with_cost(player, cost, None) {
        crate::engine::renovate_with_cost(player, cost, None)?;
        return Ok(true);
    }
    Ok(false)
}

/// Build the optional normal-cost Build Fences decision offered immediately
/// after B088's own free renovation succeeds.
pub(crate) fn fence_offer(
    owner_id: usize,
    trigger_space: Space,
    context: serde_json::Value,
) -> PendingDecision {
    PendingDecision::new(
        0,
        owner_id,
        PendingKind::GrantedAction {
            source_card: "B088".to_owned(),
            action: GrantedActionKind::BuildFences,
            trigger_space,
            optional: true,
        },
        String::new(),
        context,
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cards::{card_set_for_game, verified_band_a_cards, verified_basic_card_set, CardSet};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Tile};
    use crate::pending::{Continuation, PendingResolution, Transition};
    use crate::returning_home::{
        is_d097_free_occupation_offer, is_night_school_b088_fences, is_night_school_paper_maker,
        night_school_choices,
    };

    const ID: &str = "B088";

    fn game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let defn = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == ID)
            .unwrap_or_else(|| panic!("{ID} must be registered through the per-card chain"));
        set.definitions.push(defn);

        let mut hand0: Vec<String> = vec![ID.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != ID {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B088 scenario game setup")
    }

    fn inert_card(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn d097_game(include_b109: bool) -> Game {
        let pool = card_set_for_game(2, true);
        let featured: Vec<&str> = if include_b109 {
            vec!["D097", ID, "B109"]
        } else {
            vec!["D097", ID]
        };
        let mut definitions = Vec::new();
        let mut hand0 = Vec::new();
        for id in featured {
            let def = pool
                .definition(id)
                .unwrap_or_else(|| panic!("{id} must be in the 2-player card pool"))
                .clone();
            definitions.push(def);
            hand0.push(id.to_owned());
        }
        for index in hand0.len()..7 {
            let id = format!("B088_INERT_OCC_0_{index}");
            definitions.push(inert_card(id.clone(), CardKind::Occupation));
            hand0.push(id);
        }
        for index in 0..7 {
            let id = format!("B088_INERT_MIN_0_{index}");
            definitions.push(inert_card(id.clone(), CardKind::MinorImprovement));
            hand0.push(id);
        }
        let mut hand1 = Vec::new();
        for index in 0..7 {
            let id = format!("B088_INERT_OCC_1_{index}");
            definitions.push(inert_card(id.clone(), CardKind::Occupation));
            hand1.push(id);
        }
        for index in 0..7 {
            let id = format!("B088_INERT_MIN_1_{index}");
            definitions.push(inert_card(id.clone(), CardKind::MinorImprovement));
            hand1.push(id);
        }
        let set = CardSet { definitions };
        set.validate(2).expect("B088/D097 scenario set validates");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 88,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B088/D097 game setup")
    }

    fn work(game: &mut Game, space: Space, detail: Detail) -> Transition {
        game.apply_with_decisions(Action { space, detail })
            .unwrap_or_else(|err| panic!("{space:?}: {err}"))
    }

    pub(crate) fn reach_d097_offer(with_wood: bool, include_b109: bool) -> Game {
        reach_d097_offer_with(with_wood, include_b109, |_| {})
    }

    fn reach_d097_offer_with(
        with_wood: bool,
        include_b109: bool,
        setup: impl FnOnce(&mut Game),
    ) -> Game {
        let mut game = d097_game(include_b109);
        setup(&mut game);
        if include_b109 {
            // Round 1: play B109 (free), take food.
            assert_eq!(
                work(
                    &mut game,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "B109".into(),
                    },
                ),
                Transition::Completed
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 2: gather wood (6 from Forest) before playing D097 so B109 can fire.
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::GrainSeeds
                },
                Detail::None,
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 3: play D097 (costs 1 food); decline B109 so wood stays intact.
            let paused = work(
                &mut game,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D097".into(),
                },
            );
            if with_wood {
                assert!(matches!(paused, Transition::Paused(_)));
                assert_eq!(
                    game.resolve_pending_and_resume(PendingResolution::Custom {
                        payload: serde_json::json!({ "confirmed": false }),
                    })
                    .unwrap(),
                    Transition::Completed
                );
            } else {
                assert_eq!(paused, Transition::Completed);
            }
            work(&mut game, Space::ClayPit, Detail::None);
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::GrainSeeds
                },
                Detail::None,
            );
            work(&mut game, Space::ReedBank, Detail::None);
        } else {
            // Round 1: play D097 (first occupation is free), take food.
            assert_eq!(
                work(
                    &mut game,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D097".into(),
                    },
                ),
                Transition::Completed
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 2: gather wood (6 from Forest) or stay at 0 wood.
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::GrainSeeds
                },
                Detail::None,
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 3: gather 3 more wood (total 9) or keep 0 wood.
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::GrainSeeds
                },
                Detail::None,
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
        }
        // Round 4: last worker triggers the harvest-start D097 offer.
        work(&mut game, Space::DayLaborer, Detail::None);
        work(&mut game, Space::ClayPit, Detail::None);
        let paused = work(&mut game, Space::Fishing, Detail::None);
        if matches!(paused, Transition::Completed) {
            let final_turn = work(&mut game, Space::ReedBank, Detail::None);
            assert!(matches!(final_turn, Transition::Paused(_)));
        }
        let pending = game.pending().expect("Round 4 D097 offer");
        assert!(is_d097_free_occupation_offer(pending));
        assert_eq!(pending.player, 0);
        game
    }

    fn choose_b088(game: &Game) -> PendingResolution {
        let pending = game.pending().expect("D097 offer");
        let index = night_school_choices(pending)
            .expect("D097 choices")
            .iter()
            .position(|choice| choice.card_id == ID)
            .expect("B088 must be a legal D097 choice");
        PendingResolution::Custom {
            payload: serde_json::json!({ "action": "choose_option", "index": index }),
        }
    }

    fn play(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: ID.into() },
        })
        .unwrap()
    }

    #[test]
    fn b088_free_renovation_survives_unavailable_fencing() {
        for (house, expected) in [(House::Wood, House::Clay), (House::Clay, House::Stone)] {
            let mut game = game();
            game.public.players[0].house = house;
            assert_eq!(play(&mut game), Transition::Completed);
            assert_eq!(game.public.players[0].house, expected);
            assert!(!game
                .public
                .card_uses_game
                .contains_key(RENOVATION_RECEIPT_KEY));
            assert!(!game.has_pending());
        }
    }

    #[test]
    fn b088_no_fences_without_renovation() {
        for case in 0..3 {
            let mut game = game();
            let owner = &mut game.public.players[0];
            owner.supply.wood = 6;
            match case {
                0 => owner.house = House::Stone,
                1 => owner.farm[1].tile = Tile::Room,
                _ => owner.renovation_forbidden = true,
            }
            let house = owner.house;
            assert_eq!(play(&mut game), Transition::Completed);
            assert_eq!(game.public.players[0].house, house);
            assert_eq!(game.public.players[0].supply.wood, 6);
            assert!(!game
                .public
                .card_uses_game
                .contains_key(RENOVATION_RECEIPT_KEY));
            assert!(!game.has_pending());
        }
    }

    #[test]
    fn b088_receipt_gates_offer_not_unrelated_house_change() {
        let mut game = game();
        let card = card_definition();
        let mut empty_uses = std::collections::BTreeMap::new();
        let owner = &mut game.public.players[0];
        owner.supply.wood = 6;
        owner.house = House::Clay;
        assert!(crate::on_play_real_actions::post_play_offer(
            &card,
            &mut empty_uses,
            owner,
            Space::Lessons,
            0,
            0,
        )
        .is_none());

        empty_uses.insert(RENOVATION_RECEIPT_KEY.to_owned(), 1);
        assert!(crate::on_play_real_actions::post_play_offer(
            &card,
            &mut empty_uses,
            owner,
            Space::Lessons,
            0,
            0,
        )
        .is_some());
        assert!(
            !empty_uses.contains_key(RENOVATION_RECEIPT_KEY),
            "consuming the receipt must prevent a duplicate offer"
        );
        assert!(crate::on_play_real_actions::post_play_offer(
            &card,
            &mut empty_uses,
            owner,
            Space::Lessons,
            0,
            0,
        )
        .is_none());
    }

    #[test]
    fn b088_resume_paid_multi_cell_or_decline_once() {
        let mut game = game();
        let config = game.config.clone();
        let cards = game.card_set.as_ref().clone();
        let hands = game.log.initial_hands.clone();
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::ReedBank,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert!(matches!(play(&mut game), Transition::Paused(_)));
        assert!(!game
            .public
            .card_uses_game
            .contains_key(RENOVATION_RECEIPT_KEY));
        let saved = serde_json::to_string(&game).unwrap();
        for build in [false, true] {
            let mut resumed: Game = serde_json::from_str(&saved).unwrap();
            let detail = build.then(|| Detail::Fence {
                pastures: vec![vec![13, 14]],
            });
            assert_eq!(
                resumed
                    .resolve_pending_and_resume(PendingResolution::GrantedAction { detail })
                    .unwrap(),
                Transition::Completed
            );
            let owner = &resumed.public.players[0];
            assert_eq!(owner.house, House::Clay);
            assert_eq!(owner.supply.wood, if build { 0 } else { 6 });
            assert_eq!(owner.fences.len(), if build { 6 } else { 0 });
            assert!(!resumed.has_pending());
            assert_eq!(resumed.public.active_player, 1);
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                cards.clone(),
                hands.clone(),
                Some(0),
                &resumed.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, resumed.public);
        }
    }

    #[test]
    fn b088_d097_harvest_start_free_occupation_accept_decline_replay() {
        let mut game = reach_d097_offer(true, false);
        let config = game.config.clone();
        let cards = game.card_set.as_ref().clone();
        let hands = game.log.initial_hands.clone();
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let reed_before = game.public.players[0].supply.get(Good::Reed);
        let clay_before = game.public.players[0].supply.get(Good::Clay);
        assert!(wood_before >= 6);
        let choice = choose_b088(&game);
        assert!(matches!(
            game.resolve_pending_and_resume(choice).unwrap(),
            Transition::Paused(_)
        ));
        let pending = game.pending().expect("B088 fences after D097 renovation");
        assert!(is_night_school_b088_fences(pending));
        assert!(matches!(
            pending.continuation,
            Continuation::ReturningHome(_)
        ));
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_before);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), reed_before);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), clay_before);
        assert!(!game
            .public
            .card_uses_game
            .contains_key(RENOVATION_RECEIPT_KEY));
        let saved = game.save_json().expect("save while paused at B088 fences");

        for build in [false, true] {
            let mut resumed = Game::load_json(&saved).expect("load paused B088 fences");
            assert_eq!(resumed.state_hash(), game.state_hash());
            let detail = build.then(|| Detail::Fence {
                pastures: vec![vec![13, 14]],
            });
            assert_eq!(
                resumed
                    .resolve_pending_and_resume(PendingResolution::GrantedAction { detail })
                    .unwrap(),
                Transition::Completed
            );
            let owner = &resumed.public.players[0];
            assert_eq!(owner.house, House::Clay);
            assert_eq!(
                owner.supply.get(Good::Wood),
                wood_before - if build { 6 } else { 0 }
            );
            assert_eq!(owner.fences.len(), if build { 6 } else { 0 });
            assert_eq!(owner.begging, 1, "only D097's on-play begging marker");
            assert_eq!(resumed.public.round, 5);
            assert!(!resumed.has_pending());
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                cards.clone(),
                hands.clone(),
                Some(0),
                &resumed.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, resumed.public);
        }
    }

    #[test]
    fn b088_d097_no_fences_without_renovation_or_wood() {
        // Without wood: renovates for free, no fence offer, advances to round 5.
        let mut no_wood = reach_d097_offer(false, false);
        let choice = choose_b088(&no_wood);
        assert_eq!(
            no_wood.resolve_pending_and_resume(choice).unwrap(),
            Transition::Completed
        );
        assert_eq!(no_wood.public.players[0].house, House::Clay);
        assert_eq!(no_wood.public.players[0].fences.len(), 0);
        assert_eq!(no_wood.public.round, 5);
        assert!(!no_wood.has_pending());
        assert!(!no_wood
            .public
            .card_uses_game
            .contains_key(RENOVATION_RECEIPT_KEY));

        // With 3 rooms or Stone house (set before any action so pending hash stays valid):
        // no renovation and no fence offer.
        for case in 0..2 {
            let mut game = reach_d097_offer_with(true, false, |g| {
                if case == 0 {
                    g.public.players[0].farm[1].tile = Tile::Room;
                } else {
                    g.public.players[0].house = House::Stone;
                }
            });
            let wood_before = game.public.players[0].supply.get(Good::Wood);
            let house_before = game.public.players[0].house;
            let choice = choose_b088(&game);
            assert_eq!(
                game.resolve_pending_and_resume(choice).unwrap(),
                Transition::Completed
            );
            assert_eq!(game.public.players[0].house, house_before);
            assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_before);
            assert_eq!(game.public.players[0].fences.len(), 0);
            assert_eq!(game.public.round, 5);
            assert!(!game.has_pending());
        }
    }

    #[test]
    fn b088_d097_with_b109_paper_maker_chain() {
        for accept_b109 in [false, true] {
            let mut game = reach_d097_offer(true, true);
            let config = game.config.clone();
            let cards = game.card_set.as_ref().clone();
            let hands = game.log.initial_hands.clone();
            let wood_before = game.public.players[0].supply.get(Good::Wood);
            let choice = choose_b088(&game);
            assert!(matches!(
                game.resolve_pending_and_resume(choice).unwrap(),
                Transition::Paused(_)
            ));
            let b109_pending = game.pending().expect("B109 pauses before B088 fences");
            assert!(is_night_school_paper_maker(b109_pending));
            assert_eq!(game.public.players[0].house, House::Wood);
            assert!(matches!(
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": accept_b109 }),
                })
                .unwrap(),
                Transition::Paused(_)
            ));
            assert_eq!(game.public.players[0].house, House::Clay);
            let fence_pending = game.pending().expect("B088 fences follow B109");
            assert!(is_night_school_b088_fences(fence_pending));
            let expected_wood_after_b109 = wood_before - u32::from(accept_b109);
            assert_eq!(
                game.public.players[0].supply.get(Good::Wood),
                expected_wood_after_b109
            );
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::GrantedAction {
                    detail: Some(Detail::Fence {
                        pastures: vec![vec![13, 14]],
                    }),
                })
                .unwrap(),
                Transition::Completed
            );
            assert_eq!(
                game.public.players[0].supply.get(Good::Wood),
                expected_wood_after_b109 - 6
            );
            assert_eq!(game.public.players[0].fences.len(), 6);
            assert_eq!(game.public.round, 5);
            let replay = Game::replay_with_setup_and_start_player(
                config,
                cards,
                hands,
                Some(0),
                &game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, game.public);
        }

        // Negative case: 3-room house -> B109 resolves -> NO B088 fence offer.
        let mut no_reno = reach_d097_offer_with(true, true, |g| {
            g.public.players[0].farm[1].tile = Tile::Room;
        });
        let choice = choose_b088(&no_reno);
        assert!(matches!(
            no_reno.resolve_pending_and_resume(choice).unwrap(),
            Transition::Paused(_)
        ));
        assert!(no_reno.pending().is_some_and(is_night_school_paper_maker));
        assert_eq!(
            no_reno
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(no_reno.public.players[0].house, House::Wood);
        assert_eq!(no_reno.public.players[0].fences.len(), 0);
        assert_eq!(no_reno.public.round, 5);
        assert!(!no_reno.has_pending());
    }

    #[test]
    fn b088_d097_headless_default_declines_optional_fences() {
        let mut game = reach_d097_offer(true, false);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let choice = choose_b088(&game);
        assert!(matches!(
            game.resolve_pending_and_resume(choice).unwrap(),
            Transition::Paused(_)
        ));
        let default = game
            .pending()
            .expect("B088 fences")
            .headless_default_resolution()
            .expect("optional fences have a decline default");
        assert_eq!(default, PendingResolution::GrantedAction { detail: None });
        assert_eq!(
            game.resolve_pending_and_resume(default).unwrap(),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_before);
        assert_eq!(game.public.players[0].fences.len(), 0);
        assert_eq!(game.public.round, 5);
    }
    fn scenario_game_with_cards(
        occupations: &[&str],
        minors: &[&str],
        seat1_occupations: &[&str],
    ) -> Game {
        let pool = card_set_for_game(2, true);
        let mut definitions = Vec::new();
        let mut hand0 = Vec::new();
        for id in occupations.iter().chain(minors.iter()) {
            let def = pool
                .definition(id)
                .unwrap_or_else(|| panic!("{id} must be in the 2-player card pool"))
                .clone();
            definitions.push(def);
            hand0.push((*id).to_owned());
        }
        for index in occupations.len()..7 {
            let id = format!("B088_SCEN_OCC_0_{index}");
            definitions.push(inert_card(id.clone(), CardKind::Occupation));
            hand0.push(id);
        }
        for index in minors.len()..7 {
            let id = format!("B088_SCEN_MIN_0_{index}");
            definitions.push(inert_card(id.clone(), CardKind::MinorImprovement));
            hand0.push(id);
        }
        let mut hand1 = Vec::new();
        for id in seat1_occupations {
            let def = pool
                .definition(id)
                .unwrap_or_else(|| panic!("{id} must be in the 2-player card pool"))
                .clone();
            definitions.push(def);
            hand1.push((*id).to_owned());
        }
        for index in seat1_occupations.len()..7 {
            let id = format!("B088_SCEN_OCC_1_{index}");
            definitions.push(inert_card(id.clone(), CardKind::Occupation));
            hand1.push(id);
        }
        for index in 0..7 {
            let id = format!("B088_SCEN_MIN_1_{index}");
            definitions.push(inert_card(id.clone(), CardKind::MinorImprovement));
            hand1.push(id);
        }
        let set = CardSet { definitions };
        set.validate(2).expect("B088 renovation-trigger set validates");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 88,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B088 renovation-trigger game setup")
    }

    pub(crate) fn reach_d097_offer_with_renovation_triggers(
        with_wood: bool,
        include_b109: bool,
    ) -> Game {
        reach_d097_offer_with_renovation_triggers_setup(with_wood, include_b109, &[], |_| {})
    }

    fn reach_d097_offer_with_renovation_triggers_setup(
        with_wood: bool,
        include_b109: bool,
        seat1_occupations: &[&str],
        setup: impl FnOnce(&mut Game),
    ) -> Game {
        let occupations: Vec<&str> = if include_b109 {
            vec!["D097", ID, "B109"]
        } else {
            vec!["D097", ID]
        };
        let mut game = scenario_game_with_cards(&occupations, &["D081", "B016"], seat1_occupations);
        setup(&mut game);
        if include_b109 {
            assert!(with_wood, "B109 scenario expects wood for fencing");
            // Round 1: play B109 (free), gather 3 wood.
            assert_eq!(
                work(
                    &mut game,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "B109".into(),
                    },
                ),
                Transition::Completed
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::Forest, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 2: play D081 via MeetingPlace (1 wood), take DayLaborer (+2 food).
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D081".into(),
                },
            );
            if seat1_occupations.contains(&"E154") {
                work(
                    &mut game,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "E154".into(),
                    },
                );
            } else {
                work(&mut game, Space::ClayPit, Detail::None);
            }
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 3: play D097 (1 food), decline B109; play B016 (1 wood).
            let paused = work(
                &mut game,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D097".into(),
                },
            );
            assert!(matches!(paused, Transition::Paused(_)));
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                })
                .unwrap(),
                Transition::Completed
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B016".into(),
                },
            );
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 4: Forest accumulated 9 wood -> total 10 wood; harvest start fires D097.
            work(&mut game, Space::Forest, Detail::None);
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::DayLaborer, Detail::None);
            let offered = work(&mut game, Space::ReedBank, Detail::None);
            assert!(matches!(offered, Transition::Paused(_)));
        } else {
            // Round 1: play D097 (free), gather 3 wood.
            assert_eq!(
                work(
                    &mut game,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "D097".into(),
                    },
                ),
                Transition::Completed
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::Forest, Detail::None);
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 2: play D081 via MeetingPlace (1 wood).
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D081".into(),
                },
            );
            if seat1_occupations.contains(&"E154") {
                work(
                    &mut game,
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "E154".into(),
                    },
                );
            } else {
                work(&mut game, Space::ClayPit, Detail::None);
            }
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::DayLaborer
                },
                Detail::None,
            );
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 3: play B016 via MeetingPlace (1 wood).
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B016".into(),
                },
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::DayLaborer
                },
                Detail::None,
            );
            work(&mut game, Space::ReedBank, Detail::None);
            // Round 4: seat 1 takes final worker so active_player == 1 at D097 offer.
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::ClayPit, Detail::None);
            work(&mut game, Space::GrainSeeds, Detail::None);
            let offered = work(&mut game, Space::ReedBank, Detail::None);
            assert!(matches!(offered, Transition::Paused(_)));
        }
        assert_eq!(game.public.active_player, 1);
        let pending = game.pending().expect("D097 offer");
        assert!(is_d097_free_occupation_offer(pending));
        assert_eq!(pending.player, 0);
        game
    }

    fn resolve_d081_b016_order(
        game: &mut Game,
        save_and_reload: bool,
        stable_cell: Option<usize>,
    ) -> Transition {
        if save_and_reload {
            let saved = game.save_json().expect("save at ChooseTriggerOrder");
            *game = Game::load_json(&saved).expect("load at ChooseTriggerOrder");
        }
        let pending = game.pending().expect("ChooseTriggerOrder after B088").clone();
        let PendingKind::ChooseTriggerOrder { site, triggers, .. } = &pending.kind else {
            panic!("expected ChooseTriggerOrder, got {:?}", pending.kind);
        };
        assert_eq!(*site, crate::registry::EventKind::ClayConstruction);
        assert_eq!(triggers.len(), 2);
        let index = |id: &str| {
            triggers
                .iter()
                .position(|(card, _, _)| card == id)
                .unwrap_or_else(|| panic!("{id} missing from triggers: {triggers:?}"))
        };
        let order = vec![index("B016"), index("D081")];
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: order,
            })
            .unwrap(),
            Transition::Paused(_)
        ));
        if save_and_reload {
            let saved = game.save_json().expect("save at B016 stable offer");
            *game = Game::load_json(&saved).expect("load at B016 stable offer");
        }
        let b016 = game.pending().expect("B016 stable offer");
        assert!(matches!(
            &b016.kind,
            PendingKind::AfterRenovationBuildStable { source_card, free_stables: 1, .. }
                if source_card == "B016"
        ));
        game.resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable {
            cell: stable_cell,
        })
        .unwrap()
    }

    #[test]
    fn b088_d097_fires_d081_and_b016_before_fences_and_replays() {
        for (stable_cell, build_fences) in [(Some(2), true), (None, false), (Some(2), false)] {
            let mut game = reach_d097_offer_with_renovation_triggers(true, false);
            let config = game.config.clone();
            let cards = game.card_set.as_ref().clone();
            let hands = game.log.initial_hands.clone();
            let wood_before = game.public.players[0].supply.get(Good::Wood);
            let stone_before = game.public.players[0].supply.get(Good::Stone);
            let choice = choose_b088(&game);
            assert!(matches!(
                game.resolve_pending_and_resume(choice).unwrap(),
                Transition::Paused(_)
            ));
            assert_eq!(game.public.players[0].house, House::Clay);
            assert!(matches!(
                resolve_d081_b016_order(&mut game, true, stable_cell),
                Transition::Paused(_)
            ));
            let fence_pending = game.pending().expect("B088 fences follow D081/B016");
            assert!(is_night_school_b088_fences(fence_pending));
            assert_eq!(
                game.public.players[0].supply.get(Good::Stone),
                stone_before + 1
            );
            assert_eq!(game.public.players[0].farm[2].stable, stable_cell.is_some());
            assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_before);
            let saved = game.save_json().expect("save at B088 fences");
            let mut resumed = Game::load_json(&saved).expect("load at B088 fences");
            let detail = build_fences.then(|| Detail::Fence {
                pastures: vec![vec![13, 14]],
            });
            assert_eq!(
                resumed
                    .resolve_pending_and_resume(PendingResolution::GrantedAction { detail })
                    .unwrap(),
                Transition::Completed
            );
            let owner = &resumed.public.players[0];
            assert_eq!(owner.house, House::Clay);
            assert_eq!(owner.supply.get(Good::Stone), stone_before + 1);
            assert_eq!(owner.farm[2].stable, stable_cell.is_some());
            assert_eq!(
                owner.supply.get(Good::Wood),
                wood_before - if build_fences { 6 } else { 0 }
            );
            assert_eq!(owner.fences.len(), if build_fences { 6 } else { 0 });
            assert_eq!(resumed.public.round, 5);
            let replay = Game::replay_with_setup_and_start_player(
                config,
                cards,
                hands,
                Some(0),
                &resumed.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, resumed.public);
        }

        // Without wood (!can_fence): D081 and B016 still fire once before round 5.
        let mut no_wood = reach_d097_offer_with_renovation_triggers(false, false);
        let config = no_wood.config.clone();
        let cards = no_wood.card_set.as_ref().clone();
        let hands = no_wood.log.initial_hands.clone();
        let stone_before = no_wood.public.players[0].supply.get(Good::Stone);
        let choice = choose_b088(&no_wood);
        assert!(matches!(
            no_wood.resolve_pending_and_resume(choice).unwrap(),
            Transition::Paused(_)
        ));
        assert_eq!(
            resolve_d081_b016_order(&mut no_wood, true, Some(2)),
            Transition::Completed
        );
        assert_eq!(no_wood.public.players[0].house, House::Clay);
        assert_eq!(no_wood.public.players[0].supply.get(Good::Stone), stone_before + 1);
        assert!(no_wood.public.players[0].farm[2].stable);
        assert_eq!(no_wood.public.players[0].fences.len(), 0);
        assert_eq!(no_wood.public.round, 5);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            cards,
            hands,
            Some(0),
            &no_wood.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, no_wood.public);
    }

    #[test]
    fn b088_d097_b109_chain_preserves_pre_renovation_snapshot_for_d081_and_b016() {
        for accept_b109 in [false, true] {
            let mut game = reach_d097_offer_with_renovation_triggers(true, true);
            let config = game.config.clone();
            let cards = game.card_set.as_ref().clone();
            let hands = game.log.initial_hands.clone();
            let wood_before = game.public.players[0].supply.get(Good::Wood);
            let stone_before = game.public.players[0].supply.get(Good::Stone);
            let choice = choose_b088(&game);
            assert!(matches!(
                game.resolve_pending_and_resume(choice).unwrap(),
                Transition::Paused(_)
            ));
            let saved_at_b109 = game.save_json().expect("save at B109");
            let mut missing_snapshot = Game::load_json(&saved_at_b109).unwrap();
            missing_snapshot
                .pending
                .as_mut()
                .unwrap()
                .context
                .as_object_mut()
                .unwrap()
                .remove("b088_previous_player");
            assert!(missing_snapshot
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": accept_b109 }),
                })
                .is_err());

            game = Game::load_json(&saved_at_b109).expect("load at B109");
            assert!(is_night_school_paper_maker(game.pending().unwrap()));
            assert_eq!(game.public.players[0].house, House::Wood);
            assert!(matches!(
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": accept_b109 }),
                })
                .unwrap(),
                Transition::Paused(_)
            ));
            assert_eq!(game.public.players[0].house, House::Clay);
            assert!(matches!(
                resolve_d081_b016_order(&mut game, true, Some(2)),
                Transition::Paused(_)
            ));
            let fence_pending = game.pending().expect("B088 fences follow B109/D081/B016");
            assert!(is_night_school_b088_fences(fence_pending));
            let expected_wood = wood_before - u32::from(accept_b109);
            assert_eq!(game.public.players[0].supply.get(Good::Wood), expected_wood);
            assert_eq!(
                game.public.players[0].supply.get(Good::Stone),
                stone_before + 1
            );
            assert!(game.public.players[0].farm[2].stable);
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::GrantedAction {
                    detail: Some(Detail::Fence {
                        pastures: vec![vec![13, 14]],
                    }),
                })
                .unwrap(),
                Transition::Completed
            );
            assert_eq!(
                game.public.players[0].supply.get(Good::Wood),
                expected_wood - 6
            );
            assert_eq!(game.public.players[0].fences.len(), 6);
            assert_eq!(game.public.players[0].supply.get(Good::Stone), stone_before + 1);
            assert_eq!(game.public.round, 5);
            let replay = Game::replay_with_setup_and_start_player(
                config,
                cards,
                hands,
                Some(0),
                &game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, game.public);
        }
    }

    #[test]
    fn b088_d097_clay_to_stone_and_e154_and_three_rooms_negative() {
        let mut game =
            reach_d097_offer_with_renovation_triggers_setup(true, false, &["E154"], |g| {
                g.public.players[0].house = House::Clay;
                g.public.players[1].house = House::Stone;
            });
        let p0_stone_before = game.public.players[0].supply.get(Good::Stone);
        let p1_food_before = game.public.players[1].supply.get(Good::Food);
        let choice = choose_b088(&game);
        assert!(matches!(
            game.resolve_pending_and_resume(choice).unwrap(),
            Transition::Paused(_)
        ));
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            p1_food_before + 2,
            "E154 must fire once for seat 0's D097/B088 Clay->Stone renovation"
        );
        assert!(matches!(
            resolve_d081_b016_order(&mut game, false, None),
            Transition::Paused(_)
        ));
        assert!(is_night_school_b088_fences(game.pending().unwrap()));
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            p0_stone_before + 1
        );
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
                .unwrap(),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].house, House::Stone);
        assert_eq!(game.public.round, 5);

        // Negative case: 3-room house -> no D081, no B016, no E154, no fences.
        let mut three_rooms =
            reach_d097_offer_with_renovation_triggers_setup(true, false, &["E154"], |g| {
                g.public.players[0].farm[1].tile = Tile::Room;
                g.public.players[1].house = House::Stone;
            });
        let p0_stone_before = three_rooms.public.players[0].supply.get(Good::Stone);
        let p1_food_before = three_rooms.public.players[1].supply.get(Good::Food);
        let choice = choose_b088(&three_rooms);
        assert_eq!(
            three_rooms.resolve_pending_and_resume(choice).unwrap(),
            Transition::Completed
        );
        assert_eq!(three_rooms.public.players[0].house, House::Wood);
        assert_eq!(
            three_rooms.public.players[0].supply.get(Good::Stone),
            p0_stone_before
        );
        assert_eq!(
            three_rooms.public.players[1].supply.get(Good::Food),
            0,
            "E154 must not grant food when 3-room B088 does not renovate"
        );
        assert_eq!(
            three_rooms.public.players[1].begging, 1,
            "without E154's +2 food seat 1 is short 1 food at Round 4 harvest"
        );
        assert_eq!(p1_food_before, 3);
        assert!(!three_rooms.public.players[0].farm[2].stable);
        assert_eq!(three_rooms.public.players[0].fences.len(), 0);
        assert_eq!(three_rooms.public.round, 5);
    }

    #[test]
    fn b088_a152_night_school_fires_d081() {
        let pool = card_set_for_game(4, true);
        let mut definitions = Vec::new();
        let mut hands = vec![Vec::new(); 4];
        for id in ["A152", ID, "D081"] {
            definitions.push(
                pool.definition(id)
                    .unwrap_or_else(|| panic!("{id} must be in the 4-player card pool"))
                    .clone(),
            );
            hands[0].push(id.to_owned());
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            let occ_have = if seat == 0 { 2 } else { 0 };
            for index in occ_have..7 {
                let id = format!("B088_A152_OCC_{seat}_{index}");
                definitions.push(inert_card(id.clone(), CardKind::Occupation));
                hand.push(id);
            }
            let min_have = if seat == 0 { 1 } else { 0 };
            for index in min_have..7 {
                let id = format!("B088_A152_MIN_{seat}_{index}");
                definitions.push(inert_card(id.clone(), CardKind::MinorImprovement));
                hand.push(id);
            }
        }
        let set = CardSet { definitions };
        set.validate(4).expect("4-player A152/B088/D081 set validates");
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 152,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("4-player A152/B088/D081 game setup");
        let config = game.config.clone();
        let cards = game.card_set.as_ref().clone();
        let initial_hands = game.log.initial_hands.clone();
        // Round 1: seat 0 plays A152 (free) and gathers 3 wood.
        for space in [
            Space::Lessons,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Forest,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
        ] {
            let detail = if space == Space::Lessons {
                Detail::PlayOccupation {
                    card_id: "A152".into(),
                }
            } else {
                Detail::None
            };
            assert_eq!(work(&mut game, space, detail), Transition::Completed);
        }
        assert_eq!(game.public.round, 2);
        // Round 2: nobody uses Lessons; seat 0 plays D081 (1 wood) and takes 3 more wood (total 5).
        for space in [
            Space::MeetingPlace,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::Forest,
            Space::Copse,
            Space::Grove,
        ] {
            let detail = if space == Space::MeetingPlace {
                Detail::PlayMinor {
                    card_id: "D081".into(),
                }
            } else {
                Detail::None
            };
            assert_eq!(work(&mut game, space, detail), Transition::Completed);
        }
        assert!(matches!(
            work(&mut game, Space::Hollow, Detail::None),
            Transition::Paused(_)
        ));
        let choice = choose_b088(&game);
        assert!(matches!(
            game.resolve_pending_and_resume(choice).unwrap(),
            Transition::Paused(_)
        ));
        assert!(is_night_school_b088_fences(game.pending().unwrap()));
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 5);
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![14]],
                }),
            })
            .unwrap(),
            Transition::Completed
        );
        assert_eq!(game.public.players[0].fences.len(), 4);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        assert_eq!(game.public.round, 3);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            cards,
            initial_hands,
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
    }

    #[test]
    fn b088_lessons_fires_d081_and_b016_exactly_once() {
        for (with_wood, build_fences) in [(true, false), (true, true), (false, false)] {
            let mut game = scenario_game_with_cards(&[ID], &["D081", "B016"], &[]);
            let config = game.config.clone();
            let cards = game.card_set.as_ref().clone();
            let hands = game.log.initial_hands.clone();
            work(&mut game, Space::Forest, Detail::None);
            work(&mut game, Space::ClayPit, Detail::None);
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D081".into(),
                },
            );
            work(&mut game, Space::ReedBank, Detail::None);
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::DayLaborer
                },
                Detail::None,
            );
            work(&mut game, Space::ClayPit, Detail::None);
            work(
                &mut game,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B016".into(),
                },
            );
            work(&mut game, Space::ReedBank, Detail::None);
            work(
                &mut game,
                if with_wood {
                    Space::Forest
                } else {
                    Space::DayLaborer
                },
                Detail::None,
            );
            work(&mut game, Space::ClayPit, Detail::None);
            let wood_before = game.public.players[0].supply.get(Good::Wood);
            let stone_before = game.public.players[0].supply.get(Good::Stone);
            let paused = work(
                &mut game,
                Space::Lessons,
                Detail::PlayOccupation { card_id: ID.into() },
            );
            assert!(matches!(paused, Transition::Paused(_)));
            if with_wood {
                let fence_pending = game.pending().expect("B088 fences on Lessons");
                assert!(matches!(
                    &fence_pending.kind,
                    PendingKind::GrantedAction { source_card, .. } if source_card == ID
                ));
                let detail = build_fences.then(|| Detail::Fence {
                    pastures: vec![vec![13, 14]],
                });
                assert!(matches!(
                    game.resolve_pending_and_resume(PendingResolution::GrantedAction { detail })
                        .unwrap(),
                    Transition::Paused(_)
                ));
            }
            // On ordinary PostWork Lessons, ChooseTriggerOrder over [B016, D081]
            // without A037 currently runs with pause_permitted=false (existing
            // main contract tested in renovation_followup_tests.rs:612-622), so
            // D081 fires exactly once and B016's optional stable is declined.
            let pending = game.pending().expect("ChooseTriggerOrder on Lessons").clone();
            let PendingKind::ChooseTriggerOrder { site, triggers, .. } = &pending.kind else {
                panic!("expected ChooseTriggerOrder, got {:?}", pending.kind);
            };
            assert_eq!(*site, crate::registry::EventKind::ClayConstruction);
            assert_eq!(triggers.len(), 2);
            let index = |id: &str| {
                triggers
                    .iter()
                    .position(|(card, _, _)| card == id)
                    .unwrap_or_else(|| panic!("{id} missing from triggers: {triggers:?}"))
            };
            let order = vec![index("B016"), index("D081")];
            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                    chosen_order: order,
                })
                .unwrap(),
                Transition::Completed
            );
            let owner = &game.public.players[0];
            assert_eq!(owner.house, House::Clay);
            assert_eq!(
                owner.supply.get(Good::Stone),
                stone_before + 1,
                "D081 must fire once, never twice, on normal Lessons"
            );
            assert!(
                owner.farm.iter().all(|c| !c.stable),
                "PostWork chosen-order without A037 declines B016 per existing main contract"
            );
            assert_eq!(
                owner.supply.get(Good::Wood),
                wood_before - if build_fences { 6 } else { 0 }
            );
            assert_eq!(owner.fences.len(), if build_fences { 6 } else { 0 });
            let replay = Game::replay_with_setup_and_start_player(
                config,
                cards,
                hands,
                Some(0),
                &game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, game.public);
        }
    }
}
