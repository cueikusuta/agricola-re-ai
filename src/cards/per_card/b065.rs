// B065 小麦貯蔵庫 (Grain Depot) - per-card definition (Issue #3009, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「このカードを出すのに払ったのが木材/レンガ/石材なら、この先2/3/4ラウンドスペースに小麦1ずつ置く。
//     各ラウンドのはじめにその小麦を得る。」
// If you paid wood/clay/stone for this card, place 1 grain on each of the
// next 2/3/4 round spaces (wood -> 2, clay -> 3, stone -> 4, in the
// enumeration order of the card text). At the beginning of each of those
// rounds, take that grain. The mapping is confirmed in
// docs/rule-decisions.md (2026-12-04, Unofficial Compendium v4.1 + BGA
// #189848) and recorded in data/bga-card-specs/B065.json; the spec's
// `needs_resolution` status predates this card-specific wiring (the Rust
// definition is the execution authority, docs/agents/card-worker.md §1).
//
// Cost: 2 wood OR 2 clay OR 2 stone (ledger `cost_alternative`), expressed
// with the existing OnPlayPayAlternativeCost vocabulary (A004 幅木
// pattern): `cost` stays empty and the engine validates and pays exactly
// one whole branch via PlayMinorChoice.
//
// Placement: the span depends on which branch was paid, and play dispatch
// runs before the alternative payment is applied, so the placement rides
// the card-specific metadata effect OnPlayPlaceGrainByPaidMaterial
// (mirroring B041's OnPlayPlaceAlternatingPayloads). The action layer
// (`engine::selected_paid_material_round_space_card_set`, called from
// `engine::work` for Meeting Place / Major Improvement PlayMinorChoice)
// materializes it into a concrete OnPlayPlaceOnRoundSpaces with
// RoundSpaceTargets::NextN(2/3/4) for the chosen option before dispatch;
// a raw metadata effect is inert in the generic dispatcher. Collection
// rides StartRoundCollectOwnRoundSpace. Rounds past the last one (14) are
// dropped by RoundSpaceTargets::resolve, so a late play simply schedules
// fewer placements. Family-growth and renovation-bonus entry points keep
// failing closed for this choice card, as for the other
// alternative-cost cards. Spec: data/bga-card-specs/B065.json. Test
// contract: data/bga-card-tests/B065.json (B065-wood / B065-clay /
// B065-stone).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B065 小麦貯蔵庫 (Grain Depot).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B065".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![
                    vec![(Good::Wood, 2)],
                    vec![(Good::Clay, 2)],
                    vec![(Good::Stone, 2)],
                ],
            },
            CardEffect::OnPlayPlaceGrainByPaidMaterial {
                rounds_by_paid_good: vec![(Good::Wood, 2), (Good::Clay, 3), (Good::Stone, 4)],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::dispatch_start_round;
    use crate::cards::{
        all_per_card_definitions, apply_minor_choice, can_play, validate_minor_choice,
        verified_band_a_cards, verified_band_b_cards, CardEffect, CardKind, CardSet, CardState,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};

    use super::card_definition;

    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B065.json"
    ));

    fn b065_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn grain(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Grain,
            amount,
        }
    }

    /// Definition parity with the printed card (ledger card_text and spec
    /// `identity`/`play`/`effects`): minor improvement, 0 printed points,
    /// no prerequisites, the printed OR cost "2 木/2 レンガ/2 石" as the
    /// A004-style alternative-cost choice, the paid-material -> 2/3/4
    /// round-span table, and round-start collection.
    #[test]
    fn b065_definition_matches_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, "B065");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 0, "printed_points is 0");
        assert_eq!(
            card.cost,
            vec![],
            "the OR cost rides OnPlayPayAlternativeCost, not the base cost list"
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B065 prints no prerequisites"
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![
                        vec![(Good::Wood, 2)],
                        vec![(Good::Clay, 2)],
                        vec![(Good::Stone, 2)],
                    ],
                },
                CardEffect::OnPlayPlaceGrainByPaidMaterial {
                    rounds_by_paid_good: vec![
                        (Good::Wood, 2),
                        (Good::Clay, 3),
                        (Good::Stone, 4),
                    ],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file's definition into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends
    /// so B065 is dealt in registry games (the shared route B014/B044/B046
    /// ride, band letter notwithstanding). The band-B pool chains no
    /// per-card definitions, so B065 must not appear there.
    #[test]
    fn b065_joins_the_band_a_per_card_route_and_not_band_b() {
        assert!(
            all_per_card_definitions()
                .iter()
                .any(|card| card.id == "B065"),
            "B065 must be collected by the generated per-card registration"
        );
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == "B065"),
            "B065 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == "B065"),
            "verified_band_b_cards chains no per-card definitions"
        );
    }

    /// The printed cost is an OR choice of whole branches: the card is
    /// playable with either material alone, never with a mix that covers
    /// no branch, and the engine's explicit choice pays exactly the
    /// selected branch.
    #[test]
    fn b065_alternative_cost_is_2_wood_or_2_clay_or_2_stone() {
        let set = b065_set();
        let card = set.definition("B065").expect("B065 in the test set");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "no resources at all");
        p.supply.wood = 2;
        p.supply.clay = 1;
        p.supply.stone = 1;
        // Wood alone pays option 0 even when other materials are present.
        assert!(can_play(&set, card, &p, 1, 0), "2 wood pays option 0");
        p.supply.wood = 1;
        p.supply.clay = 2;
        p.supply.stone = 1;
        assert!(can_play(&set, card, &p, 1, 0), "2 clay pays option 1");
        p.supply.wood = 1;
        p.supply.clay = 1;
        p.supply.stone = 2;
        assert!(can_play(&set, card, &p, 1, 0), "2 stone pays option 2");
        p.supply.wood = 1;
        p.supply.clay = 1;
        p.supply.stone = 1;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "1 of each covers no whole branch"
        );

        // The engine's choice validates and pays one whole branch.
        p.supply.wood = 2;
        p.supply.clay = 2;
        p.supply.stone = 2;
        validate_minor_choice(card, &p, 0).expect("option 0 = 2 wood");
        validate_minor_choice(card, &p, 1).expect("option 1 = 2 clay");
        validate_minor_choice(card, &p, 2).expect("option 2 = 2 stone");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay 2 clay");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 2, "the clay branch never touches the wood");
        assert_eq!(p.supply.stone, 2, "the clay branch never touches the stone");
    }

    /// The test contract data/bga-card-tests/B065.json pins the
    /// paid-material -> marked-round-count table (2/3/4); the production
    /// test below proves the same table through real plays.
    #[test]
    fn b065_test_contract_pins_the_paid_material_table() {
        let contract: serde_json::Value =
            serde_json::from_str(TESTS).expect("B065 contract JSON");
        let cases = contract["cases"].as_array().expect("cases array");
        assert_eq!(cases.len(), 3, "B065 contract must have 3 cases");
        let expected: [(&str, &str, u64); 3] = [
            ("B065-wood", "wood", 2),
            ("B065-clay", "clay", 3),
            ("B065-stone", "stone", 4),
        ];
        for (id, paid_material, marked_rounds_count) in expected {
            let case = cases
                .iter()
                .find(|case| case["id"] == id)
                .unwrap_or_else(|| panic!("missing contract case {id}"));
            assert_eq!(
                case["setup"]["paid_material"], paid_material,
                "{id}: paid material"
            );
            assert_eq!(
                case["expected"]["marked_rounds_count"], marked_rounds_count,
                "{id}: marked round count"
            );
        }
    }

    /// Engine production path (B044's proven fixture shape): fixed 7+7
    /// hands per seat, B065 played from seat 0's hand through the Meeting
    /// Place action with an explicit choice index. The chosen branch is
    /// paid and the round-space markings follow the paid material: a
    /// round-1 wood play marks rounds 2-3, clay marks rounds 2-4, and
    /// stone marks rounds 2-5, each with 1 grain.
    #[test]
    fn b065_production_play_marks_by_paid_material() {
        for (option, good, marked) in [
            (0usize, Good::Wood, vec![2_u8, 3]),
            (1, Good::Clay, vec![2, 3, 4]),
            (2, Good::Stone, vec![2, 3, 4, 5]),
        ] {
            let mut game = b065_game();
            game.public.players[0].supply.set(good, 2);

            game.apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinorChoice {
                    card_id: "B065".to_owned(),
                    option,
                },
            })
            .unwrap_or_else(|e| panic!("playing B065 option {option} should succeed: {e}"));

            let owner = &game.public.players[0];
            assert_eq!(
                owner.supply.get(good),
                0,
                "option {option}: the chosen branch is paid"
            );
            assert_eq!(owner.supply.wood, 0);
            assert_eq!(owner.supply.clay, 0);
            assert_eq!(owner.supply.stone, 0);
            assert!(
                owner.played_cards.iter().any(|id| id == "B065"),
                "B065 stays in the played area"
            );
            let keys: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
            assert_eq!(keys, marked, "option {option}: marked rounds follow the paid material");
            for round in &marked {
                let deliveries = &owner.round_space_deliveries[round];
                assert_eq!(deliveries.len(), 1, "round {round}: exactly one marking");
                assert_eq!(deliveries[0].payload, grain(1), "round {round}: 1 grain");
                assert_eq!(deliveries[0].card_id, "B065", "round {round}: source card");
            }
        }
    }

    /// A stone play in round 13 has only round 14 left: the 1st, 2nd and
    /// 3rd placements (rounds 14, 15, 16) collapse to the single existing
    /// round space, and the rest are dropped rather than clamped.
    #[test]
    fn b065_late_play_marks_only_the_remaining_rounds() {
        let mut game = b065_game();
        game.public.round = 13;
        game.public.players[0].supply.stone = 2;

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "B065".to_owned(),
                option: 2,
            },
        })
        .expect("playing B065 in round 13 should succeed");

        let owner = &game.public.players[0];
        let keys: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(keys, vec![14], "rounds past 14 are discarded");
        assert_eq!(owner.round_space_deliveries[&14][0].payload, grain(1));
    }

    /// 「各ラウンドのはじめにその小麦を得る」: each marking is collected at
    /// the start of its own round, through the same round-start dispatch
    /// B046's test uses.
    #[test]
    fn b065_markings_are_collected_at_the_start_of_each_round() {
        let mut game = b065_game();
        game.public.players[0].supply.wood = 2;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "B065".to_owned(),
                option: 0,
            },
        })
        .expect("playing B065 (wood) should succeed");
        assert_eq!(game.public.players[0].round_space_deliveries.len(), 2);

        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let mut p = game.public.players.into_iter().next().unwrap();
        collect_round(&set, &mut p, 2);
        assert_eq!(p.supply.grain, 1, "round 2 start pays the first grain");
        collect_round(&set, &mut p, 3);
        assert_eq!(p.supply.grain, 2, "round 3 start pays the second grain");
        assert!(p.round_space_deliveries.is_empty());
    }

    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        *player = players.into_iter().next().unwrap();
    }

    fn b065_game() -> Game {
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec!["B065".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "B065" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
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
        .expect("B065 scenario game setup")
    }
}
