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

    fn setup(seat: usize, food: u32) -> Game {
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
