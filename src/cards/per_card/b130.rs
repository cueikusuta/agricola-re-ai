// B130 汎農 (Full Peasant) - per-card definition.
// Implemented for Issue #3528. Plain line comments only: this file is
// pulled in via `include!` inside a generated `mod` block, where inner
// doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for B130 汎農 (Full Peasant).
///
/// Printed contract, in own words: an occupation costing nothing and
/// printing no points. Each time the owner uses the Grain Utilization or
/// Build Fences action space, they may then pay 1 food and move the same
/// person to the other space — only while it stands empty — to use that
/// space as well, at most once per turn. Authority for the wording is the
/// ledger row's original-text field (`data/bga-card-base-ledger.csv` row
/// B130, Consul Dirigens rules sheet); the spec JSON
/// (`data/bga-card-specs/B130.json`, third-party BGA wiki check only)
/// records the same shape with `even_occupied: false` and
/// `max_per_turn: 1`. No official Lookout ruling was available at
/// implementation time, so nothing beyond the printed text is asserted.
///
/// The move rides the dedicated FinishPlacement offer in
/// `engine/card_hooks.rs::full_peasant_offer` (the B094 shape): confirming
/// pays the food, executes the sibling space with the confirmed detail,
/// and rewrites the pending completion onto the sibling space so the
/// placement commits there exactly once and the first space is vacated.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B130".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerMoveSamePersonToOtherSpace {
            spaces: vec![Space::GrainUtilization, Space::Fencing],
            cost_good: Good::Food,
            cost_amount: 1,
            max_per_turn: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_definition as registered_definition, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Improvement, RoundCard};
    use crate::pending::{PendingKind, PendingResolution, Transition, full_peasant_turn_key};
    use serde_json::json;

    const ID: &str = "B130";

    fn fill(game: &mut Game) {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::ReedBank,
            Space::ClayPit,
            Space::Hollow,
            Space::Copse,
            Space::Grove,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a filler space must stay legal");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    fn until_active(game: &mut Game, seat: usize) {
        while game.public.active_player != seat {
            fill(game);
        }
    }

    /// Put `card` on top of the round-1 reveal (fixture surgery swapping
    /// with the hidden deck, keeping the 14-card invariant).
    fn reveal_first(game: &mut Game, card: RoundCard) {
        if !game.public.revealed.contains(&card) {
            let pos = game
                .hidden_round_deck
                .iter()
                .position(|&c| c == card)
                .expect("round card must be in the hidden deck");
            let swapped = game.public.revealed[0];
            game.public.revealed[0] = card;
            game.hidden_round_deck[pos] = swapped;
        }
    }

    /// Move `card` to the deck end so the next `start_round` reveals it
    /// (the reveal pops from the end).
    fn deck_top_next(game: &mut Game, card: RoundCard) {
        if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == card) {
            let last = game.hidden_round_deck.len() - 1;
            game.hidden_round_deck.swap(pos, last);
        }
    }

    /// Three-player game in round 2 with B130 in seat 0's played area and
    /// both Grain Utilization and Fencing revealed.
    fn game_with_b130_in_play() -> Game {
        let set = card_set_for_game(3, true);
        assert!(
            set.definition(ID).is_some(),
            "B130 must be registered in the 3-player deal pool"
        );
        let mut hands = vec![Vec::new(); 3];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3528,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap();
        reveal_first(&mut game, RoundCard::GrainUtilization);
        deck_top_next(&mut game, RoundCard::Fencing);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ID.to_owned(),
            },
        })
        .unwrap();
        while game.public.round == 1 {
            fill(&mut game);
        }
        assert_eq!(game.public.round, 2);
        assert!(game.public.revealed.contains(&RoundCard::GrainUtilization));
        assert!(game.public.revealed.contains(&RoundCard::Fencing));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        game
    }

    /// Fund seat 0 for a one-grain bake (Grain Utilization's legal minimal
    /// use), the 1-food B130 payment, and one fence.
    fn fund_owner(game: &mut Game, food: u32) {
        // Move (not copy) Fireplace2 from the market so the full validator's
        // exactly-one-location major-improvement invariant remains intact.
        if let Some(pos) = game
            .public
            .improvement_market
            .iter()
            .position(|improvement| *improvement == Improvement::Fireplace2)
        {
            game.public.improvement_market.remove(pos);
        }
        let player = &mut game.public.players[0];
        if !player.improvements.contains(&Improvement::Fireplace2) {
            player.improvements.push(Improvement::Fireplace2);
        }
        player.supply.grain = 1;
        player.supply.food = food;
        player.supply.wood = 10;
    }

    fn bake_action() -> Action {
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        }
    }

    fn fence_pastures(game: &Game) -> Vec<Vec<usize>> {
        game.fence_hints()
            .proposals
            .into_iter()
            .find(|p| p.pastures.len() == 1 && p.pastures[0].len() == 1)
            .expect("a legal single-cell pasture proposal must exist")
            .pastures
    }

    fn fence_action(game: &Game) -> Action {
        Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: fence_pastures(game),
            },
        }
    }

    fn assert_b130_offer(transition: &Transition) {
        let Transition::Paused(offer) = transition else {
            panic!("the B130 owner should be offered the same-person move");
        };
        assert_eq!(offer.player, 0);
        assert!(
            matches!(&offer.kind, PendingKind::Custom { source_card, .. } if source_card == ID),
            "unexpected pending kind {:?}",
            offer.kind
        );
    }

    #[test]
    fn b130_definition_matches_the_printed_contract_and_auto_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::Occupation);
        assert_eq!(def.cost, Vec::<(Good, u32)>::new());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.use_limit, None);
        assert_eq!(
            def.effects,
            vec![CardEffect::AfterWorkerMoveSamePersonToOtherSpace {
                spaces: vec![Space::GrainUtilization, Space::Fencing],
                cost_good: Good::Food,
                cost_amount: 1,
                max_per_turn: 1,
            }]
        );
        // build.rs auto-collection wires the file into the default
        // registry and every deal pool.
        assert_eq!(registered_definition(ID).as_ref(), Some(&def));
        assert!(card_set_for_game(3, true).definition(ID).is_some());
    }

    #[test]
    fn b130_normal_grain_utilization_then_pay_to_fence_with_same_person() {
        let mut game = game_with_b130_in_play();
        until_active(&mut game, 0);
        fund_owner(&mut game, 2);
        let pastures = fence_pastures(&game);
        let food_before = game.public.players[0].supply.food;
        let wood_before = game.public.players[0].supply.wood;

        let transition = game.apply_with_decisions(bake_action()).unwrap();
        assert_b130_offer(&transition);
        // The first space's core action already resolved (the bake).
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, food_before + 2);

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "detail": Detail::Fence { pastures },
                }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        // Bake income 2 food, B130 payment 1 food, fence paid in wood.
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
        assert!(game.public.players[0].supply.wood < wood_before);
        assert!(!game.public.players[0].fences.is_empty());
        // The same person committed on Fencing; Grain Utilization that
        // first use vacated is empty again.
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::Fencing));
        assert!(!game.public.used.contains(&Space::GrainUtilization));
        assert_eq!(
            game.public
                .space_occupancy_ledger
                .occupant_count(Space::Fencing),
            1
        );
        assert!(!game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::GrainUtilization));
        assert!(game.pending().is_none());
        game.validate().unwrap();
    }

    #[test]
    fn b130_reverse_fencing_then_pay_to_bake_with_same_person() {
        let mut game = game_with_b130_in_play();
        until_active(&mut game, 0);
        fund_owner(&mut game, 2);
        let food_before = game.public.players[0].supply.food;

        let transition = game.apply_with_decisions(fence_action(&game)).unwrap();
        assert_b130_offer(&transition);
        assert!(!game.public.players[0].fences.is_empty());

        let detail = Detail::Sow {
            plantings: vec![],
            bake: 1,
        };
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": true, "detail": detail }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::GrainUtilization));
        assert!(!game.public.used.contains(&Space::Fencing));
        assert!(game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::GrainUtilization));
        assert!(!game
            .public
            .space_occupancy_ledger
            .is_occupied(Space::Fencing));
        game.validate().unwrap();
    }

    #[test]
    fn b130_declined_keeps_the_person_on_the_first_space() {
        let mut game = game_with_b130_in_play();
        until_active(&mut game, 0);
        fund_owner(&mut game, 2);
        let food_before = game.public.players[0].supply.food;
        let wood_before = game.public.players[0].supply.wood;

        let transition = game.apply_with_decisions(bake_action()).unwrap();
        assert_b130_offer(&transition);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({ "confirmed": false }),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        // Only the bake happened: no payment, no fence.
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
        assert_eq!(game.public.players[0].supply.wood, wood_before);
        assert!(game.public.players[0].fences.is_empty());
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::GrainUtilization));
        assert!(!game.public.used.contains(&Space::Fencing));
    }

    #[test]
    fn b130_other_space_occupied_never_opens_the_offer() {
        let mut game = game_with_b130_in_play();
        // Seat 1 takes Fencing first this round.
        until_active(&mut game, 1);
        game.public.players[1].supply.wood = 10;
        let transition = game.apply_with_decisions(fence_action(&game)).unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert!(game.public.used.contains(&Space::Fencing));

        until_active(&mut game, 0);
        fund_owner(&mut game, 2);
        let food_before = game.public.players[0].supply.food;
        let transition = game.apply_with_decisions(bake_action()).unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "occupied sibling must not pause: {transition:?}"
        );
        assert_eq!(game.public.players[0].supply.food, food_before + 2);
        assert!(game.public.used.contains(&Space::GrainUtilization));
    }

    #[test]
    fn b130_without_the_food_never_opens_the_offer() {
        let mut game = game_with_b130_in_play();
        until_active(&mut game, 0);
        fund_owner(&mut game, 0);
        let transition = game.apply_with_decisions(fence_action(&game)).unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "unaffordable payment must not pause: {transition:?}"
        );
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.public.used.contains(&Space::Fencing));
    }

    #[test]
    fn b130_max_per_turn_caps_the_move_to_one_per_turn() {
        let mut game = game_with_b130_in_play();
        until_active(&mut game, 0);
        fund_owner(&mut game, 3);
        let pastures = fence_pastures(&game);
        let food_before = game.public.players[0].supply.food;

        let transition = game.apply_with_decisions(bake_action()).unwrap();
        assert_b130_offer(&transition);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({
                    "confirmed": true,
                    "detail": Detail::Fence { pastures },
                }),
            })
            .unwrap();
        // The single follow-up use does not re-offer (no ping-pong back to
        // Grain Utilization): exactly one move was charged this turn.
        assert!(matches!(transition, Transition::Completed));
        assert!(game.pending().is_none());
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
        let key = full_peasant_turn_key(0, game.public.round, 1);
        assert_eq!(game.public.card_uses.get(&key).copied(), Some(1));
    }
}
