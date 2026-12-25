// A159 海の指物師 (Joiner of the Sea) - per-card definition (Issue #3302).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, which the
// BGA wiki page recorded in data/bga-card-specs/A159.json agrees with):
//   「ほかのプレイヤーが累積スペース「漁」/「葦原」を使うたびに、そのプレイヤーに
//    あなたの木材1を渡せば食料2/食料3を共通のストックから得る。」
// Each time ANOTHER player uses the Fishing (漁) or Reed Bank (葦原)
// accumulation space, the owner may hand that player 1 wood from their own
// supply and then take 2 (Fishing) or 3 (Reed Bank) food from the common stock.
//
// Cost: none (spec play.cost []), no prerequisite, 0 printed points.
// Eligibility: 4 players only (spec bga.eligibility 2=no / 3=no / 4=yes).
//
// Mechanism: `CardEffect::OtherPlayerInterruptCard { kind: A159JoinerOfTheSea }`.
// When another player uses Fishing or Reed Bank, the worker-placement dispatch
// (`card_events::dispatch::dispatch_a159_joiner_offer`) opens the owner's
// optional accept/decline decision. Accepting runs the existing card helper
// `multiplayer_and_pass_ops::apply_marine_carpenter_trade` (1 wood owner ->
// acting player, 2/3 food common stock -> owner); declining changes nothing.
//
// Spec: data/bga-card-specs/A159.json. Test contract:
// data/bga-card-tests/A159.json (A159-fishing / A159-reed / A159-declined /
// A159-self / A159-no-wood).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

