// C060 Small Potter窯 (Small Potter's Oven) - per-card definition (Issue #3512).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv row C060 `card_text`, paraphrased
// here): when played, immediately gain 5 food. Each time you take the
// "Bake Bread" action, before it you may build the Clay Oven or Stone Oven
// major improvement. Cost (ledger / spec play.cost_expr): 2 clay plus
// returning a Clay Oven or Stone Oven. Printed points: 5. Kind:
// minor_improvement. Eligible at 2, 3 and 4 players.
//
// Implemented with existing vocabulary only (no new `CardEffect` variants,
// no engine changes):
// - Cost: `cost = [(Clay, 2)]` (the resource part). The return half has no
//   `CardDefinition::cost` / `PlayCostAtom` representation, exactly as in
//   D059/A060/D060, so ownership is modelled as a play prerequisite
//   `CardEffect::Prerequisite { HasImprovementAnyOf[ClayOven, StoneOven] }`.
//   Neither the boardless validator nor the dispatcher removes the returned
//   oven yet (V08 `return_improvement` execution is still open), so the card
//   underpays by that returned improvement until V08 lands; this is recorded
//   in the spec's `review.unresolved_fields` and the card keeps
//   `review.status: needs_resolution`.
// - On play: `CardEffect::OnPlayGain { good: Food, amount: 5 }`, which the
//   live play dispatcher resolves immediately (contract C060-normal).
// - Points: 5, played_area destination.
//
// Deliberately NOT claimed here (each stays in the spec's
// `review.unresolved_fields`, so the card keeps `needs_resolution`; the
// ledger's `implementation_status: in_progress` is machine-synced to this
// partial per-card implementation, whose open parts stay recorded in the
// spec):
// - Executing the return itself (V08): the prerequisite only requires
//   owning a Clay Oven or Stone Oven; no engine path removes it and
//   returns it to the major-improvement supply board yet. A060/D059/D060
//   are held open the same way.
// - The before-bake-bread build (effects.1 in the spec): there is no
//   existing `CardEffect` variant that, at the `BeforeBakeBread` site,
//   optionally builds a major improvement from the supply board paying its
//   normal cost. The only build-a-major variant is
//   `OnPlayBuildMajorImprovement` (fixed cost, CardPlayed site), and the
//   before-bake hooks are single good->good exchanges, so faking the build
//   with either would silently change timing/cost. No before-bake effect is
//   defined until a before-bake build-improvement vocabulary lands. The
//   edge cases in the spec (starting a Bake Bread action with no baking
//   improvement at all, and whether the built oven's own immediate Bake
//   Bread action fires / re-triggers this card) stay open with it.
// - The 'oven' card tag (counts as an oven, is not an upgrade, cannot
//   bake): no vocabulary field encodes card-type tags yet.
//
// Sources (details in data/bga-card-specs/C060.json `bga.references` and
// docs/rule-decisions.md 2026-12-14 Lane-C Batch C4-1): official Lookout
// 2016 Revised Edition Appendix PDF p.2 (official; Clay/Stone Oven costs
// and immediate Bake Bread on build), Agricola RE Unofficial Compendium
// v4.1 note for C060 (unofficial) and the BGA wiki card page
// https://agricola.cloudfree.jp/?p=3029 (unofficial, checked 2026-12-14).
//
// Spec: data/bga-card-specs/C060.json. Test contract:
// data/bga-card-tests/C060.json (C060-normal implemented; C060-build /
// C060-declined / C060-timing-pending stay blocked on the before-bake
// build vocabulary and are pinned as unresolved in the tests below).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, Good, PostPlayDestination};
use crate::model::Improvement;

