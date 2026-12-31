// D122 粘土運搬人 (Clay Carrier) - per-card definition (Issue #3260).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row D122
// `card_text`): immediately gain 2 clay (レンガ in the Japanese ledger, mapped
// to `Good::Clay` throughout this project) when this occupation is played;
// once per round, at any time, optionally pay 2 food to buy 2 clay.
//
// Identity (ledger row + data/bga-card-specs/D122.json): occupation, no play
// cost, no printed prerequisite, 0 printed points, `post_play = played_area`,
// eligible at 2, 3, and 4 players. The spec records `trigger: "anytime"`,
// `frequency: "once_per_round"`, `optional: true`, a single exchange rate
// (give 2 food, receive 2 clay), and that the on-play gain does not consume
// the round's purchase. Its `review.status` stays `needs_resolution` with the
// V10 purchase-window note (the general round-purchase proposal includes the
// feeding window while the D122-specific example does not); this
// implementation follows the D122-specific example and the existing engine's
// shared V10 own-turn before/after-work window profile, without altering the
// spec's review status or unresolved record.
//
// Both effects use existing card vocabulary: `CardEffect::OnPlayGain` and
// `CardEffect::Anytime(AnytimeSpec)` with `AnytimeFrequency::OncePerRound`,
// `CommitBoundary::ReversibleUntilBarrier`, and a single `AnytimeActionKind::Exchange`
// rate (`food 2 -> clay 2`, `allow_batch_quantity: false`). The shared V10
// engine (`src/engine/anytime.rs`) offers the free action only on the owner's
// turn while `public.card_uses` has no entry for this card, pays and gains the
// resources atomically, and increments the ledger; `start_round` clears that
// ledger. No engine mechanism or new vocabulary variant is added.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains into
// `build_default_registry()` exactly once (no other D122 definition site).
//
// Spec: data/bga-card-specs/D122.json; contract:
// data/bga-card-tests/D122.json (cases `D122-on-play-gain-clay`,
// `D122-exchange-food-for-clay`, `D122-exchange-once-per-round`).

