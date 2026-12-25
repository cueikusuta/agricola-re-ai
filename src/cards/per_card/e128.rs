// E128 馬具屋 (Saddler) - per-card definition (Issue #3359).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text):
//   「大きい進歩を建設するたびに、食料1を支払うことで畑1を耕せる。」
// Each time you build a major improvement, you may pay 1 food to plow 1 field.
//
// Cost: none, 0 printed points.
// Post-play destination: played_area.
// Spec: data/bga-card-specs/E128.json.
// Test cases: E128-normal, E128-minor-no-trigger, E128-no-food, E128-declined.

use crate::cards::{CardDefinition, CardEffect, CardKind, PlowFieldTrigger, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E128 馬具屋 (Saddler).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E128".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlowField {
            trigger: PlowFieldTrigger::AfterMajorImprovement,
            amount: 1,
            optional: true,
            once_per_game: false,
            cost: Some((Good::Food, 1)),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::dispatch_after_clay_construction_with_accumulations;
    use crate::cards::{
        CardEffect, CardKind, CardSet, CardState, PlowFieldTrigger, PostPlayDestination,
    };
    use crate::model::{Config, Game, Good, Improvement, Player, Tile};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution};

    use super::card_definition;

    const ID: &str = "E128";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E128.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E128.json"
    ));

    fn e128_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn owner_with_food(food: u32) -> Player {
        let mut p = Player::new(0, food);
        p.played_cards.push(ID.to_owned());
        p
    }

    /// Runs the production clay-construction dispatch for the E128 owner
    /// (the same routing the real improvement purchase takes) and returns
    /// the post-dispatch owner plus the pending decision, if one opened.
    fn e128_dispatch(
        owner: &Player,
        improvement: Option<Improvement>,
    ) -> (Player, Option<PendingDecision>) {
        let mut players = vec![owner.clone()];
        let previous = players[0].clone();
        let mut cards = CardState::default();
        let mut market: Vec<Improvement> = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let mut accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>> =
            BTreeMap::new();
        let mut budget = 64u32;
        let mut uses: BTreeMap<String, u32> = BTreeMap::new();
        let mut uses_game: BTreeMap<String, u32> = BTreeMap::new();
        let limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        dispatch_after_clay_construction_with_accumulations(
            &e128_set(),
            0,
            &previous,
            improvement,
            &mut cards,
            &mut players,
            &mut accumulations,
            &mut market,
            &mut well,
            1,
            &used,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
        )
        .expect("clay-construction dispatch");
        (players.remove(0), pending)
    }

    /// Resolves `decision` on a fresh two-player game whose player 0 owns the
    /// card, with the state hash stamped so the typed resolution accepts it.
    fn resolve_on_game(
        owner: Player,
        mut decision: PendingDecision,
        resolution: PendingResolution,
    ) -> Player {
        let mut game = Game::new(Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        });
        game.public.players[0] = owner;
        decision.state_hash_before = game.state_hash();
        game.pending = Some(decision);
        game.resolve_pending(resolution)
            .expect("the typed resolution applies");
        game.public.players.remove(0)
    }

    fn field_count(player: &Player) -> usize {
        player
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
            .count()
    }

    /// The printed definition, the committed spec JSON and the committed
    /// test contract must agree (the contract's four E128 cases).
    #[test]
    fn e128_definition_matches_spec() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E128 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "E128-normal");
        assert_eq!(contract["cases"][1]["id"], "E128-minor-no-trigger");
        assert_eq!(contract["cases"][2]["id"], "E128-no-food");
        assert_eq!(contract["cases"][3]["id"], "E128-declined");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E128 spec JSON");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_improvement");
        assert_eq!(
            effect["conditions"][0]["params"]["kind"],
            serde_json::json!("major")
        );
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["steps"][1]["operation"], "plow_field");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");

        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterMajorImprovement,
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 1)),
            }]
        );
    }

    /// `E128-normal`: building a major improvement opens exactly one
    /// optional pay-1-food plow-one-field offer; accepting it plows the
    /// field and charges the food.
    #[test]
    fn e128_normal_opens_optional_plow_pending_on_major_build() {
        let (owner, pending) = e128_dispatch(&owner_with_food(2), Some(Improvement::Fireplace2));
        let decision = pending.expect("E128 offers the plow after a major build");
        assert_eq!(field_count(&owner), 0);
        match &decision.kind {
            PendingKind::PlowFields {
                source_card,
                amount,
                cost,
                once_per_game,
                valid_sites,
                ..
            } => {
                assert_eq!(source_card, ID);
                assert_eq!(*amount, 1);
                assert_eq!(*cost, Some((Good::Food, 1)));
                assert!(!once_per_game);
                assert!(!valid_sites.is_empty());
            }
            other => panic!("expected PlowFields pending, got {other:?}"),
        }

        let owner = resolve_on_game(
            owner,
            decision,
            PendingResolution::PlowFields {
                site_indices: vec![0],
            },
        );
        assert_eq!(field_count(&owner), 1, "one field plowed");
        assert_eq!(owner.supply.food, 1, "1 food paid for the plow");
    }

    /// `E128-minor-no-trigger`: the clay-construction scan without a bought
    /// improvement (minor improvements ride a different window) never
    /// offers the plow.
    #[test]
    fn e128_minor_improvement_play_does_not_trigger() {
        let (owner, pending) = e128_dispatch(&owner_with_food(2), None);
        assert!(pending.is_none(), "no major build means no offer");
        assert_eq!(field_count(&owner), 0);
        assert_eq!(owner.supply.food, 2);
    }

    /// `E128-no-food`: without the 1 food to pay, the offer fails closed —
    /// no pending decision is opened at all.
    #[test]
    fn e128_no_food_does_not_open_pending() {
        let (owner, pending) = e128_dispatch(&owner_with_food(0), Some(Improvement::Fireplace2));
        assert!(pending.is_none(), "cannot plow without 1 food to pay");
        assert_eq!(field_count(&owner), 0);
    }

    /// `E128-declined`: declining the offer (empty site choice) changes
    /// nothing — no field and no food paid.
    #[test]
    fn e128_declined_changes_nothing() {
        let (owner, pending) = e128_dispatch(&owner_with_food(2), Some(Improvement::Fireplace2));
        let decision = pending.expect("E128 offers the plow after a major build");
        let owner = resolve_on_game(
            owner,
            decision,
            PendingResolution::PlowFields {
                site_indices: vec![],
            },
        );
        assert_eq!(field_count(&owner), 0, "declining plows nothing");
        assert_eq!(owner.supply.food, 2, "declining pays nothing");
    }
}
