// B093 腹心の友 (Confidant) - per-card definition (Issue #3609).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authoritative text (ledger `data/bga-card-base-ledger.csv`, row B093,
// `card_text`): 「2か3か4ラウンド先までのラウンドスペースに、あなたの
// ストックから食料1ずつ置く。各ラウンドのはじめにその食料を取り戻し、
// 「種をまく」か「柵の建設」アクションを選んでできる。」
// Own-words summary: when played, the owner chooses 2, 3, or 4 consecutive
// upcoming rounds and places 1 food from their stock on each of those round
// spaces; at the start of each such round they get that food back and choose
// either a Sow action or a Build Fences action.
// Occupation, no play cost, no prerequisite, 0 printed points, played area.
//
// Interpretation of 「2か3か4ラウンド先まで」: the owner chooses a consecutive
// range of 2..=4 rounds starting from the next round (offsets 1..=N). This is
// the project's established reading in
// `docs/future-round-reservation-foundation.md` (B093 row: ChooseConsecutive
// for 2-4 rounds, food from stock, then ChooseAction Sow/Fence) and matches
// the existing `hard_cluster_2_ops::b093_schedule_food` helper (chosen_count
// in 2..=4, targets 1..=chosen_count) and the unofficial BGA wiki commentary
// (https://agricola.cloudfree.jp/?p=3164, checked 2026-12-26: "1手で4アクション
// もらえたら強い" and the round-13 remark). The spec JSON's shorter note
// ("place 1 food on rounds 2,3,4 ahead") describes a different reading; we
// follow the ledger text and the recorded project decision, and leave the
// spec JSON review status untouched.
//
// Existing vocabulary, no new variants:
// `CardEffect::OnPlayPlaceOnRoundSpaces` with
// `RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 }`,
// `RoundSpacePayload::Good { good: Food, amount: 1 }`,
// `RoundSpaceAction::ChooseAction { options: [Sow, Fence] }`,
// `from_supply: true`. `src/round_boundary.rs::live_web_round_space_entry`
// already names this exact (card_id, payload, action) shape for B093, so the
// Web round-boundary offer works without a new branch. The legacy
// `HardCluster2CardKind::B093Confidant` arm stays for serde/replay
// compatibility, but its definition leaves `cluster_two_cards()`; this file
// is the canonical definition and joins the default registry through
// build.rs -> all_per_card_definitions() -> verified_band_a_cards().

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload};

/// Returns the CardDefinition for B093 腹心の友 (Confidant).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B093".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 },
            payloads: vec![RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }],
            action: Some(RoundSpaceAction::ChooseAction {
                options: vec![
                    RoundSpaceGrantedAction::Sow,
                    RoundSpaceGrantedAction::Fence,
                ],
            }),
            from_supply: true,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardEffect, CardKind,
        PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{
        Config, Game, Good, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
    };
    use crate::pending::{PendingKind, PendingResolution};

    const CARD: &str = "B093";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B093.json"
    ));

    #[test]
    fn b093_definition_matches_ledger_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::ChooseConsecutive { min: 2, max: 4 },
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
                action: Some(RoundSpaceAction::ChooseAction {
                    options: vec![
                        RoundSpaceGrantedAction::Sow,
                        RoundSpaceGrantedAction::Fence,
                    ],
                }),
                from_supply: true,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B093 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
    }

    #[test]
    fn b093_is_registered_exactly_once() {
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
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("B093 in game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    fn game_with_b093_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .take(6)
            .map(|c| c.id.clone())
            .collect();
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .take(7)
            .map(|c| c.id.clone())
            .collect();
        let mut hand0 = vec![CARD.to_owned()];
        hand0.append(&mut occupations);
        hand0.extend(minors.iter().cloned());
        let mut hand1: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .skip(6)
            .take(7)
            .map(|c| c.id.clone())
            .collect();
        hand1.extend(
            set.definitions
                .iter()
                .filter(|c| c.kind == CardKind::MinorImprovement)
                .skip(7)
                .take(7)
                .map(|c| c.id.clone()),
        );
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3609,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .unwrap()
    }

    #[test]
    fn b093_reserves_food_from_stock_and_grants_sow_or_fence_at_round_start() {
        let mut game = game_with_b093_in_hand();
        let expected_action = Some(RoundSpaceAction::ChooseAction {
            options: vec![
                RoundSpaceGrantedAction::Sow,
                RoundSpaceGrantedAction::Fence,
            ],
        });
        // Lessons charges a food fee for playing the occupation, and B093
        // then moves 3 food from stock onto future round spaces.
        game.public.players[0].supply.set(Good::Food, 8);
        let food_before = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupationWithRoundSpaces {
                card_id: CARD.to_owned(),
                rounds: vec![2, 3, 4],
            },
        })
        .expect("play B093 choosing 2, 3, 4 rounds ahead");
        assert_eq!(game.public.players[0].supply.food, food_before - 3);
        for round in [2u8, 3, 4] {
            let deliveries = game.public.players[0]
                .round_space_deliveries
                .get(&round)
                .expect("reserved food on future round");
            assert_eq!(deliveries[0].card_id, CARD);
            assert_eq!(
                deliveries[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }
            );
            assert_eq!(deliveries[0].action, expected_action);
        }

        // Round 2 start: the reserved food is paid out before the Sow/Fence
        // choice is queued, so the choice never delays the food.
        game.start_round().unwrap();
        assert_eq!(game.public.round, 2);
        let pending = game.pending().expect("round 2 delivery offer");
        assert!(matches!(&pending.kind, PendingKind::RoundSpace { entries, .. }
            if entries.iter().any(|e| e.card_id == CARD && e.payload == RoundSpacePayload::Good { good: Good::Food, amount: 1 })));
        assert_eq!(game.public.players[0].supply.food, food_before - 2);
        // Declining the optional Sow/Fence action consumes only the round-2
        // delivery; the already-paid food is kept.
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, food_before - 2);
        assert!(!game.public.players[0]
            .round_space_deliveries
            .contains_key(&2));
        assert!(game.public.players[0]
            .round_space_deliveries
            .contains_key(&3));
        assert!(game.public.players[0]
            .round_space_deliveries
            .contains_key(&4));
        game.validate().unwrap();
    }

    #[test]
    fn b093_rejects_out_of_range_and_non_consecutive_round_selection() {
        let mut game = game_with_b093_in_hand();
        for rounds in [vec![1, 2], vec![2, 3, 4, 5], vec![2, 4]] {
            assert!(game
                .apply(Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupationWithRoundSpaces {
                        card_id: CARD.to_owned(),
                        rounds,
                    },
                })
                .is_err());
        }
    }
}