/// Returns the CardDefinition for A159 海の指物師 (Joiner of the Sea).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A159".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A159JoinerOfTheSea,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, CardEffect, CardKind, PostPlayDestination};
    use crate::model::{Good, Space};
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A159.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A159.json"
    ));

    #[test]
    fn a159_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A159");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation has no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OtherPlayerInterruptCard {
                kind: OtherPlayerInterruptCardKind::A159JoinerOfTheSea,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A159 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "海の指物師");
        assert_eq!(spec["identity"]["name_en"], "Joiner of the Sea");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        for players in ["2", "3", "4"] {
            let expected = if players == "4" { "yes" } else { "no" };
            assert_eq!(
                spec["bga"]["eligibility"][players], expected,
                "ledger eligible_{players} must match the spec"
            );
        }
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(
            effect["conditions"][0]["predicate"], "other_player_uses",
            "the trigger watches another player's space use"
        );
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["fishing", "reed_bank"]),
            "the printed scope is 漁 / 葦原"
        );
        let hand_over = &effect["steps"][0];
        assert_eq!(hand_over["operation"], "spend_resource");
        assert_eq!(hand_over["params"]["good"], "wood");
        assert_eq!(hand_over["params"]["amount"], 1);
        assert_eq!(
            hand_over["params"]["source"], "owner_supply",
            "the owner hands over their own wood"
        );
        assert_eq!(
            hand_over["params"]["target"], "other_player",
            "the wood goes to the acting player"
        );
        let food = &effect["steps"][1];
        assert_eq!(food["operation"], "other");
        assert_eq!(food["params"]["kind"], "gain_from_common_stock");
        assert_eq!(
            food["params"]["food_by_space"],
            serde_json::json!({"fishing": 2, "reed_bank": 3}),
            "2 food for 漁 and 3 food for 葦原"
        );
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A159 contract");
        let cases: Vec<&serde_json::Value> =
            tests["cases"].as_array().expect("cases").iter().collect();
        assert_eq!(cases.len(), 5, "A159-fishing / A159-reed / A159-declined");
        assert_eq!(cases[0]["id"], "A159-fishing");
        assert_eq!(cases[1]["id"], "A159-reed");
        assert_eq!(cases[2]["id"], "A159-declined");
        assert_eq!(cases[3]["id"], "A159-self");
        assert_eq!(cases[4]["id"], "A159-no-wood");
        assert_eq!(
            cases[0]["expected"],
            serde_json::json!({"wood_delta": -1, "other_wood_delta": 1, "food_delta": 2})
        );
        assert_eq!(
            cases[1]["expected"],
            serde_json::json!({"wood_delta": -1, "other_wood_delta": 1, "food_delta": 3})
        );
    }

    #[test]
    fn a159_shared_helper_maps_the_printed_spaces_to_two_or_three_food() {
        use crate::multiplayer_and_pass_ops::MarineAccumSpace;

        let fishing = MarineAccumSpace::from_space(Space::Fishing);
        let reed_bank = MarineAccumSpace::from_space(Space::ReedBank);
        assert_eq!(fishing.a159_food_reward(), Some(2));
        assert_eq!(reed_bank.a159_food_reward(), Some(3));
        assert_eq!(MarineAccumSpace::from_space(Space::Forest).a159_food_reward(), None);
        assert_eq!(MarineAccumSpace::from_space(Space::ClayPit).a159_food_reward(), None);
    }

    #[test]
    fn a159_is_collected_and_dealt_only_at_four_players() {
        let collected = all_per_card_definitions();
        assert_eq!(
            collected.iter().filter(|card| card.id == "A159").count(),
            1,
            "A159 must be collected exactly once by build.rs"
        );
        let band = crate::cards::verified_band_a_cards();
        assert_eq!(
            band.iter().filter(|card| card.id == "A159").count(),
            1,
            "A159 must have exactly one band-A registration"
        );

        let four = crate::cards::card_set_for_game(4, true);
        assert!(four.definition("A159").is_some());
        let card = four.definition("A159").expect("A159 is dealt at 4");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects, card_definition().effects);
        for players in [2, 3] {
            let other = crate::cards::card_set_for_game(players, true);
            assert!(
                other.definition("A159").is_none(),
                "A159 is 4-player only and must not be dealt here"
            );
        }
    }

    // --- Engine-level interrupt flow --------------------------------------

    /// 4 人用の配列を手動構築: 各席に職業 7 枚＋マイナー改良 7 枚（重複なし）。
    /// 席 0 は A159 を職業 1 枚目に持つ。
    fn a159_engine_game() -> crate::model::Game {
        let set = crate::cards::card_set_for_game(4, true);
        assert!(set.definition("A159").is_some());

        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        occupations.retain(|id| id != "A159");
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            occupations.len() >= 27 && minors.len() >= 28,
            "enough cards to deal seven occupations and minors to four seats"
        );

        let mut hands: Vec<Vec<String>> = Vec::new();
        for seat in 0..4 {
            let mut hand: Vec<String> = Vec::new();
            if seat == 0 {
                hand.push("A159".to_owned());
                hand.extend(occupations[0..6].iter().cloned());
            } else {
                let base = 6 + (seat - 1) * 7;
                hand.extend(occupations[base..base + 7].iter().cloned());
            }
            let base = seat * 7;
            hand.extend(minors[base..base + 7].iter().cloned());
            hands.push(hand);
        }

        crate::model::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 4,
                seed: 3302,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("A159 engine game setup")
    }

    /// 席 0 が A159 を出し、手番が席 1 に移り、席 0 が木材 1 を持つ状態にする。
    fn play_a159_and_hold_wood(game: &mut crate::model::Game) {
        game.apply(crate::engine::Action {
            space: Space::Lessons,
            detail: crate::engine::Detail::PlayOccupation {
                card_id: "A159".to_owned(),
            },
        })
        .expect("playing A159 succeeds");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A159"));
        assert_eq!(game.public.active_player, 1, "the turn passes to seat 1");
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[1].supply.set(Good::Wood, 0);
    }

    #[test]
    fn a159_engine_accept_hands_over_wood_for_fishing_food() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingResolution, Transition};

        let mut game = a159_engine_game();
        play_a159_and_hold_wood(&mut game);
        let owner_food_before = game.public.players[0].supply.get(Good::Food);

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("seat 1 uses Fishing");
        let Transition::Paused(decision) = transition else {
            panic!("expected the A159 offer, got {:?}", transition);
        };
        assert_eq!(decision.player, 0, "the A159 owner decides");
        // Fishing itself already paid the acting player 1 food; the A159 gift
        // must not move the actor's food at all, so snapshot after the pause.
        let actor_food_after_fishing = game.public.players[1].supply.get(Good::Food);

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": true}),
        })
        .expect("accepting the A159 offer succeeds");

        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[1].supply.get(Good::Wood), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            owner_food_before + 2,
            "the owner takes 2 food from the common stock for 漁"
        );
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            actor_food_after_fishing,
            "the gift adds no food to the acting player"
        );
        assert!(!game.has_pending(), "the offer is resolved");
    }

    #[test]
    fn a159_engine_reed_bank_pays_three_food() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingResolution, Transition};

        let mut game = a159_engine_game();
        play_a159_and_hold_wood(&mut game);
        let owner_food_before = game.public.players[0].supply.get(Good::Food);

        let transition = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .expect("seat 1 uses Reed Bank");
        let Transition::Paused(decision) = transition else {
            panic!("expected the A159 offer, got {:?}", transition);
        };
        assert_eq!(decision.player, 0);

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": true}),
        })
        .expect("accepting the A159 offer succeeds");

        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[1].supply.get(Good::Wood), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            owner_food_before + 3,
            "the owner takes 3 food from the common stock for 葦原"
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn a159_engine_decline_changes_nothing() {
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingResolution, Transition};

        let mut game = a159_engine_game();
        play_a159_and_hold_wood(&mut game);
        let owner_food_before = game.public.players[0].supply.get(Good::Food);

        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("seat 1 uses Fishing");
        let Transition::Paused(decision) = transition else {
            panic!("expected the A159 offer, got {:?}", transition);
        };
        let default = decision
            .headless_default_resolution()
            .expect("A159 has a headless default");
        assert_eq!(
            default,
            PendingResolution::Custom { payload: serde_json::json!({"accept": false}) },
            "the printed may is declined on the one-shot headless path"
        );

        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"accept": false}),
        })
        .expect("declining resolves");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[1].supply.get(Good::Wood), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            owner_food_before,
            "no food moves on a decline"
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn a159_engine_other_spaces_and_own_use_do_not_trigger() {
        use crate::engine::{Action, Detail};
        use crate::pending::Transition;

        let mut game = a159_engine_game();
        play_a159_and_hold_wood(&mut game);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("seat 1 uses Forest");
        assert!(
            matches!(transition, Transition::Completed),
            "Forest is not in the printed scope of A159"
        );
        assert!(!game.has_pending());

        let mut game = a159_engine_game();
        play_a159_and_hold_wood(&mut game);
        for space in [Space::DayLaborer, Space::Forest, Space::ClayPit] {
            let transition = game
                .apply_with_decisions(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap_or_else(|error| panic!("{space:?} fails: {error}"));
            assert!(
                matches!(transition, Transition::Completed),
                "{space:?} must not open the A159 offer"
            );
        }
        assert_eq!(game.public.active_player, 0, "seat 0 places second");
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("the A159 owner uses Fishing");
        assert!(
            matches!(transition, Transition::Completed),
            "the owner's own use must not open the offer"
        );
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
    }
}
