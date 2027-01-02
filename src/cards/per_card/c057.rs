// C057 生野菜 (Crudite) - per-card definition (split from PR #3141).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv row C057):
//   このカードを出したとき、すぐにちょうど野菜1を食料3で購入できる。
//   いつでも畑にある2つ以上重なっている野菜の一番上の野菜を捨てることで、
//   食料4を得ることができる。
// i.e. on play, optionally buy exactly 1 vegetable for 3 food; at any time,
// discard the top vegetable of a field stack of 2+ vegetables to gain 4 food.
// Cost: none. Printed points: 0. No prerequisite.
//
// The on-play purchase is optional, so it is not resolved inside the play
// dispatcher: `resolve_on_play` and the receipts projection skip C057, and
// the post-play scan (`post_play_offer`) offers it as an optional
// `PendingKind::SpendResource` decision the owner may decline. The anytime
// conversion runs through the V10 free-action window: like A071/C069/B032 it
// opens in the owner's own-turn windows only; the printed "anytime" timing
// during harvest or on another player's turn stays deferred to the shared
// window wiring (Issue #2636, and the timing item recorded in
// data/bga-card-specs/C057.json `review.unresolved_fields`).
// Spec: data/bga-card-specs/C057.json. Test contract:
// data/bga-card-tests/C057.json (C057-buy / C057-decline-buy / C057-cook).

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, Good, PostPlayDestination,
};

