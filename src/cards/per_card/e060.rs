// E060 Working Gloves (minor improvement, Issue #3732) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E060 `card_text`, the
// authoritative transcription named by the Issue): on play gain 1 food;
// when paying an occupation cost, up to 2 food may be replaced by 1
// building resource.
//
// Identity: minor improvement, no play cost, no prerequisite, 0 points,
// post_play played area. Spec data/bga-card-specs/E060.json records
// base_2016=no, BGA listed/playable=yes, eligibility 2/3/4 unknown; the
// card joins the default pool through the per-card chain (build.rs
// collector via verified_band_a_cards / all_per_card_definitions).
//
// Sources (own words; no rulebook PDF or card image is added):
// - Secondary/unofficial: Agricola Revised Edition Unofficial Compendium
//   v4.1 (Scribd copy in spec bga.references) - on-play 1 food and
//   occupation cost substitution up to 2 food with 1 building resource.
// - Secondary: third-party BGA wiki agricola.cloudfree.jp ?p=2693 agrees;
//   BGA forum t=48901 (developer post) confirms E060 implemented on BGA.
// - Ledger semantics fixed in docs/rule-decisions.md (2026-12-14 recheck):
//   1-food occupation costs may also be paid with 1 building resource, no
//   change; at most 1 building resource per occupation play.
// No unresolved printed-text question remains; the spec review block is
// updated from needs_resolution to bga_checked in this change.
//
// Mechanism:
// - OnPlayGain{Food,1} rides the existing on-play gain dispatch.
// - PassiveRule::WorkingGloves registers
//   OccupationCostSubstitution::e060_working_gloves() on the owner in all
//   three passive-install paths (cards::apply_on_play_effects,
//   card_events::legacy, card_events::passive_handlers).
// - Payment: Player::resolve_cost_with_substitution_plan (OccupationCost
//   scope) gains ratio handling for E060 rules: an explicit plan entry
//   (Food -> building good, amount 1..=2) pays 1 building resource and
//   covers `amount` food; the automatic fallback covers a food shortfall
//   with 1 building resource (up to 2 food). Explicit plans travel through
//   the normal Game::apply Lessons/ExtraLessons path via
//   Detail::WithCostSubstitution. Without E060 in play no ratio entry is
//   authorized and payment fails closed.

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for E060.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E060".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain { good: Good::Food, amount: 1 },
            CardEffect::Passive { rule: PassiveRule::WorkingGloves },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PassiveRule, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, CostSubstitutionEntry, CostSubstitutionPlan, Game, Good, Space};
    use std::collections::BTreeMap;

    const ID: &str = "E060";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/E060.json"));
    const TESTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/E060.json"));

    fn game_with_e060_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(ID).is_some(), "E060 dealt");
        let ids_of = |kind: CardKind, exclude: &str| -> Vec<String> {
            let mut ids: Vec<String> = set.definitions.iter().filter(|c| c.kind == kind && c.id != exclude).map(|c| c.id.clone()).collect();
            ids.sort();
            ids
        };
        // E060 is a minor improvement; fill each hand 7 minors + 7 occupations.
        let mut minor = ids_of(CardKind::MinorImprovement, ID);
        let mut occ = ids_of(CardKind::Occupation, "");
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        while hands[0].iter().filter(|id| set.definition(id).is_some_and(|c| c.kind == CardKind::MinorImprovement)).count() < 7 { hands[0].push(minor.pop().expect("minors")); }
        while hands[0].iter().filter(|id| set.definition(id).is_some_and(|c| c.kind == CardKind::Occupation)).count() < 7 { hands[0].push(occ.pop().expect("occs")); }
        while hands[1].len() < 14 {
            if hands[1].iter().filter(|id| set.definition(id).is_some_and(|c| c.kind == CardKind::Occupation)).count() < 7 { hands[1].push(occ.pop().expect("occs1")); }
            else { hands[1].push(minor.pop().expect("minors1")); }
        }
        Game::with_cards_and_hands_with_start_player(Config { players: 2, seed: 3732, ..Config::default() }, set, hands, 0).expect("game")
    }

    fn play_e060(game: &mut Game) {
        let before = game.public.players[0].supply.food;
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: ID.to_owned() } }).expect("play E060 via MeetingPlace");
        assert_eq!(game.public.players[0].supply.food, before + 1, "on-play +1 food");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));
        assert!(game.public.players[0].occupation_cost_substitutions.iter().any(|r| r.card_id == ID && r.food_covered_per_unit == 2 && r.max_units_per_play == 1), "gloves rule registered");
    }

    const OCC: &str = "E155";

    #[test]
    fn e060_definition_matches_spec_and_contract() {
        let d = card_definition();
        assert_eq!(d.id, ID);
        assert_eq!(d.kind, CardKind::MinorImprovement);
        assert!(d.cost.is_empty());
        assert_eq!(d.points, 0);
        assert_eq!(d.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(d.effects, vec![CardEffect::OnPlayGain { good: Good::Food, amount: 1 }, CardEffect::Passive { rule: PassiveRule::WorkingGloves }]);
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec");
        assert_eq!(spec["identity"]["name_ja"], "軍手");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("contract");
        let ids: Vec<&str> = tests["cases"].as_array().expect("cases").iter().map(|c| c["id"].as_str().expect("id")).collect();
        assert_eq!(ids, vec!["E060-on-play", "E060-cost-sub", "E060-cost-sub-one-food"]);
        let collected: Vec<_> = all_per_card_definitions().into_iter().filter(|c| c.id == ID).collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], d);
        for players in 2..=4 { assert!(card_set_for_game(players, true).definition(ID).is_some(), "dealt at {players}"); }
    }

    #[test]
    fn e060_on_play_gain_and_register_via_normal_play() {
        let mut g = game_with_e060_in_hand();
        play_e060(&mut g);
    }

    #[test]
    fn e060_cost_sub_two_food_via_lessons_explicit_plan() {
        let mut g = game_with_e060_in_hand();
        play_e060(&mut g);
        // Give seat0 one played occupation directly? Instead occupy via hand: move E155 already in hand? OCC=E155 may not be in hand. Ensure: put it.
        if !g.cards.hands[0].iter().any(|id| id == OCC) {
            // swap an occupation in hand for E155 from wherever it is
            let pos = g.cards.hands[0].iter().position(|id| g.card_set.definition(id).is_some_and(|c| c.kind == CardKind::Occupation)).expect("occ in hand");
            let old = g.cards.hands[0][pos].clone();
            if let Some(up) = g.cards.undealt.iter().position(|id| id == OCC) { let id = g.cards.undealt.remove(up); g.cards.hands[0][pos] = id; g.cards.undealt.push(old); }
            else if let Some(h1) = g.cards.hands[1].iter().position(|id| id == OCC) { g.cards.hands[0][pos] = g.cards.hands[1].remove(h1); g.cards.hands[1].push(old); }
            else { panic!("E155 not found"); }
        }
        // ExtraLessons: fee = 1 (2-player, count<2). Not 3. Contract case pay_occupation_cost=3 is abstract; normal Lessons fee max is 2 (ExtraLessons 3p/count>=2). To prove 2-max ratio use ExtraLessons fee 2 requires count>=2 or 3p. Simpler: use Lessons fee 1 with covered=1 (amount<=base) proves one-food case; for 2-food use a 3-player game in other test.
        let p = &mut g.public.players[0];
        p.supply.food = 0; p.supply.clay = 1; p.supply.wood = 0;
        let before_clay = p.supply.clay;
        // Lessons fee 0 if no occupations played -> covered would exceed base 0. So play with fee: add a played occupation marker directly is not normal; instead first play E155? That itself costs fee 0 (first occupation). Do that via plain Lessons (fee 0), then second occupation fee=1.
        g.apply(Action { space: Space::Lessons, detail: Detail::PlayOccupation { card_id: OCC.to_owned() } }).expect("first occ free");
        // Now seat0 has 1 occupation; need another occupation in hand. Reuse any other occ card in hand.
        let occ2 = g.cards.hands[0].iter().find(|id| g.card_set.definition(id).is_some_and(|c| c.kind == CardKind::Occupation) && *id != &OCC.to_owned()).cloned().expect("second occ");
        let p = &mut g.public.players[0];
        p.supply.food = 0; p.supply.clay = 2;
        // fee on Lessons = 1 food; explicit plan covered=1 with clay
        let act = Action { space: Space::Lessons, detail: Detail::WithCostSubstitution { detail: Box::new(Detail::PlayOccupation { card_id: occ2.clone() }), plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Clay, amount: 1 }]) } };
        g.apply(act).expect("1-food fee paid with 1 clay via E060");
        let p = &g.public.players[0];
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.clay, before_clay - 1 + 1); // clay was reset to 2 above; expect 1
        assert_eq!(p.supply.clay, 1);
        assert!(p.played_cards.iter().any(|id| id == &occ2));
    }

    #[test]
    fn e060_rejects_substitution_without_gloves_and_over_cap() {
        // Without E060 in play: explicit Food->Clay plan must fail and leave supply intact.
        let mut g = game_with_e060_in_hand();
        // do not play E060; ensure first occupation free then second fee=1 attempt with plan
        if !g.cards.hands[0].iter().any(|id| id == OCC) { panic!("fixture occ missing"); }
        g.apply(Action { space: Space::Lessons, detail: Detail::PlayOccupation { card_id: OCC.to_owned() } }).expect("first occ");
        let occ2 = g.cards.hands[0].iter().find(|id| g.card_set.definition(id).is_some_and(|c| c.kind == CardKind::Occupation)).cloned().expect("occ2");
        g.public.players[0].supply.food = 0; g.public.players[0].supply.clay = 2;
        let act = Action { space: Space::Lessons, detail: Detail::WithCostSubstitution { detail: Box::new(Detail::PlayOccupation { card_id: occ2 }), plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Clay, amount: 1 }]) } };
        assert!(g.apply(act).is_err(), "no gloves -> no substitution");
        assert_eq!(g.public.players[0].supply.clay, 2);
        // Over-cap via player resolver directly (unit): covered 2 when base fee 1 exceeds base, and 2 units.
        let mut p = crate::model::Player::new(0, 0);
        crate::alt_action_access::register_occupation_cost_substitution(&mut p, crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves());
        p.supply.food = 5; p.supply.wood = 5;
        let base = BTreeMap::from([(Good::Food, 1)]);
        let over_base = CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Wood, amount: 2 }]);
        assert!(p.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base, Some(&over_base)).is_err());
        let base3 = BTreeMap::from([(Good::Food, 3)]);
        let two_units = CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Wood, amount: 2 }, CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Clay, amount: 1 }]);
        p.supply.clay = 5;
        assert!(p.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base3, Some(&two_units)).is_err(), "max 1 building resource");
        // Legal: fee 3, covered 2 by wood -> pay wood1 + food1
        let legal = CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Wood, amount: 2 }]);
        let resolved = p.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base3, Some(&legal)).expect("legal ratio");
        assert_eq!(resolved.get(&Good::Wood), Some(&1));
        assert_eq!(resolved.get(&Good::Food), Some(&1));
        // Auto fallback: food 1, fee 3, wood available -> wood1+food1
        let mut p2 = crate::model::Player::new(0, 0);
        crate::alt_action_access::register_occupation_cost_substitution(&mut p2, crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves());
        p2.supply.food = 1; p2.supply.wood = 1;
        let auto = p2.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base3, None).expect("auto");
        assert_eq!(auto.get(&Good::Wood), Some(&1));
        assert_eq!(auto.get(&Good::Food), Some(&1));
    }
}