/// Returns the CardDefinition for C060 (Small Potter's Oven).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C060".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 5,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![Improvement::ClayOven, Improvement::StoneOven],
                },
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 5,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_c_cards, CardEffect, CardKind, CardRequirement, CardSet, Good,
        PostPlayDestination,
    };
    use crate::model::{Config, Game, Improvement, Player};

    const CARD: &str = "C060";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C060.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C060.json"
    ));

    fn player_with(clay: u32, improvements: &[Improvement]) -> Player {
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Clay, clay);
        player.improvements = improvements.to_vec();
        player
    }

    #[test]
    fn c060_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 2)], "resource half of the printed cost");
        assert_eq!(definition.points, 5, "printed points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2);
        assert_eq!(
            definition.effects[0],
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![Improvement::ClayOven, Improvement::StoneOven],
                },
            }
        );
        assert_eq!(
            definition.effects[1],
            CardEffect::OnPlayGain { good: Good::Food, amount: 5 }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C060 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["printed_points"], 5);
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "clay", "amount": 2 }])
        );
        assert_eq!(spec["play"]["prerequisites"][0]["predicate"], "has_improvement");
        assert_eq!(
            spec["play"]["prerequisites"][0]["params"]["kind"],
            serde_json::json!(["clay_oven", "stone_oven"])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2);
        assert_eq!(effects[0]["trigger"], "on_play");
        assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(effects[0]["steps"][0]["params"]["good"], "food");
        assert_eq!(effects[0]["steps"][0]["params"]["amount"], 5);
        assert_eq!(effects[1]["trigger"], "before_bake_bread");
        assert_eq!(effects[1]["optional"], true);
        assert_eq!(effects[1]["steps"][0]["params"]["kind"], "build_improvement");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("C060 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec!["C060-normal", "C060-build", "C060-declined", "C060-timing-pending"]
        );
    }

    #[test]
    fn c060_is_collected_exactly_once_into_every_player_pool() {
        assert_eq!(
            all_per_card_definitions().iter().filter(|c| c.id == CARD).count(),
            1,
            "C060 is defined exactly once"
        );
        assert_eq!(
            verified_band_c_cards().iter().filter(|c| c.id == CARD).count(),
            1,
            "C060 joins the band-C pool exactly once"
        );
        assert!(default_registry().get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("C060 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 2)]);
            assert_eq!(card.points, 5);
            assert_eq!(card.effects.len(), 2, "{players}p projection keeps both effects");
        }
    }

    #[test]
    fn c060_play_gated_by_clay_and_oven_ownership() {
        let set = CardSet { definitions: vec![card_definition()] };
        let def = card_definition();
        assert!(can_play(&set, &def, &player_with(2, &[Improvement::ClayOven]), 1, 0));
        assert!(can_play(&set, &def, &player_with(5, &[Improvement::StoneOven]), 1, 0));
        assert!(!can_play(&set, &def, &player_with(1, &[Improvement::ClayOven]), 1, 0), "needs 2 clay");
        assert!(!can_play(&set, &def, &player_with(2, &[]), 1, 0), "needs a returned oven");
        assert!(!can_play(&set, &def, &player_with(2, &[Improvement::Fireplace2]), 1, 0), "a fireplace is not an oven");
    }

    /// Contract C060-normal: playing pays 2 clay and immediately gains 5 food.
    /// The returned oven stays with the owner until the V08 return execution
    /// lands (recorded as unresolved below), so only the clay/food deltas of
    /// the contract are asserted here.
    #[test]
    fn c060_normal_play_pays_clay_and_gains_five_food() {
        let set = CardSet { definitions: vec![card_definition()] };
        let mut player = player_with(2, &[Improvement::ClayOven]);
        let mut hand = vec![CARD.to_owned()];
        crate::cards::play(&set, &mut hand, &mut player, CARD, CardKind::MinorImprovement, 1, 0)
            .expect("C060 playable with 2 clay and a Clay Oven");
        assert!(hand.is_empty());
        assert_eq!(player.supply.get(Good::Clay), 0, "2 clay paid");
        assert_eq!(player.supply.get(Good::Food), 5, "immediate 5 food");
        assert_eq!(player.card_points, 5, "printed points recorded");
        assert!(player.played_cards.iter().any(|id| id == CARD));
    }

    /// The same on-play gain resolves through a live 2-player game when the
    /// card is played from hand (scenario-level check of C060-normal).
    #[test]
    fn c060_normal_play_in_a_live_game_gains_five_food() {
        let mut set = crate::cards::verified_basic_card_set(2).expect("2p base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config { players: 2, seed: 60, additional_action_space_enabled: false },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.cards.hands[0].push(CARD.to_owned());
        let player = &mut game.public.players[0];
        player.supply.set(Good::Clay, 2);
        player.supply.set(Good::Food, 0);
        player.improvements.push(Improvement::StoneOven);
        game.public.improvement_market.retain(|i| *i != Improvement::StoneOven);
        game.apply(crate::engine::Action { space: crate::model::Space::MeetingPlace, detail: crate::engine::Detail::PlayMinor { card_id: CARD.to_owned() } })
            .expect("playing C060 in a live game");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(player.supply.get(Good::Food), 5);
        assert!(player.played_cards.iter().any(|id| id == CARD));
        game.validate().expect("valid state after playing C060");
    }

    /// Contracts C060-build / C060-declined / C060-timing-pending and the
    /// V08 return execution stay blocked: no existing variant builds a major
    /// improvement at the BeforeBakeBread site, and no engine path returns
    /// the oven. Nothing is faked with the on-play build or a single-unit
    /// before-bake exchange; the spec keeps them as unresolved_fields.
    #[test]
    fn c060_before_bake_build_and_oven_return_stay_recorded_as_unresolved() {
        for effect in &card_definition().effects {
            assert!(
                !matches!(effect, CardEffect::OnPlayBuildMajorImprovement { .. }),
                "the fixed-cost on-play build must not stand in for the before-bake build"
            );
        }
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C060 spec JSON");
        assert_eq!(spec["review"]["status"], "needs_resolution");
        let unresolved: Vec<&str> = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields")
            .iter()
            .map(|item| item.as_str().expect("unresolved field text"))
            .collect();
        assert_eq!(unresolved.len(), 3);
        let mentions = |needle: &str| unresolved.iter().any(|text| text.contains(needle));
        assert!(mentions("return_improvement"), "the oven return stays open");
        assert!(mentions("before_bake_bread"), "the before-bake build stays open");
        assert!(mentions("oven"), "the oven card tag stays open");
        assert_eq!(spec["review"]["implementation_status"], "in_progress");
    }
}