/// Returns the CardDefinition for C057 生野菜 (Crudite).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C057".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayExchangeGain {
                give: Good::Food,
                give_amount: 3,
                receive: Good::Vegetable,
                receive_amount: 1,
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    AnytimeWindowKind::HarvestFeeding,
                    AnytimeWindowKind::HarvestBeforeBreeding,
                    AnytimeWindowKind::OtherPlayerTurn,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::DiscardTopFieldVegetable {
                    min_stack: 2,
                    food_gain: 4,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, verified_band_c_cards, verified_basic_card_set, AnytimeActionKind,
        AnytimeFrequency, AnytimeWindowKind, CardEffect, CardKind, CommitBoundary, Good,
        PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

    const CARD: &str = "C057";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C057.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C057.json"
    ));

    /// The anytime conversion of effect index 1 (0 is the on-play purchase).
    fn discard(field: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 1,
            payload: AnytimePayload::FieldVegetableDiscard { field },
        }
    }

    fn card_field_discard(card_id: &str, slot: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 1,
            payload: AnytimePayload::CardFieldVegetableDiscard {
                card_id: card_id.to_owned(),
                slot,
            },
        }
    }

    /// Two-player game where seat 0 owns C057, sits to move in the pre-work
    /// window, and holds `food` food. C057 starts in the played area unless
    /// the caller moves it back to the hand for the on-play tests.
    fn game_with_c057(food: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 57,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].supply.food = food;
        game.public.players[0].supply.vegetable = 0;
        game
    }

    fn vegetable_field(game: &mut Game, cell: usize, remaining: u8) {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining,
        };
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c057_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "C057 prints no play cost");
        assert_eq!(definition.points, 0, "C057 prints no points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::OnPlayExchangeGain {
                    give: Good::Food,
                    give_amount: 3,
                    receive: Good::Vegetable,
                    receive_amount: 1,
                },
                CardEffect::Anytime(spec),
            ] => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                        AnytimeWindowKind::HarvestFeeding,
                        AnytimeWindowKind::HarvestBeforeBreeding,
                        AnytimeWindowKind::OtherPlayerTurn,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::DiscardTopFieldVegetable {
                        min_stack: 2,
                        food_gain: 4,
                    }
                );
            }
            other => panic!("unexpected C057 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C057 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "生野菜");
        assert_eq!(spec["play"]["cost"].as_array().map(Vec::len), Some(0));
        assert_eq!(
            spec["play"]["prerequisites"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2);
        let on_play = &effects[0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["optional"], true);
        assert_eq!(on_play["steps"][0]["operation"], "exchange");
        assert_eq!(
            on_play["steps"][0]["params"]["give"],
            serde_json::json!([{ "good": "food", "amount": 3 }])
        );
        assert_eq!(
            on_play["steps"][0]["params"]["receive"],
            serde_json::json!([{ "good": "vegetable", "amount": 1 }])
        );
        let anytime = &effects[1];
        assert_eq!(anytime["trigger"], "anytime");
        assert_eq!(anytime["optional"], true);
        assert_eq!(anytime["frequency"], "every_use");
        assert_eq!(anytime["conditions"][0]["predicate"], "field_vegetable_stacked");
        assert_eq!(anytime["conditions"][0]["params"]["min_stack"], 2);
        assert_eq!(anytime["steps"][0]["operation"], "exchange");
        assert_eq!(
            anytime["steps"][0]["params"]["give"],
            serde_json::json!([{ "good": "vegetable", "amount": 1 }])
        );
        assert_eq!(
            anytime["steps"][0]["params"]["receive"],
            serde_json::json!([{ "good": "food", "amount": 4 }])
        );
        assert_eq!(anytime["steps"][0]["params"]["take_top_of_stack"], true);
        assert_eq!(anytime["steps"][0]["params"]["window"], "anytime");
        assert_eq!(anytime["steps"][0]["params"]["frequency"], "unlimited");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("C057 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["C057-buy", "C057-decline-buy", "C057-cook"]);
    }

    #[test]
    fn c057_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), and verified_band_c_cards() chains the
        // C-band files: the registered game set must contain C057 once at
        // every player count (spec eligibility 2/3/4 = yes).
        let band_c_count = verified_band_c_cards()
            .iter()
            .filter(|card| card.id == CARD)
            .count();
        assert_eq!(band_c_count, 1, "C057 joins the band-C pool exactly once");
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("C057 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(
                card.effects.len(),
                2,
                "both printed effects survive the {players}-player projection"
            );
        }
    }

    // ---------------- on-play purchase ----------------

    /// Game where seat 0 is about to play C057 from hand holding `food`.
    fn game_about_to_play_c057(food: u32) -> Game {
        let mut game = game_with_c057(food);
        game.public.players[0].played_cards.clear();
        game.cards.hands[0].push(CARD.to_owned());
        game
    }

    fn play_c057() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    #[test]
    fn c057_on_play_buy_is_optional_and_exactly_once() {
        // Contract C057-buy: with exactly 3 food the post-play scan pauses on
        // an optional spend decision; accepting pays 3 food for 1 vegetable.
        let mut game = game_about_to_play_c057(3);
        let result = game
            .apply_with_decisions(play_c057())
            .expect("playing C057 should start");
        let Transition::Paused(offer) = result else {
            panic!("the affordable on-play purchase must be offered, got {result:?}");
        };
        match &offer.kind {
            PendingKind::SpendResource {
                source_card,
                options,
                optional,
            } => {
                assert_eq!(source_card, CARD);
                assert!(*optional, "the printed purchase may be declined");
                assert_eq!(options.len(), 1);
                assert_eq!(options[0].costs, vec![(Good::Food, 3)]);
                assert_eq!(options[0].gain_goods, vec![(Good::Vegetable, 1)]);
            }
            other => panic!("expected a spend-resource offer, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: Some(0),
        })
        .expect("accepting the purchase should resolve");
        assert!(game.pending.is_none(), "the purchase is offered exactly once");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.supply.vegetable, 1);
        assert!(player.played_cards.iter().any(|id| id == CARD));

        // Contract C057-decline-buy: declining pays and gains nothing.
        let mut game = game_about_to_play_c057(3);
        let result = game
            .apply_with_decisions(play_c057())
            .expect("playing C057 should start");
        assert!(matches!(result, Transition::Paused(_)));
        game.resolve_pending_and_resume(PendingResolution::SpendResource {
            option_index: None,
        })
        .expect("declining the purchase should resolve");
        assert!(game.pending.is_none());
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 3);
        assert_eq!(player.supply.vegetable, 0);
        assert!(player.played_cards.iter().any(|id| id == CARD));
    }

    #[test]
    fn c057_on_play_buy_is_skipped_without_three_food() {
        // With fewer than 3 food there is nothing to offer: the play completes
        // with no pause and no exchange (never a play failure).
        let mut game = game_about_to_play_c057(2);
        let result = game
            .apply_with_decisions(play_c057())
            .expect("playing C057 should succeed");
        assert!(
            matches!(result, Transition::Completed),
            "an unaffordable purchase must not pause, got {result:?}"
        );
        assert!(game.pending.is_none());
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 2);
        assert_eq!(player.supply.vegetable, 0);
        assert!(player.played_cards.iter().any(|id| id == CARD));
    }

    // ---------------- anytime conversion ----------------

    #[test]
    fn c057_anytime_discards_the_top_vegetable_and_leaves_the_last() {
        // Contract C057-cook: a stack of 2 loses its top vegetable for 4 food,
        // and the remaining single vegetable can no longer be converted.
        let mut game = game_with_c057(0);
        vegetable_field(&mut game, 2, 2);
        assert!(game.legal_anytime_actions(0).contains(&discard(2)));
        game.apply_free(0, discard(2))
            .expect("the top vegetable should convert");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 4);
        assert_eq!(
            player.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            },
            "the last vegetable stays in the field"
        );
        assert!(!game.legal_anytime_actions(0).contains(&discard(2)));
        let farm = game.public.players[0].farm.clone();
        assert!(game.apply_free(0, discard(2)).is_err());
        assert_eq!(game.public.players[0].farm, farm);
        assert_eq!(game.public.players[0].supply.food, 4);
    }

    #[test]
    fn c057_anytime_repeats_while_the_stack_stays_at_least_two() {
        // The printed conversion is unlimited: each use removes one top
        // vegetable while at least 2 remain before the use.
        let mut game = game_with_c057(0);
        vegetable_field(&mut game, 2, 3);
        game.apply_free(0, discard(2)).expect("first conversion");
        game.apply_free(0, discard(2)).expect("second conversion");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 8);
        assert_eq!(
            player.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            }
        );
        assert!(game.apply_free(0, discard(2)).is_err());
    }

    #[test]
    fn c057_anytime_rejects_unstacked_and_grain_fields() {
        // A single vegetable and a grain stack never host the conversion,
        // and a forged payload pays nothing (transactional rollback).
        let mut game = game_with_c057(0);
        vegetable_field(&mut game, 2, 1);
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, discard(2)).is_err());
        assert!(game.apply_free(0, discard(3)).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 0);
        assert_eq!(
            player.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );
    }

    #[test]
    fn c057_anytime_covers_card_fields() {
        // Vegetables stacked on a virtual card field convert the same way:
        // the top one is removed for 4 food and the last one stays.
        use crate::card_field::{register_card_field, CardFieldCrop, CardFieldPlanting, CardFieldSpec};
        let mut game = game_with_c057(0);
        let player = &mut game.public.players[0];
        register_card_field(player, CardFieldSpec::standard("E072")).expect("card field");
        player.card_fields[0].slots[0] = Some(CardFieldPlanting {
            crop: CardFieldCrop::Vegetable,
            remaining: 2,
        });
        assert!(
            game.legal_anytime_actions(0)
                .contains(&card_field_discard("E072", 0))
        );
        game.apply_free(0, card_field_discard("E072", 0))
            .expect("the card-field top vegetable should convert");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 4);
        assert_eq!(
            player.card_fields[0].slots[0],
            Some(CardFieldPlanting {
                crop: CardFieldCrop::Vegetable,
                remaining: 1,
            })
        );
        assert!(!game.legal_anytime_actions(0).contains(&card_field_discard("E072", 0)));
        assert!(game.apply_free(0, card_field_discard("E072", 0)).is_err());
        assert_eq!(game.public.players[0].supply.food, 4);
    }

    #[test]
    fn c057_anytime_is_accepted_on_another_players_turn() {
        let mut game = game_with_c057(0);
        vegetable_field(&mut game, 2, 2);
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).contains(&discard(2)));
        game.apply_free(0, discard(2))
            .expect("C057 is printed at any time, including another player's turn");
        assert_eq!(game.public.players[0].supply.food, 4);
    }

    #[test]
    fn c057_anytime_is_rejected_while_a_non_harvest_decision_is_pending() {
        let mut game = game_with_c057(0);
        vegetable_field(&mut game, 2, 2);
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::ChooseGain {
                source_card: "TEST".into(),
                options: vec![],
            },
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert!(!game.legal_anytime_actions(0).contains(&discard(2)));
        assert!(game.apply_free(0, discard(2)).is_err());
        assert_eq!(game.public.players[0].supply.food, 0);
    }

    #[test]
    fn c057_anytime_is_accepted_during_the_feeding_phase() {
        let mut game = game_with_c057(0);
        vegetable_field(&mut game, 2, 2);
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::HarvestFeedingPlans,
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert!(game.legal_anytime_actions(0).contains(&discard(2)));
        game.apply_free(0, discard(2))
            .expect("C057 is printed at any time, including the feeding phase");
        assert_eq!(game.public.players[0].supply.food, 4);
    }
}
