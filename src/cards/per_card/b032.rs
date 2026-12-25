// B032 煮沸釜 (Kettle) - per-card definition (Issue #2877, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRateWithPoints, AnytimeFrequency, AnytimeSpec,
    AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardRequirement, CommitBoundary,
    PostPlayDestination,
};
use crate::model::{Crop, Good};

/// Returns the CardDefinition for B032 煮沸釜 (Kettle).
///
/// Minor improvement, cost 1 clay, 0 printed points, prerequisite 小麦畑1
/// (at least 1 field holding grain — the same `grain_field_count` semantics
/// the sibling A026/E061/C025 cards map to `CardRequirement::MinimumCropFields`).
/// The operating body text is the ledger `card_text` (row B032 of
/// `data/bga-card-base-ledger.csv`): いつでも小麦1/3/5を、食料3/4/5と
/// ボーナス0/1/2点に交換できる。
///
/// The effect is a V10 anytime free action: at any time the owner may choose
/// exactly one of the three printed tiers — 1 wheat -> 3 food + 0 points,
/// 3 wheat -> 4 food + 1 point, or 5 wheat -> 5 food + 2 points. Intermediate
/// amounts are not exchange rates, and one exchange never combines tiers, so
/// `allow_batch_quantity` stays false; separate repeated uses stay legal
/// (spec `frequency: every_use`, BGA-confirmed discrete rates in
/// data/bga-card-specs/B032.json). Bonus points ride the shared owner
/// counter `Player::bonus_points` like the harvest-feeding exchanges
/// (`FeedingExchangeOption::receive_points`, E153). Wired through the shared
/// V10 Anytime mechanism with the new `AnytimeActionKind::ExchangeWithPoints`
/// variant (enum tail; existing serde bytes and `CardSet::content_hash` are
/// untouched) and the two-tier own-turn window profile of D162 レンガ焼き
/// (OwnTurnBeforeWork + OwnTurnAfterWork); the printed timing on other
/// players' turns and the harvest sub-windows stay deferred to the V10
/// boundary wiring (Issue #2636) exactly as for A071.
///
/// Sources: ledger `card_text` (operating authority), spec JSON references
/// https://agricola.cloudfree.jp/?p=3225 (BGA wiki card page) and the official
/// Consul Dirigens rules PDF the deck ships in
/// (https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf).
/// Spec: data/bga-card-specs/B032.json, test contract:
/// data/bga-card-tests/B032.json (B032-exchange-1 / B032-exchange-3 /
/// B032-exchange-5).
///
/// Rulings checked 2026-12-25 (AGENTS.md item 3). The printed text is the
/// primary source; no B032-specific official FAQ entry was found.
/// - AgricolaDB (https://db.agricolajp.dev/AG2/card/B032/, unofficial card
///   database, checked 2026-12-25) prints the same Japanese sentence.
/// - The designer's card page (http://playagricola.com/Agricola/Cards/index.php?id=8210,
///   unofficial, checked 2026-12-25) carries the same English sentence; its
///   2017-10-19 errata note records the tiers changing from 1/2/3 to 1/3/5
///   grain, so the current 1/3/5 text is the one implemented.
/// - The Unofficial Agricola Revised Edition Compendium v4.1 (unofficial,
///   community document found by web search 2026-12-25) prints the same B032
///   sentence with no errata entry.
/// - The BGA Japanese card wiki (https://agricola.cloudfree.jp/?p=3225,
///   unofficial, checked 2026-12-25) matches the ledger row: minor improvement,
///   prerequisite 小麦畑1, cost 1 clay, no printed points.
///
/// No source contradicts the ledger text, so no ruling question is open.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B032".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumCropFields {
                    crop: Crop::Grain,
                    number: 1,
                },
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::ExchangeWithPoints {
                    rates: vec![
                        AnytimeExchangeRateWithPoints {
                            cost: vec![(Good::Grain, 1)],
                            gain: vec![(Good::Food, 3)],
                            points: 0,
                        },
                        AnytimeExchangeRateWithPoints {
                            cost: vec![(Good::Grain, 3)],
                            gain: vec![(Good::Food, 4)],
                            points: 1,
                        },
                        AnytimeExchangeRateWithPoints {
                            cost: vec![(Good::Grain, 5)],
                            gain: vec![(Good::Food, 5)],
                            points: 2,
                        },
                    ],
                    allow_batch_quantity: false,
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
        can_play, card_set_for_game, verified_band_a_cards, verified_band_b_cards,
        verified_basic_card_set, AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind,
        CardEffect, CardKind, CardRequirement, CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{Config, Crop, Game, Good, Player, Space, Tile};

    const CARD: &str = "B032";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B032.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B032.json"
    ));
    /// The ledger row the Issue names as the operating authority.
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b032_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "B032");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule:
                    CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 1,
                    },
            }, CardEffect::Anytime(spec)] => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
                assert!(!spec.triggers_downstream);
                match &spec.action {
                    AnytimeActionKind::ExchangeWithPoints {
                        rates,
                        allow_batch_quantity,
                    } => {
                        assert!(
                            !allow_batch_quantity,
                            "the three printed tiers are discrete; one exchange never combines them"
                        );
                        let tiers: Vec<(u32, u32, u32)> = rates
                            .iter()
                            .map(|rate| {
                                let grain = rate
                                    .cost
                                    .iter()
                                    .find(|(good, _)| *good == Good::Grain)
                                    .map(|(_, amount)| *amount)
                                    .unwrap_or(0);
                                let food = rate
                                    .gain
                                    .iter()
                                    .find(|(good, _)| *good == Good::Food)
                                    .map(|(_, amount)| *amount)
                                    .unwrap_or(0);
                                (grain, food, rate.points)
                            })
                            .collect();
                        assert_eq!(tiers, vec![(1, 3, 0), (3, 4, 1), (5, 5, 2)]);
                    }
                    other => panic!("unexpected B032 anytime action: {other:?}"),
                }
            }
            other => panic!("unexpected B032 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B032 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "煮沸釜");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "clay", "amount": 1 }])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{
                "predicate": "has_grain_field",
                "params": { "count": 1 },
                "negate": false
            }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "anytime");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        let rates = &effect["steps"][0]["params"]["rates"];
        assert_eq!(rates.as_array().map(Vec::len), Some(3));
        assert_eq!(
            rates[0]["give"],
            serde_json::json!([{ "good": "grain", "amount": 1 }])
        );
        assert_eq!(
            rates[0]["receive"],
            serde_json::json!([{ "good": "food", "amount": 3 }])
        );
        assert_eq!(rates[0]["points"], 0);
        assert_eq!(rates[1]["points"], 1);
        assert_eq!(rates[2]["points"], 2);

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("B032 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec!["B032-exchange-1", "B032-exchange-3", "B032-exchange-5"]
        );
    }

    #[test]
    fn b032_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain B032 at every count.
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == CARD),
            "verified_band_b_cards chains no per-card definitions"
        );
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("B032 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 1)]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play path ----------------

    /// 小麦畑1 prerequisite: the play is refused while the owner keeps no
    /// standing grain field and allowed once one exists; the 1-clay cost is
    /// checked independently.
    #[test]
    fn b032_requires_a_grain_field_to_play() {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let def = set.definition(CARD).expect("B032 in the set");
        let mut player = Player::new(0, 0);
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "no grain field and no clay must refuse the play"
        );
        player.supply.clay = 1;
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "clay without a grain field must still refuse the play"
        );
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(
            can_play(&set, def, &player, 5, 0),
            "one grain field plus 1 clay must allow the play"
        );
        player.supply.clay = 0;
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "the 1-clay cost is still required"
        );
    }

    /// Two-player game where seat 0 owns B032, sits to move in the pre-work
    /// window, holds `grain` wheat and one standing grain field.
    fn game_with_b032(grain: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 32,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        game.public.players[0].supply.grain = grain;
        // The 2-player setup grants 3 starting food; pin the stock to 0 so the
        // contract assertions below read the tier gains as absolute values.
        game.public.players[0].supply.food = 0;
        game
    }

    /// The tier-`rate_idx` exchange of effect index 1 (0 is the prerequisite).
    fn exchange(rate_idx: u8) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 1,
            payload: AnytimePayload::RateMix(vec![(rate_idx, 1)]),
        }
    }

    /// Contract B032-exchange-1/3/5: each printed tier pays its whole wheat
    /// cost and grants exactly its food and bonus points.
    #[test]
    fn b032_exchanges_follow_the_three_test_contract_tiers() {
        let cases = [
            // (setup grain, tier, food gained, bonus points)
            (1_u32, 0_u8, 3_u32, 0_i32),
            (3, 1, 4, 1),
            (5, 2, 5, 2),
        ];
        for (setup, tier, food, points) in cases {
            let mut game = game_with_b032(setup);
            assert_eq!(
                game.current_action_window(0),
                ActionWindow::OwnTurnBeforeWork
            );
            assert!(
                game.legal_anytime_actions(0).contains(&exchange(tier)),
                "tier {tier} must be offered with {setup} wheat"
            );
            game.apply_free(0, exchange(tier))
                .unwrap_or_else(|e| panic!("tier {tier} exchange failed: {e}"));
            let player = &game.public.players[0];
            assert_eq!(player.supply.grain, 0, "the tier pays its whole cost");
            assert_eq!(player.supply.food, food);
            assert_eq!(player.bonus_points, points);
        }
    }

    /// Intermediate wheat amounts are not exchange rates: with 2 wheat only
    /// the 1-wheat tier is offered, with 4 wheat the 5-wheat tier is not, and
    /// rejected exchanges pay nothing (transactional rollback).
    #[test]
    fn b032_rejects_intermediate_amounts() {
        let mut game = game_with_b032(2);
        let legal = game.legal_anytime_actions(0);
        assert!(legal.contains(&exchange(0)));
        assert!(!legal.contains(&exchange(1)));
        assert!(!legal.contains(&exchange(2)));
        assert!(game.apply_free(0, exchange(1)).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 2);
        assert_eq!(player.supply.food, 0);

        let mut game = game_with_b032(4);
        assert!(!game.legal_anytime_actions(0).contains(&exchange(2)));
        assert!(game.apply_free(0, exchange(2)).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 4);
        assert_eq!(player.supply.food, 0);
    }

    /// One free action never combines or repeats tiers (no batch quantity),
    /// while separate repeated 1-wheat exchanges are each a legal use.
    #[test]
    fn b032_never_combines_tiers_but_allows_repeated_uses() {
        let mut game = game_with_b032(5);
        let legal = game.legal_anytime_actions(0);
        assert!(legal.contains(&exchange(0)));
        assert!(legal.contains(&exchange(1)));
        assert!(legal.contains(&exchange(2)));
        let mixed = FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 1,
            payload: AnytimePayload::RateMix(vec![(0, 1), (1, 1)]),
        };
        assert!(game.apply_free(0, mixed).is_err(), "tiers cannot be mixed");
        let doubled = FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 1,
            payload: AnytimePayload::Quantity(2),
        };
        assert!(
            game.apply_free(0, doubled).is_err(),
            "one exchange is one tier use, never a batch"
        );
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 5, "rejected exchanges pay nothing");
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.bonus_points, 0);

        // Two separate 1-wheat exchanges in the same turn are each legal.
        game.apply_free(0, exchange(0)).expect("first 1-wheat tier");
        game.apply_free(0, exchange(0))
            .expect("second 1-wheat tier");
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 3);
        assert_eq!(player.supply.food, 6);
        assert_eq!(player.bonus_points, 0, "the 1-wheat tier awards no points");
    }

    /// The anytime window stays closed on another player's turn (the printed
    /// timing across other turns is deferred to the V10 boundary wiring,
    /// Issue #2636, exactly as for A071/D162).
    #[test]
    fn b032_is_rejected_outside_the_owners_turn() {
        let mut game = game_with_b032(1);
        game.public.active_player = 1;
        assert!(!game.legal_anytime_actions(0).contains(&exchange(0)));
        assert!(game.apply_free(0, exchange(0)).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 1);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.bonus_points, 0);
    }

    // ---------------- declared windows & post-play prerequisites ----------------

    /// The second declared window (`OwnTurnAfterWork`) accepts the exchange
    /// too, using the A071/D013 fixture for an explicitly retained own turn.
    #[test]
    fn b032_exchanges_in_the_own_turn_after_work_window() {
        let mut game = game_with_b032(3);
        game.public.work_quota[0] = 2;
        game.commit_worker_placement(0, Space::DayLaborer);
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        assert!(game.legal_anytime_actions(0).contains(&exchange(1)));
        game.apply_free(0, exchange(1))
            .expect("tier 2 exchange must succeed after work");
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 0, "the tier pays its whole cost");
        assert_eq!(player.supply.food, 4);
        assert_eq!(player.bonus_points, 1);
    }

    /// 小麦畑1 gates only the play: once B032 is in play, plowing the grain
    /// field leaves every printed tier usable.
    #[test]
    fn b032_exchange_does_not_depend_on_the_grain_field_after_play() {
        let mut game = game_with_b032(3);
        game.public.players[0].farm[2].tile = Tile::Empty;
        assert!(game.legal_anytime_actions(0).contains(&exchange(1)));
        game.apply_free(0, exchange(1))
            .expect("exchange stays legal without a standing grain field");
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 0, "the tier pays its whole cost");
        assert_eq!(player.supply.food, 4);
        assert_eq!(player.bonus_points, 1);
    }

    /// Without wheat no tier is offered, and a refused exchange changes no
    /// supply and awards no bonus points.
    #[test]
    fn b032_offers_no_tier_without_wheat() {
        let mut game = game_with_b032(0);
        let legal = game.legal_anytime_actions(0);
        assert!(!legal.contains(&exchange(0)));
        assert!(!legal.contains(&exchange(1)));
        assert!(!legal.contains(&exchange(2)));
        assert!(game.apply_free(0, exchange(0)).is_err());
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.bonus_points, 0);
    }

    // ---------------- ledger card_text parity ----------------

    /// The Issue names the ledger `card_text` as the operating authority, so
    /// the registered definition is cross-checked against the B032 ledger row
    /// itself (column indices follow the ledger header), not only against the
    /// spec JSON.
    #[test]
    fn b032_definition_matches_the_ledger_card_text_row() {
        let row = LEDGER
            .lines()
            .find(|line| line.starts_with("B032,"))
            .expect("the ledger must carry a B032 row");
        let columns: Vec<&str> = row.split(',').collect();
        assert_eq!(columns[0], CARD);
        assert_eq!(columns[1], "B");
        assert_eq!(columns[2], "minor_improvement");
        assert_eq!(columns[3], "煮沸釜");
        assert_eq!(columns[4], "Kettle");
        assert_eq!(columns[5], "minor_improvement");
        assert_eq!(columns[6], "clay:1");
        assert_eq!(columns[7], "none");
        assert_eq!(columns[8], "小麦畑1");
        assert_eq!(columns[9], "0");
        assert_eq!(columns[26], "inventory_only");
        assert_eq!(columns[27], "tested");
        let printed = columns[32];
        assert_eq!(printed, "いつでも小麦1/3/5を、食料3/4/5とボーナス0/1/2点に交換できる。");
        // The printed sentence transcribes to exactly the three discrete tiers.
        assert!(printed.starts_with("いつでも"));
        assert!(printed.contains("小麦1/3/5"));
        assert!(printed.contains("食料3/4/5"));
        assert!(printed.contains("ボーナス0/1/2点"));

        let definition = card_definition();
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite { rule }, CardEffect::Anytime(spec)] => {
                assert_eq!(
                    *rule,
                    CardRequirement::MinimumCropFields {
                        crop: Crop::Grain,
                        number: 1,
                    }
                );
                match &spec.action {
                    AnytimeActionKind::ExchangeWithPoints { rates, .. } => {
                        let tiers: Vec<(u32, u32, u32)> = rates
                            .iter()
                            .map(|rate| {
                                let grain = rate
                                    .cost
                                    .iter()
                                    .find(|(good, _)| *good == Good::Grain)
                                    .map(|(_, amount)| *amount)
                                    .unwrap_or(0);
                                let food = rate
                                    .gain
                                    .iter()
                                    .find(|(good, _)| *good == Good::Food)
                                    .map(|(_, amount)| *amount)
                                    .unwrap_or(0);
                                (grain, food, rate.points)
                            })
                            .collect();
                        assert_eq!(tiers, vec![(1, 3, 0), (3, 4, 1), (5, 5, 2)]);
                    }
                    other => panic!("unexpected B032 anytime action: {other:?}"),
                }
            }
            other => panic!("unexpected B032 effects: {other:?}"),
        }
    }

    /// The printed 「ボーナス0/1/2点」 is a scoring bonus, not printed card
    /// value: the 5-wheat tier's +2 must land in `Player::bonus_points`, be
    /// counted by the final scoring table, and never enter `card_points`.
    #[test]
    fn b032_bonus_points_reach_the_final_score_and_are_not_card_points() {
        let mut game = game_with_b032(5);
        game.apply_free(0, exchange(2)).expect("5-wheat tier");
        let player = game.public.players[0].clone();
        assert_eq!(player.bonus_points, 2);
        assert_eq!(player.card_points, 0, "B032 prints 0 points");

        let scored = crate::score::score(&player);
        assert_eq!(scored.categories.get("bonus_points"), Some(&2));
        assert_eq!(
            scored.categories.get("cards"),
            Some(&(player.card_points + player.animal_acquisition_bonus_points))
        );

        // Dropping exactly the bonus must lower the final total by 2 and
        // nothing else, proving the grant is scored as a bonus.
        let mut without_bonus = player.clone();
        without_bonus.bonus_points = 0;
        let rescored = crate::score::score(&without_bonus);
        assert_eq!(scored.total - rescored.total, 2);
    }

    /// The exchange is a free action: it places no worker, advances no round
    /// or active player, and leaves the opponent's whole state untouched.
    #[test]
    fn b032_exchange_is_a_pure_free_action() {
        let mut game = game_with_b032(5);
        let workers = game.public.workers_placed.clone();
        let round = game.public.round;
        let active_player = game.public.active_player;
        let opponent = game.public.players[1].clone();
        game.apply_free(0, exchange(2)).expect("5-wheat tier");
        assert_eq!(game.public.workers_placed, workers);
        assert_eq!(game.public.round, round);
        assert_eq!(game.public.active_player, active_player);
        assert_eq!(game.public.players[1], opponent);
    }
}
