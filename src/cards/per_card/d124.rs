// D124 密使 (Emissary) - per-card definition (Issue #3517).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authoritative effect (source of truth: data/bga-card-base-ledger.csv row
// D124 `card_text`, cross-checked against AgricolaDB D124 and the Japanese BGA
// wiki page ?p=2797 updated 2024-10-10):
//   「いつでも、ストックから品物1をこのカードの上に置いて石材1を得られる。
//     ただし、このカードにはそれぞれ異なる品物を置かなければならない。
//     （食料は品物とみなす。）」
//
// Confirmed accurately representable scope implemented here:
// - Identity (ledger row + data/bga-card-specs/D124.json): occupation, no play
//   cost, no printed prerequisite, 0 printed points, `post_play = played_area`,
//   eligible at 2, 3, and 4 players.
// - Timing & action: V10 `CardEffect::Anytime(AnytimeSpec)` on the shared
//   own-turn windows (`OwnTurnBeforeWork` / `OwnTurnAfterWork`), unlimited
//   uses per turn (`Unlimited`), `HardCommitImmediate` because placed goods
//   irreversibly leave the personal supply onto card storage, and
//   `triggers_downstream: false`.
// - Operation: `AnytimeActionKind::PlaceUniqueGoodOnCardForGain` over the seven
//   personal-supply goods (`Wood`, `Clay`, `Reed`, `Stone`, `Grain`,
//   `Vegetable`, `Food`; official 2016 Lookout Rules p.4 and Appendix §5) to
//   gain 1 `Good::Stone`. Placing a good inserts it irreversibly into this
//   card's V07 `PublicState::card_storage` `unique_types` set
//   (`CardStorageItem::Good(good)`), enforcing distinct good types (BGA bug
//   #165015) and excluding placed goods from supply, scoring, and tiebreak.
//
// Ruled on 2026-12-28 (docs/rule-decisions.md): only supply goods may be
// placed on the card (wood, clay, reed, stone, grain, vegetable, food; stone
// itself counts as a good and may be placed) and farmyard animals (sheep,
// boar, cattle) cannot be placed, following the official 2016 Rules p.4 and
// Appendix §5 that keep animals on the farmyard board.
//
// Still unresolved (kept open in data/bga-card-specs/D124.json
// `review.unresolved_fields` with `review.status = "needs_resolution"`):
// - Full V10 `anytime` window set beyond own-turn before/after work (off-turn
//   and harvest sub-windows remain the shared V10 engine boundary).
//
// Registration: build.rs collects this file into `all_per_card_definitions()`,
// which `verified_band_a_cards()` chains into `build_default_registry()` and
// `card_set_for_game(2/3/4, true)` exactly once without altering the fixed
// 58-card `verified_basic_card_set(2)` preset.
//
// Contract: data/bga-card-specs/D124.json and data/bga-card-tests/D124.json
// (cases `D124-exchange-wood-for-stone`, `D124-exchange-food-for-stone`,
// `D124-uniqueness-constraint`).

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D124 密使 (Emissary).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D124".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                allowed_goods: vec![
                    Good::Wood,
                    Good::Clay,
                    Good::Reed,
                    Good::Stone,
                    Good::Grain,
                    Good::Vegetable,
                    Good::Food,
                ],
                gain: vec![(Good::Stone, 1)],
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::card_definition;
    use crate::card_storage::CardStorageItem;
    use crate::cards::{
        all_per_card_definitions, can_play, card_definition as lookup_card_definition,
        card_set_for_game, default_registry, has_invalid_card_structure, play,
        verified_band_a_cards, verified_basic_card_set, AnytimeActionKind, AnytimeFrequency,
        AnytimeSpec, AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardSet,
        CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::Transition;
    use crate::score::{score, score_with_cards, ScoringInput};

    const CARD: &str = "D124";
    const EFFECT_INDEX: u8 = 0;
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D124.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D124.json"
    ));
    const EXPECTED_LEDGER_TEXT: &str = "いつでも、ストックから品物1をこのカードの上に置いて石材1を得られる。ただし、このカードにはそれぞれ異なる品物を置かなければならない。（食料は品物とみなす。）";
    const ALL_SEVEN_SUPPLY_GOODS: [Good; 7] = [
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Grain,
        Good::Vegetable,
        Good::Food,
    ];

    fn place_action(good: Good) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: EFFECT_INDEX,
            payload: AnytimePayload::PlaceGoodOnCard { good },
        }
    }

    fn pad_definition(id: String, kind: CardKind) -> CardDefinition {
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

    /// Look up an existing built-in card definition (`E124` / `E144`) by ID.
    fn builtin_card_def(id: &str) -> CardDefinition {
        let found = lookup_card_definition(id);
        found.unwrap_or_else(|| panic!("expected built-in card {id}"))
    }

    /// Build a two-player recordable game (`record_events = true`) with D124
    /// in play for seat 0 (or in seat 0's hand when `d124_in_hand` is true)
    /// and `E124` / `E144` pre-played when requested, preserving the exact
    /// 7+7 starting hand and card-location partition invariants.
    fn d124_game_setup(
        d124_in_hand: bool,
        seat0_has_e124: bool,
        seat1_has_e144: bool,
        seed: u64,
    ) -> Game {
        let mut definitions = vec![card_definition()];
        let mut seat0_occs = Vec::new();
        let mut seat1_occs = Vec::new();
        if !d124_in_hand {
            seat0_occs.push(CARD.to_owned());
        }
        if seat0_has_e124 {
            definitions.push(builtin_card_def("E124"));
            seat0_occs.push("E124".to_owned());
        }
        if seat1_has_e144 {
            definitions.push(builtin_card_def("E144"));
            seat1_occs.push("E144".to_owned());
        }

        let mut occ_idx = 0usize;
        let mut seat0_hand_occs = Vec::new();
        let mut seat1_hand_occs = Vec::new();
        if d124_in_hand {
            seat0_hand_occs.push(CARD.to_owned());
        }
        while seat0_hand_occs.len() < 7 {
            let id = format!("PAD_OCC_{occ_idx}");
            occ_idx += 1;
            definitions.push(pad_definition(id.clone(), CardKind::Occupation));
            seat0_hand_occs.push(id);
        }
        while seat1_hand_occs.len() < 7 {
            let id = format!("PAD_OCC_{occ_idx}");
            occ_idx += 1;
            definitions.push(pad_definition(id.clone(), CardKind::Occupation));
            seat1_hand_occs.push(id);
        }
        let mut seat0_hand_minors = Vec::new();
        let mut seat1_hand_minors = Vec::new();
        for i in 0..14usize {
            let id = format!("PAD_MIN_{i}");
            definitions.push(pad_definition(id.clone(), CardKind::MinorImprovement));
            if i < 7 {
                seat0_hand_minors.push(id);
            } else {
                seat1_hand_minors.push(id);
            }
        }
        let mut hand0 = seat0_hand_occs;
        hand0.extend(seat0_hand_minors);
        let mut hand1 = seat1_hand_occs;
        hand1.extend(seat1_hand_minors);

        let config = Config {
            seed,
            ..Config::default()
        };
        let card_set = CardSet { definitions };
        let hands = vec![hand0, hand1];
        let res = Game::with_cards_and_hands_with_start_player(config, card_set, hands, 0);
        let mut game = res.expect("D124 game setup");

        for id in &seat0_occs {
            game.cards.undealt.retain(|c| c != id);
            game.public.players[0].played_cards.push(id.clone());
        }
        for id in &seat1_occs {
            game.cards.undealt.retain(|c| c != id);
            game.public.players[1].played_cards.push(id.clone());
        }
        game.public.active_player = 0;
        game.public.start_player = 0;
        game
    }

    fn d124_game(seed: u64) -> Game {
        d124_game_setup(false, false, false, seed)
    }

    #[test]
    fn d124_definition_matches_ledger_spec_and_contract() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert!(!has_invalid_card_structure(
            def.points,
            &def.cost,
            &def.effects
        ));

        match def.effects.as_slice() {
            [CardEffect::Anytime(spec)] => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                        allowed_goods: ALL_SEVEN_SUPPLY_GOODS.to_vec(),
                        gain: vec![(Good::Stone, 1)],
                    }
                );
            }
            other => panic!("unexpected D124 effects: {other:?}"),
        }

        let d124_line = LEDGER.lines().find(|line| line.starts_with("D124,"));
        let ledger_line = d124_line.expect("D124 row present in base ledger CSV");
        assert!(ledger_line.contains(&format!(",{EXPECTED_LEDGER_TEXT},")));

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("valid D124 spec");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "needs_resolution");

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("valid D124");
        let ids: BTreeSet<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            ids,
            BTreeSet::from([
                "D124-exchange-wood-for-stone",
                "D124-exchange-food-for-stone",
                "D124-uniqueness-constraint",
            ])
        );

        for bad_action in [
            AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                allowed_goods: vec![],
                gain: vec![(Good::Stone, 1)],
            },
            AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                allowed_goods: vec![Good::Wood],
                gain: vec![],
            },
            AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                allowed_goods: vec![Good::Wood],
                gain: vec![(Good::Stone, 0)],
            },
        ] {
            let bad_effect = CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: bad_action,
            });
            assert!(has_invalid_card_structure(0, &[], &[bad_effect]));
        }
    }

    #[test]
    fn d124_is_auto_registered_in_default_registry_and_deal_pools() {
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
            let experimental = card_set_for_game(players, true);
            let def = experimental.definition(CARD);
            let def = def.unwrap_or_else(|| panic!("D124 must join the {players}-player pool"));
            assert_eq!(def.kind, CardKind::Occupation);
            assert!(def.cost.is_empty());
            assert_eq!(def.points, 0);
            assert!(card_set_for_game(players, false).definition(CARD).is_none());
        }
        let basic = verified_basic_card_set(2).expect("2-player basic preset");
        assert!(basic.definition(CARD).is_none());
        assert_eq!(basic.definitions.len(), 58);
    }

    #[test]
    fn d124_ordinary_occupation_play_via_lessons() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec![CARD.to_owned()];
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 1);
        let def = set.definition(CARD).expect("D124 defined");
        assert!(can_play(&set, def, &player, 1, 0));
        let played = play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        );
        assert!(played.is_ok());
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD.to_owned()]);
        assert_eq!(player.supply.get(Good::Wood), 1);
        assert_eq!(player.supply.get(Good::Stone), 0);
    }

    /// Contract case `D124-exchange-wood-for-stone` plus both own-turn V10
    /// windows (`OwnTurnBeforeWork` and `OwnTurnAfterWork`) and
    /// `HardCommitImmediate` transition reporting.
    #[test]
    fn d124_exchange_wood_for_stone_and_own_turn_windows() {
        let mut game = d124_game(1240);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Stone, 0);

        let wood_move = place_action(Good::Wood);
        assert!(game.legal_anytime_actions(0).contains(&wood_move));
        let transition = game.apply_free_with_transition(0, wood_move.clone());
        assert_eq!(transition, Ok(Transition::Completed));
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        let storage = game.public.card_storage(0, CARD);
        let storage = storage.expect("D124 storage initialized");
        assert!(storage.contains_unique(CardStorageItem::Good(Good::Wood)));
        assert_eq!(storage.distinct_type_count(), 1);
        assert!(!game.legal_anytime_actions(0).contains(&wood_move));
        game.validate()
            .expect("valid state after D124 wood placement");

        // `OwnTurnAfterWork` window (retained own turn after a work placement)
        // still allows placing a different distinct good (`Clay`).
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        assert!(!game.legal_anytime_actions(0).contains(&wood_move));
        let clay_move = place_action(Good::Clay);
        assert!(game.legal_anytime_actions(0).contains(&clay_move));
        let applied = game.apply_free(0, clay_move);
        assert!(applied.is_ok());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 2);
        let storage_after = game.public.card_storage(0, CARD);
        let storage_after = storage_after.expect("D124 storage present");
        assert_eq!(storage_after.distinct_type_count(), 2);
        game.validate().expect("valid state after OwnTurnAfterWork");
    }

    /// Contract case `D124-exchange-food-for-stone` and all seven personal-supply
    /// goods (including food and stone itself).
    #[test]
    fn d124_exchange_food_for_stone_and_all_seven_goods() {
        let mut game = d124_game(1241);
        for good in ALL_SEVEN_SUPPLY_GOODS {
            game.public.players[0].supply.set(good, 1);
        }
        let legal = game.legal_anytime_actions(0);
        for good in ALL_SEVEN_SUPPLY_GOODS {
            assert!(legal.contains(&place_action(good)), "expected {good:?}");
        }
        assert_eq!(legal.len(), ALL_SEVEN_SUPPLY_GOODS.len());

        for (idx, good) in ALL_SEVEN_SUPPLY_GOODS.into_iter().enumerate() {
            let stone_before = game.public.players[0].supply.get(Good::Stone);
            let applied = game.apply_free(0, place_action(good));
            assert!(applied.is_ok(), "placing {good:?} on D124 must succeed");
            // Each placement spends one `good` from the supply and gains one
            // Stone. For Stone itself the two cancel out, so the supply keeps
            // the Stone accumulated by the earlier iterations instead of
            // dropping to the single Stone the test seeded.
            let expected_stone = if good == Good::Stone {
                stone_before
            } else {
                stone_before + 1
            };
            let expected_good_after = if good == Good::Stone {
                expected_stone
            } else {
                0
            };
            assert_eq!(game.public.players[0].supply.get(good), expected_good_after);
            assert_eq!(game.public.players[0].supply.get(Good::Stone), expected_stone);
            let storage = game.public.card_storage(0, CARD);
            let storage = storage.expect("storage present");
            assert!(storage.contains_unique(CardStorageItem::Good(good)));
            assert_eq!(storage.distinct_type_count(), idx + 1);
        }
        assert!(game.legal_anytime_actions(0).is_empty());
        game.validate().expect("valid state after all seven goods");
    }

    /// Contract case `D124-uniqueness-constraint` (BGA bug #165015): the same
    /// good type cannot be placed twice on D124, while a different good can.
    #[test]
    fn d124_uniqueness_constraint_rejects_duplicate_good() {
        let mut game = d124_game(1242);
        game.public.players[0].supply.set(Good::Wood, 2);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Stone, 0);

        let first = game.apply_free(0, place_action(Good::Wood));
        assert!(first.is_ok());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);

        let dup = place_action(Good::Wood);
        assert!(!game.legal_anytime_actions(0).contains(&dup));
        let hash_before = game.state_hash();
        let storage_before = game.public.card_storage(0, CARD).cloned();
        assert!(game.apply_free(0, dup).is_err());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        assert_eq!(game.public.card_storage(0, CARD).cloned(), storage_before);
        assert_eq!(game.state_hash(), hash_before);

        // A different good (Clay) is still accepted.
        let second = game.apply_free(0, place_action(Good::Clay));
        assert!(second.is_ok());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 2);
        let storage = game.public.card_storage(0, CARD);
        let storage = storage.expect("storage present");
        assert_eq!(storage.distinct_type_count(), 2);
        game.validate()
            .expect("valid state after distinct placements");
    }

    #[test]
    fn d124_rejects_unaffordable_ineligible_payload_off_turn_and_overflow() {
        let mut game = d124_game(1243);
        // Unaffordable good (0 wood in supply).
        let wood_move = place_action(Good::Wood);
        assert!(!game.legal_anytime_actions(0).contains(&wood_move));
        let hash_before = game.state_hash();
        assert!(game.apply_free(0, wood_move).is_err());
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 0);
        assert!(game.public.card_storage(0, CARD).is_none());
        assert_eq!(game.state_hash(), hash_before);

        // Wrong payload shapes.
        game.public.players[0].supply.set(Good::Wood, 2);
        for bad_payload in [AnytimePayload::Simple, AnytimePayload::Quantity(1)] {
            let bad = FreeAction::CardAnytime {
                card_id: CARD.to_owned(),
                effect_index: EFFECT_INDEX,
                payload: bad_payload,
            };
            let before = game.state_hash();
            assert!(game.apply_free(0, bad).is_err());
            assert_eq!(game.public.players[0].supply.get(Good::Wood), 2);
            assert!(game.public.card_storage(0, CARD).is_none());
            assert_eq!(game.state_hash(), before);
        }

        // Ineligible good under a restricted allowed_goods list.
        let mut restricted_def = card_definition();
        restricted_def.effects = vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::PlaceUniqueGoodOnCardForGain {
                allowed_goods: vec![Good::Wood],
                gain: vec![(Good::Stone, 1)],
            },
        })];
        let mut restricted_game = d124_game(1244);
        // Keep every other definition (including the `PAD_*` filler cards the
        // starting hands reference) so the game still passes `validate()`.
        let mut restricted_defs = restricted_game.card_set.definitions().to_vec();
        for def in &mut restricted_defs {
            if def.id == CARD {
                *def = restricted_def.clone();
            }
        }
        restricted_game.replace_card_set(CardSet::new(restricted_defs));
        restricted_game.validate().expect("restricted game valid");
        restricted_game.public.players[0].supply.set(Good::Food, 1);
        let food_move = place_action(Good::Food);
        assert!(!restricted_game
            .legal_anytime_actions(0)
            .contains(&food_move));
        assert!(restricted_game.apply_free(0, food_move).is_err());
        assert_eq!(restricted_game.public.players[0].supply.get(Good::Food), 1);
        assert!(restricted_game.public.card_storage(0, CARD).is_none());

        // Non-owner / off-turn rejection.
        game.public.players[1].supply.set(Good::Wood, 1);
        assert!(game.legal_anytime_actions(1).is_empty());
        assert!(game.apply_free(1, place_action(Good::Wood)).is_err());
        assert_eq!(game.public.players[1].supply.get(Good::Wood), 1);
        assert!(game.public.card_storage(1, CARD).is_none());

        // Supply overflow on reward must fail atomically without panicking.
        game.public.players[0].supply.set(Good::Stone, u32::MAX);
        let overflow_before = game.state_hash();
        assert!(game.apply_free(0, place_action(Good::Wood)).is_err());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), u32::MAX);
        assert!(game.public.card_storage(0, CARD).is_none());
        assert_eq!(game.state_hash(), overflow_before);
    }

    #[test]
    fn d124_card_storage_is_irreversible_and_excluded_from_scoring_and_tiebreak() {
        let mut game = d124_game(1245);
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player.supply.set(Good::Wood, 1);
        game.public.players[0] = player.clone();

        let applied = game.apply_free(0, place_action(Good::Wood));
        assert!(applied.is_ok());
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);

        // End-game score & tiebreak read `Player::supply` only; the good
        // placed on D124 in `PublicState::card_storage` is not counted.
        let without_storage_score = score(&player);
        let with_storage_score = score(&game.public.players[0]);
        assert_eq!(with_storage_score.total, without_storage_score.total);
        assert_eq!(
            with_storage_score.tiebreak_resources,
            without_storage_score.tiebreak_resources
        );
        assert_eq!(with_storage_score.tiebreak_resources, 1);
        let card_input = ScoringInput::new(&game.public.players[0], 0);
        let card_scored = score_with_cards(card_input, &set);
        assert_eq!(card_scored.total, without_storage_score.total);
        assert_eq!(card_scored.tiebreak_resources, 1);
        assert_eq!(card_scored.categories.get("cards").copied().unwrap_or(0), 0);
    }

    #[test]
    fn d124_real_saved_storage_must_match_logged_replay() {
        let mut game = d124_game_setup(true, false, false, 1246);
        for action in [
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation { card_id: CARD.into() },
            },
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
        ] {
            game.apply(action).unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.current_action_window(0), ActionWindow::OwnTurnBeforeWork);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        let stone_before = game.public.players[0].supply.get(Good::Stone);
        game.apply_free(0, place_action(Good::Wood)).unwrap();
        assert_eq!(game.public.players[0].supply.get(Good::Wood), wood_before - 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), stone_before + 1);
        assert!(game.public.card_storage(0, CARD).unwrap().contains_unique(CardStorageItem::Good(Good::Wood)));
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().public, game.public);

        // The omitted unique item would permit purchasing Stone for the same
        // good again. Restamping this snapshot cannot make it canonical.
        let mut forged = game.clone();
        let storage = forged.public.card_storage.get_mut(&0).unwrap();
        assert!(storage.remove(CARD).is_some());
        if storage.is_empty() {
            forged.public.card_storage.remove(&0);
        }
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved D124 storage"), "{error}");
    }

    #[test]
    fn d124_play_save_load_replay_integrity_hash_and_e124_e144_non_interaction() {
        // 1. Full real-game flow with no unlogged state mutations: seat 0 takes
        //    Forest (+wood) and plays D124 on Lessons; seat 1 takes DayLaborer
        //    and ClayPit; round 2 opens on seat 0's OwnTurnBeforeWork so D124
        //    can place Wood for Stone and pass validate + save/load + replay.
        let mut game = d124_game_setup(true, false, false, 1246);
        assert!(game.cards.hands[0].contains(&CARD.to_owned()));
        let r1 = game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        });
        assert!(r1.is_ok(), "r1 Forest must succeed: {r1:?}");
        let r2 = game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        });
        assert!(r2.is_ok(), "r2 DayLaborer must succeed: {r2:?}");
        let r3 = game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        });
        assert!(r3.is_ok(), "r3 Lessons PlayOccupation D124 must succeed: {r3:?}");
        assert!(game.public.players[0]
            .played_cards
            .contains(&CARD.to_owned()));
        let r4 = game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        });
        assert!(r4.is_ok(), "r4 ClayPit must succeed: {r4:?}");
        assert_eq!(game.public.round, 2);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );

        let wood_before = game.public.players[0].supply.get(Good::Wood);
        assert!(wood_before >= 1);
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 0);

        // Placing Wood onto D124 and gaining 1 Stone mutates `Player::supply`
        // (wood -1, stone +1), so both `state_hash` (v5 supply material) and
        // `integrity_hash` change. Clearing `card_storage` alone keeps
        // `state_hash` stable while changing `integrity_hash`.
        let state_hash_before = game.state_hash();
        let integrity_before = game.integrity_hash();
        let applied = game.apply_free(0, place_action(Good::Wood));
        assert!(applied.is_ok(), "D124 apply_free must succeed: {applied:?}");
        assert_ne!(game.state_hash(), state_hash_before);
        assert_ne!(game.integrity_hash(), integrity_before);
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_before - 1
        );
        assert_eq!(game.public.players[0].supply.get(Good::Stone), 1);
        game.validate().expect("valid state after D124 placement");
        let replay_check = crate::validation::check_replay(&game);
        assert!(replay_check.is_ok(), "check_replay must pass: {replay_check:?}");
        let saved = game.save_json().expect("save_json succeeds");
        let restored = Game::load_json(&saved).expect("load_json succeeds");
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
        let restored_storage = restored.public.card_storage(0, CARD);
        let restored_storage = restored_storage.expect("restored D124 storage");
        assert!(restored_storage.contains_unique(CardStorageItem::Good(Good::Wood)));

        // Tampering with `card_storage` alone keeps `state_hash` but breaks
        // `integrity_hash`: goods stored on the card are not part of the v5
        // public supply material, yet they are covered by the integrity check.
        let mut tampered = restored.clone();
        tampered.public.card_storage.clear();
        assert_eq!(tampered.state_hash(), restored.state_hash());
        assert_ne!(tampered.integrity_hash(), restored.integrity_hash());

        // 2. E124 non-interaction: E124 blocks ordinary voluntary discard of
        //    Wood/Stone, while D124 placing Wood on D124 is still permitted.
        let mut e124_game = d124_game_setup(false, true, false, 1247);
        e124_game.public.players[0].supply.set(Good::Wood, 1);
        e124_game.public.players[0].supply.set(Good::Stone, 0);
        e124_game
            .validate()
            .expect("valid initial state with E124 + D124");
        let discard_wood = FreeAction::DiscardGood {
            good: Good::Wood,
            quantity: 1,
        };
        assert!(e124_game.apply_free(0, discard_wood).is_err());
        let placed_on_d124 = e124_game.apply_free(0, place_action(Good::Wood));
        assert!(
            placed_on_d124.is_ok(),
            "D124 placement under E124 must succeed: {placed_on_d124:?}"
        );
        assert_eq!(e124_game.public.players[0].supply.get(Good::Wood), 0);
        assert_eq!(e124_game.public.players[0].supply.get(Good::Stone), 1);
        assert!(e124_game.pending.is_none());
        e124_game.validate().expect("valid state with E124 + D124");

        // 3. E144 non-interaction: placing Wood on D124 to gain Stone is not a
        //    building-resource-to-food conversion and does not trigger E144.
        let mut e144_game = d124_game_setup(false, false, true, 1248);
        e144_game.public.players[0].supply.set(Good::Wood, 1);
        e144_game.public.players[1].supply.set(Good::Wood, 0);
        e144_game.public.players[1].supply.set(Good::Reed, 0);
        e144_game
            .validate()
            .expect("valid initial state with D124 + E144");
        let e144_applied = e144_game.apply_free(0, place_action(Good::Wood));
        assert!(e144_applied.is_ok(), "D124 with E144 must succeed: {e144_applied:?}");
        assert!(e144_game.pending.is_none());
        assert_eq!(e144_game.public.players[1].supply.get(Good::Wood), 0);
        assert_eq!(e144_game.public.players[1].supply.get(Good::Reed), 0);
        e144_game.validate().expect("valid state with D124 + E144");
    }
}
