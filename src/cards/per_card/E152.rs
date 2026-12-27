// E152 バーゲンハンター (Issue #2264). The deposit is due only on acceptance.
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Game, Good, Space};

const SPACE: Space = Space::TravelingPlayers;
const FOOD: u32 = 1;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E152".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundPlaceFoodAndPlayMinor {
            space: SPACE,
            food_amount: FOOD,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

pub(crate) fn deposit(game: &mut Game, player: usize) -> Result<(), String> {
    game.public.players[player].supply.pay(Good::Food, FOOD)?;
    *game.public.accumulations.entry(SPACE).or_default() += FOOD;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::engine::Detail;
    use crate::model::Config;
    use crate::pending::{PendingResolution, Transition};

    pub(crate) fn opening(seat: usize, food: u32) -> Game {
        let mut game = setup(seat, food);
        game.start_round().unwrap();
        game
    }

    pub(crate) fn setup(seat: usize, food: u32) -> Game {
        let set = card_set_for_game(4, true);
        assert!(set.definition("E152").is_some());
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 2264,
                additional_action_space_enabled: false,
            },
            set,
        )
        .unwrap();
        let mut pool = std::mem::take(&mut game.cards.undealt);
        for hand in &mut game.cards.hands {
            pool.append(hand);
        }
        pool.retain(|id| !matches!(id.as_str(), "E152" | "D067" | "A014"));
        game.cards.undealt = pool;
        game.cards.hands[seat] = vec!["D067".into(), "A014".into()];
        let owner = &mut game.public.players[seat];
        owner.played_cards.push("E152".into());
        owner.supply.food = food;
        owner.supply.wood = 1;
        game.public.start_player = 0;
        game.public.accumulations.insert(SPACE, 3);
        game
    }

    #[test]
    fn e152_rejects_unpaid_alternative_and_resumes_before_nightworker() {
        let mut game = setup(1, 3);
        game.cards.undealt.retain(|id| id != "A004" && id != "C125");
        game.cards.hands[1].push("A004".into());
        game.public.players[2].played_cards.push("C125".into());
        game.start_round().unwrap();
        let play = |detail| PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(detail),
        };
        let unpaid = Detail::PlayMinor {
            card_id: "A004".into(),
        };
        assert!(game.resolve_pending_and_resume(play(unpaid)).is_err());
        assert_eq!(game.public.accumulations[&SPACE], 4);
        assert_eq!(game.public.players[1].supply.food, 3);
        let paid = Detail::PlayMinorChoice {
            card_id: "A004".into(),
            option: 0,
        };
        game.resolve_pending_and_resume(play(paid)).unwrap();
        assert_eq!(game.public.players[1].supply.food, 0);
        assert_eq!(game.public.accumulations[&SPACE], 5);
        let next = game.pending().unwrap();
        assert_eq!(next.player, 2);
        assert!(matches!(
            next.kind,
            crate::pending::PendingKind::BeforeWorkPhaseWorkerPlacement { .. }
        ));
    }

    fn accept() -> PendingResolution {
        PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: "A014".into(),
            }),
        }
    }

    fn reserved_c016(wood: u32, almanac: bool) -> Game {
        let mut game = setup(1, if almanac { 4 } else { 3 });
        game.cards.undealt.retain(|id| id != "C016");
        game.cards.hands[1].push("C016".into());
        let owner = &mut game.public.players[1];
        if almanac {
            game.cards.undealt.retain(|id| id != "E018");
            owner.played_cards.push("E018".into());
        }
        owner.supply.wood = wood;
        owner.farm[12].tile = crate::model::Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.start_round().unwrap();
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: "C016".into(),
            }),
        })
        .unwrap();
        game
    }

    #[test]
    fn e152_c016_opens_for_the_owner_and_expires_on_decline_or_no_plan() {
        let mut game = reserved_c016(3, false);
        let offer = game.pending().unwrap();
        assert_eq!(offer.player, 1);
        assert_eq!(offer.context["before_work_phase"], true);
        assert!(matches!(
            offer.continuation,
            crate::pending::Continuation::RoundSpace
        ));
        assert!(matches!(
            &offer.kind,
            crate::pending::PendingKind::GrantedAction { source_card, .. } if source_card == "C016"
        ));
        let decline = PendingResolution::GrantedAction { detail: None };
        let result = game.resolve_pending_and_resume(decline).unwrap();
        assert_eq!(result, Transition::Completed);
        let owner = &mut game.public.players[1];
        assert!(!owner.free_field_fences_once);
        assert_eq!((owner.supply.food, owner.supply.wood), (0, 3));
        let build = crate::engine::build_pastures_with_plan;
        assert!(build(owner, &[vec![13]], None, None).is_err());
        owner.supply.wood = 4;
        build(owner, &[vec![13]], None, None).unwrap();
        assert_eq!(owner.supply.wood, 0);

        let game = reserved_c016(2, false);
        assert!(!game.has_pending());
        assert!(!game.public.players[1].free_field_fences_once);
    }

    #[test]
    fn e152_c016_builds_before_the_paid_plow_and_resumes_round_opening() {
        let mut game = reserved_c016(3, true);
        game.resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::Fence {
                pastures: vec![vec![13]],
            }),
        })
        .unwrap();
        let owner = &game.public.players[1];
        assert_eq!(owner.fences.len(), 4);
        assert_eq!(owner.supply.wood, 0);
        assert!(!owner.free_field_fences_once);
        let plow = game.pending().unwrap();
        assert_eq!(plow.context["before_work_phase"], true);
        assert!(matches!(
            &plow.kind,
            crate::pending::PendingKind::PlowFields { source_card, .. } if source_card == "E018"
        ));
        let decline = PendingResolution::PlowFields {
            site_indices: vec![],
        };
        let result = game.resolve_pending_and_resume(decline).unwrap();
        assert_eq!(result, Transition::Completed);
        assert!(game.public.used.is_empty());
        assert_eq!(game.public.players[1].supply.food, 1);
    }

    #[test]
    fn e152_owner_selects_second_minor_and_pays_both_costs() {
        let mut game = opening(1, 1);
        let pending = game.pending.as_ref().unwrap();
        assert_eq!(pending.player, 1);
        assert_eq!(
            crate::round_boundary::live_web_round_space_entry(pending),
            Some(0)
        );
        assert!(matches!(
            game.resolve_pending_and_resume(accept()).unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.accumulations[&SPACE], 5);
        let owner = &game.public.players[1];
        assert_eq!((owner.supply.food, owner.supply.wood), (0, 0));
        assert_eq!(game.cards.hands[1], ["D067"]);
        assert!(owner.played_cards.iter().any(|id| id == "A014"));
        assert!(game.public.used.is_empty());
    }

    #[test]
    fn e152_unaffordable_or_declined_offer_never_deposits_food() {
        assert!(opening(1, 0).pending.is_none());
        let mut game = opening(1, 1);
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
        assert_eq!(game.public.accumulations[&SPACE], 4);
        assert_eq!(game.public.players[1].supply.food, 1);
        assert_eq!(game.cards.hands[1], ["D067", "A014"]);
        game.start_round().unwrap();
        assert!(game.pending.is_some());
    }
}
