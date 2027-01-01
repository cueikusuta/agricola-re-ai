// D112 若い農夫 (Young Farmer) - per-card definition (Issue #3564).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authoritative text (ledger `data/bga-card-base-ledger.csv`, row D112,
// `card_text`): 「アクションスペース「大きい進歩」を使用するたび、追加で小麦1を得て、その後「種をまく」アクションを行える。」
// Translation in our own words: each time the owner uses the Major
// Improvement space, they gain 1 grain and afterwards may take a Sow action.
// Occupation, no play cost, no prerequisite, 0 printed points, played area.
// Sources: ledger row D112 (primary text for this issue), spec
// data/bga-card-specs/D112.json (bga_checked, no unresolved fields; cites a
// third-party BGA wiki card page, agricola.cloudfree.jp/?p=2809, checked
// 2026-11-09), and the 2016 Lookout Revised Edition appendix entry for
// Consul Dirigens (the spec's official-rule reference). No official ruling
// ambiguity remains for this effect: the printed/tier-2 ledger text and the
// spec agree on both the +1 grain and the optional subsequent sow.
//
// Registration: build.rs collects this file into all_per_card_definitions().
// verified_band_d_cards() chains this exact id by the D056/D114/D145
// precedent, and verified_band_a_cards() drops it by exact id, so the
// default registry receives D112 exactly once. The band-D literal was
// removed in this change (a second `id: "D112"` literal would duplicate
// the definition site).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for D112 若い農夫 (Young Farmer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D112".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterWorkerGain {
                space: Space::MajorImprovement,
                good: Good::Grain,
                amount: 1,
            },
            CardEffect::AfterWorkerSpaceGrantSowOnSpace {
                space: Space::MajorImprovement,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_band_d_cards,
        CardEffect, CardKind, PostPlayDestination,
    };
    use crate::card_events::dispatch_after_worker_with_previous;
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{PendingKind, Transition};
    use crate::turn_flow_ops::GrantedActionKind;

    const CARD: &str = "D112";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D112.json"
    ));

    #[test]
    fn d112_definition_matches_ledger_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::MajorImprovement,
                    good: Good::Grain,
                    amount: 1,
                },
                CardEffect::AfterWorkerSpaceGrantSowOnSpace {
                    space: Space::MajorImprovement,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D112 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
    }

    #[test]
    fn d112_is_registered_exactly_once() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D112 exactly once"
        );
        assert_eq!(
            verified_band_d_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "band-D pool must chain D112 exactly once"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            0,
            "band-A pool must drop D112 to avoid a duplicate registration site"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("D112 in game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    fn dispatch_after_worker(
        game: &mut Game,
        player: usize,
        space: Space,
        worker_ordinal: u8,
    ) -> Transition {
        let previous = game.public.players[player].clone();
        dispatch_after_worker_with_previous(
            &game.card_set,
            player,
            space,
            None,
            &mut game.cards,
            &mut game.public.players,
            &mut game.public.improvement_market,
            &mut game.delayed_well,
            game.public.round,
            game.public.start_player,
            &game.public.used,
            &mut game.public.accumulations,
            &game.public.animal_accumulations,
            &mut game.event_budget,
            &mut game.public.card_uses,
            &mut game.public.card_uses_game,
            &game.card_use_limits,
            &mut game.pending,
            true,
            &mut game.public.well_food_schedule,
            Some(previous),
            None,
            None,
            worker_ordinal,
            game.public.revealed.clone(),
        )
        .expect("after-worker dispatch")
    }

    #[test]
    fn d112_gains_grain_and_grants_optional_sow_on_major_improvement() {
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

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("game with D112 in hand");
        // An empty field makes the granted sow actionable.
        game.public.players[0].farm[0].tile = crate::model::Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].played_cards.push(CARD.to_owned());

        let grain_before = game.public.players[0].supply.grain;
        dispatch_after_worker(&mut game, 0, Space::MajorImprovement, 1);
        assert_eq!(
            game.public.players[0].supply.grain,
            grain_before + 1,
            "D112 grants 1 grain on Major Improvement use"
        );
        assert!(
            matches!(
                game.pending.as_ref().map(|p| &p.kind),
                Some(PendingKind::GrantedAction {
                    source_card,
                    action: GrantedActionKind::Sow,
                    optional: true,
                    ..
                }) if source_card == CARD
            ),
            "D112 must offer the optional sow action as a decision"
        );
        assert!(game.public.players[0].granted_actions.is_empty());

        // A different space does not trigger either effect.
        game.pending = None;
        let grain_before = game.public.players[0].supply.grain;
        dispatch_after_worker(&mut game, 0, Space::DayLaborer, 1);
        assert_eq!(game.public.players[0].supply.grain, grain_before);
        assert!(game.pending.is_none());
    }
}