use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D122 粘土運搬人 (Clay Carrier).
///
/// Occupation, no cost, no prerequisite, 0 printed points. On play: +2 clay.
/// Once per round on the owner's turn: optionally pay 2 food for 2 clay.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D122".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2,
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    AnytimeWindowKind::HarvestFeeding,
                    AnytimeWindowKind::HarvestBeforeBreeding,
                    AnytimeWindowKind::OtherPlayerTurn,
                ],
                frequency: AnytimeFrequency::OncePerRound,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::Exchange {
                    rates: vec![AnytimeExchangeRate {
                        cost: vec![(Good::Food, 2)],
                        gain: vec![(Good::Clay, 2)],
                    }],
                    allow_batch_quantity: false,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, play,
        verified_band_a_cards, AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency,
        AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardSet, CommitBoundary,
        PostPlayDestination,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{Config, Game, Good, Player};

    const CARD: &str = "D122";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D122.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D122.json"
    ));
    const EXCHANGE_EFFECT_INDEX: u8 = 1;

    fn d122_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards(),
        }
    }

    fn exchange_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: EXCHANGE_EFFECT_INDEX,
            payload: AnytimePayload::Quantity(1),
        }
    }

    fn d122_game(players: usize, seed: u64) -> Game {
        let mut definitions = vec![card_definition()];
        let mut pad = 0usize;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for _ in 0..28 {
                definitions.push(CardDefinition {
                    use_limit: None,
                    id: format!("PAD_{kind:?}_{pad}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                });
                pad += 1;
            }
        }
        let mut game = Game::with_cards(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("D122 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.start_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game
    }

    #[test]
    fn d122_definition_matches_ledger_spec_and_contract() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert_eq!(def.cost, vec![]);
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);

        match def.effects.as_slice() {
            [
                CardEffect::OnPlayGain {
                    good: Good::Clay,
                    amount: 2,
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
                assert_eq!(spec.frequency, AnytimeFrequency::OncePerRound);
                assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::Exchange {
                        rates: vec![AnytimeExchangeRate {
                            cost: vec![(Good::Food, 2)],
                            gain: vec![(Good::Clay, 2)],
                        }],
                        allow_batch_quantity: false,
                    }
                );
            }
            other => panic!("unexpected D122 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("valid D122 spec");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"],
            serde_json::json!({ "good": "clay", "amount": 2 })
        );
        assert_eq!(spec["effects"][1]["trigger"], "anytime");
        assert_eq!(spec["effects"][1]["optional"], true);
        assert_eq!(spec["effects"][1]["frequency"], "once_per_round");
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"],
            serde_json::json!({ "give": { "food": 2 }, "receive": { "clay": 2 } })
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("valid D122 contract");
        let ids: BTreeSet<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            ids,
            BTreeSet::from([
                "D122-on-play-gain-clay",
                "D122-exchange-food-for-clay",
                "D122-exchange-once-per-round",
            ])
        );
    }

    #[test]
    fn d122_is_auto_registered_in_default_registry_and_deal_pools() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert!(default_registry().get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let pool = card_set_for_game(players, true);
            let card = pool
                .definition(CARD)
                .unwrap_or_else(|| panic!("D122 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    /// Contract case `D122-on-play-gain-clay`: playing D122 immediately gains
    /// 2 clay, and the card is free to play with no prerequisite.
    #[test]
    fn d122_grants_two_clay_on_play() {
        let set = d122_set();
        let mut hand = vec![CARD.to_owned()];
        let mut p = Player::new(0, 0);
        assert!(can_play(
            &set,
            set.definition(CARD).expect("D122 defined"),
            &p,
            2,
            0
        ));
        play(&set, &mut hand, &mut p, CARD, CardKind::Occupation, 1, 0)
            .expect("D122 should be playable");
        assert_eq!(p.supply.clay, 2, "playing D122 immediately grants 2 clay");
        assert!(!hand.contains(&CARD.to_owned()));
        assert!(p.played_cards.iter().any(|id| id == CARD));
    }

    /// Contract case `D122-exchange-food-for-clay`: the owner pays 2 food and
    /// gains 2 clay through the real V10 free-action path.
    #[test]
    fn d122_exchange_pays_two_food_for_two_clay() {
        let mut game = d122_game(2, 1220);
        let p = game.public.active_player;
        assert_eq!(game.current_action_window(p), ActionWindow::OwnTurnBeforeWork);
        game.public.players[p].supply.set(Good::Food, 2);
        game.public.players[p].supply.set(Good::Clay, 0);

        let action = exchange_action();
        assert!(
            game.legal_anytime_actions(p).contains(&action),
            "D122 exchange must be offered with 2 food"
        );
        game.apply_free(p, action)
            .expect("D122 exchange must succeed");
        assert_eq!(game.public.players[p].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[p].supply.get(Good::Clay), 2);
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));
        game.validate().expect("valid state after D122 exchange");
    }

    /// Contract case `D122-exchange-once-per-round`: a second exchange in the
    /// same round is blocked, and the permission returns at the next round.
    #[test]
    fn d122_exchange_is_once_per_round_and_resets_next_round() {
        let mut game = d122_game(2, 1221);
        let p = game.public.active_player;
        game.public.players[p].supply.set(Good::Food, 4);
        game.public.players[p].supply.set(Good::Clay, 0);

        game.apply_free(p, exchange_action())
            .expect("first exchange succeeds");
        assert_eq!(game.public.players[p].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[p].supply.get(Good::Clay), 2);
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));

        assert!(
            !game.legal_anytime_actions(p).contains(&exchange_action()),
            "second exchange in the same round must not be offered"
        );
        assert!(game.apply_free(p, exchange_action()).is_err());
        assert_eq!(game.public.players[p].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[p].supply.get(Good::Clay), 2);

        game.start_round().expect("next round opens");
        assert_eq!(game.public.card_uses.get(CARD), None);
        assert_eq!(game.public.active_player, p);
        assert!(
            game.legal_anytime_actions(p).contains(&exchange_action()),
            "exchange must be available again in the next round"
        );
        game.apply_free(p, exchange_action())
            .expect("next-round exchange succeeds");
        assert_eq!(game.public.players[p].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[p].supply.get(Good::Clay), 4);
    }

    /// Insufficient food, batching, and non-owner calls are rejected with full
    /// rollback (no partial payment and no `card_uses` increment).
    #[test]
    fn d122_rejects_insufficient_food_batching_and_non_owner() {
        let mut game = d122_game(2, 1222);
        let owner = game.public.active_player;
        game.public.players[owner].supply.set(Good::Food, 1);

        assert!(
            !game.legal_anytime_actions(owner).contains(&exchange_action()),
            "no exchange with only 1 food"
        );
        let hash_before = game.state_hash();
        assert!(game.apply_free(owner, exchange_action()).is_err());
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 1);
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 0);
        assert_eq!(game.state_hash(), hash_before, "failed exchange rolls back");

        game.public.players[owner].supply.set(Good::Food, 4);
        let batch = FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: EXCHANGE_EFFECT_INDEX,
            payload: AnytimePayload::Quantity(2),
        };
        let hash_before = game.state_hash();
        assert!(
            game.apply_free(owner, batch).is_err(),
            "batching must not bypass the once-per-round limit"
        );
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 4);
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 0);
        assert_eq!(game.state_hash(), hash_before);

        let other = 1;
        game.public.players[other].supply.set(Good::Food, 2);
        assert!(
            game.legal_anytime_actions(other).is_empty(),
            "the purchase belongs to the D122 owner only"
        );
        assert!(game.apply_free(other, exchange_action()).is_err());
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 4);
        assert_eq!(game.public.players[other].supply.get(Good::Food), 2);
    }
}
