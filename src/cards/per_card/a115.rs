// A115 森林官 (Chief Forester) - per-card definition (Issue #3662).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Occupation, no cost, no prerequisite, 0 printed points (ledger row A115,
// data/bga-card-base-ledger.csv; ledger card_text:
// 「木材の累積スペースを使うたびに、その後に追加で、畑1つにだけ「種をまく」
// アクションを得る").
// data/bga-card-specs/A115.json (`review.status` `bga_checked`,
// `unresolved_fields` empty; basis: the Japanese printed card face recorded
// there on 2026-11-09, cross-checked against the English card list page)
// reads the printed effect as ONE mandatory `grant_action { sow, fields: 1 }`
// after each use of a wood accumulation space (Forest / Copse / Grove),
// `frequency: every_use`, `duration: permanent`.
//
// The grant is expressed with the existing reusable
// `CardEffect::AfterWorkerSpaceSowOneField` (wired in
// `src/card_events/worker.rs::handle_after_worker_space_sow_one_field`): after
// the owner's WorkerPlaced on one of `spaces`, the dispatcher offers every
// payable (field, crop) planting and pauses with `PendingKind::SowOneField`;
// with no candidate it resolves without pausing. No engine change is needed —
// no new CardEffect variant, event kind or save item.
//
// Reached through the build.rs per-card collector: `all_per_card_definitions()`
// appends every non-C per-card definition, so `verified_band_a_cards()` chains
// in A115 exactly once (the old `src/cards/band_a.rs` literal was removed by
// this migration, keeping a single definition site). Test contract:
// `data/bga-card-tests/A115.json` (`A115-normal` / `A115-not-triggered`).
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for A115 森林官 (Chief Forester).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A115".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpaceSowOneField {
            spaces: vec![Space::Forest, Space::Copse, Space::Grove],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Good, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "A115";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A115.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A115.json"
    ));

    fn config(players: usize, seed: u64, additional: bool) -> Config {
        Config {
            seed,
            additional_action_space_enabled: additional,
            players,
        }
    }

    /// A game whose active player owns A115 (teleported into exactly one zone:
    /// every hand and the undealt pile are cleared of it first), with 1 grain
    /// and one empty plowed field so the granted sow has a candidate.
    pub(crate) fn game_with_a115(cfg: Config) -> Game {
        let players = cfg.players;
        let mut game = Game::with_cards(cfg, card_set_for_game(players, true))
            .expect("valid card-enabled game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let owner = &mut game.public.players[seat];
        owner.played_cards.push(ID.to_string());
        owner.supply.grain = 1;
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game
    }

    /// Resolve the pending A115 sow on the empty field (option 0 = grain).
    fn resolve_a115_sow(game: &mut Game) {
        game.resolve_pending_and_resume(PendingResolution::SowOneField { option: 0 })
            .expect("the granted A115 sow must resolve");
    }

    #[test]
    fn a115_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(
            definition.cost,
            vec![] as Vec<(Good, u32)>,
            "the ledger cost is none"
        );
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerSpaceSowOneField {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
            }],
            "one mandatory one-field sow grant per wood accumulation space"
        );
        assert!(
            !definition
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
            "A115 prints no prerequisites"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A115 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "森林官");
        assert_eq!(spec["identity"]["name_en"], "Chief Forester");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["optional"], serde_json::json!(false));
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["snapshot"], "after_event");
        assert_eq!(effect["decision_owner"].as_str(), Some("none"),);
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["forest", "copse", "grove"])
        );
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "grant_action");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["action"], "sow");
        assert_eq!(step["params"]["fields"], 1);

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("A115 contract JSON");
        let cases = contract["cases"].as_array().expect("contract cases");
        let case_ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["A115-normal", "A115-not-triggered"]);
        assert_eq!(cases[0]["setup"]["grain"], 1);
        assert_eq!(cases[0]["action"]["use_space"], "forest");
        assert_eq!(cases[0]["expected"]["sow_granted"], serde_json::json!(true));
        assert_eq!(cases[0]["expected"]["fields_allowed"], serde_json::json!(1));
        assert_eq!(cases[1]["action"]["use_space"], "fishing");
        assert_eq!(
            cases[1]["expected"]["sow_granted"],
            serde_json::json!(false)
        );
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn a115_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("A115 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "A115 is dealt at {players} players"
            );
        }
    }

    /// Contract `A115-normal`: the owner's Forest use pauses on the granted
    /// sow; resolving it plants exactly one field with grain and pays the
    /// crop.
    #[test]
    fn a115_normal_forest_grants_the_sow() {
        let mut game = game_with_a115(config(2, 0xA115, false));
        let seat = game.public.active_player;
        let grain_before = game.public.players[seat].supply.grain;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("using Forest must be legal");
        let Transition::Paused(_) = tr else {
            panic!("A115 must pause on its granted sow after a wood accumulation space use");
        };
        assert!(
            matches!(
                game.pending().expect("a decision must be pending").kind,
                PendingKind::SowOneField { .. }
            ),
            "the pending decision is the granted one-field sow"
        );

        resolve_a115_sow(&mut game);

        let p = &game.public.players[seat];
        assert_eq!(
            p.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            },
            "the granted sow plants the empty field with grain (yield 3)"
        );
        assert_eq!(p.supply.grain, grain_before - 1, "the crop is paid");
        assert!(!game.has_pending(), "the decision is consumed");
    }

    /// The 2-player additional Copse (1 wood) fires the sow too: the second
    /// space in the printed set covers Copse (seed proven by the A108 Copse
    /// precedent).
    #[test]
    fn a115_copse_grants_the_sow() {
        let mut game = game_with_a115(config(2, 0xA108, true));
        let seat = game.public.active_player;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Copse,
                detail: Detail::None,
            })
            .expect("using Copse must be legal");
        assert!(
            matches!(tr, Transition::Paused(_)),
            "Copse must grant the sow"
        );

        resolve_a115_sow(&mut game);
        assert_eq!(
            game.public.players[seat].farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            },
            "the granted sow plants the field"
        );
        assert!(!game.has_pending());
    }

    /// Contract `A115-not-triggered`: Fishing is not a wood accumulation
    /// space, so the action completes without a pause and nothing is sown.
    #[test]
    fn a115_not_triggered_on_fishing() {
        let mut game = game_with_a115(config(2, 0xA115, false));
        let seat = game.public.active_player;
        let grain_before = game.public.players[seat].supply.grain;

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("using Fishing must be legal");
        assert_eq!(
            tr,
            Transition::Completed,
            "A115 must not pause on a non-wood space"
        );
        assert_eq!(
            game.public.players[seat].supply.grain, grain_before,
            "spec A115-not-triggered: no crop is paid"
        );
        assert!(!game.has_pending());
    }
}
