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


    // Reset the work-phase occupancy so seat 0 can act again on a fresh
    // Lessons space (fixture only: undo the round's used-space bookkeeping,
    // workers_placed, and turn advancement). The card zones, played cards,
    // and supplies are untouched, so the next `Game::apply` still travels
    // the ordinary Lessons path.
    fn reset_turn_for_lessons(game: &mut Game) {
        game.public.active_player = 0;
        game.public.used.clear();
        game.public.used_by_player.iter_mut().for_each(|s| s.clear());
        game.public.space_occupants.clear();
        game.public.space_occupant_owner.clear();
        game.public.space_occupancy_ledger = crate::worker_placement_ops::SpaceOccupancyLedger::new();
        game.public.workers_placed.iter_mut().for_each(|w| *w = 0);
        game.public.players.iter_mut().for_each(|p| p.work_phase_used_spaces.clear());
    }

    // Find a hand occupation that the ordinary Lessons path will actually
    // accept (no unmet prerequisite, no choice-only on-play, executable
    // plow/sow). Probing `Game::apply` on a clone keeps the judgement in
    // lock-step with normal play: the first card that plays cleanly wins.
    fn playable_occupation(game: &Game, occupied_count: u32, exclude: Option<&str>) -> String {
        let hand: Vec<String> = game.cards.hands[0].clone();
        for id in &hand {
            if exclude == Some(id.as_str()) {
                continue;
            }
            let Some(def) = game.card_set.definition(id) else {
                continue;
            };
            if def.kind != CardKind::Occupation {
                continue;
            }
            let mut probe = game.clone();
            reset_turn_for_lessons(&mut probe);
            probe.public.players[0].supply.food = 10;
            let fee = if occupied_count > 0 { 1 } else { 0 };
            let act = Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation { card_id: id.clone() },
            };
            if fee == 0 {
                if probe.apply(act).is_ok() {
                    return id.clone();
                }
            } else {
                let act = Action {
                    space: Space::Lessons,
                    detail: Detail::WithCostSubstitution {
                        detail: Box::new(Detail::PlayOccupation { card_id: id.clone() }),
                        plan: CostSubstitutionPlan::default(),
                    },
                };
                if probe.apply(act).is_ok() {
                    return id.clone();
                }
            }
        }
        panic!("no playable occupation in hand fixture")
    }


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
        reset_turn_for_lessons(&mut g);
        // First occupation: Lessons fee 0 (no occupation played yet). The
        // fixture card is chosen dynamically as one the ordinary Lessons
        // path accepts (no unmet prerequisite / choice-only on-play).
        let occ1 = playable_occupation(&g, 0, None);
        g.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: occ1.clone() },
        })
        .expect("first occ free");
        reset_turn_for_lessons(&mut g);
        // Second occupation: Lessons fee 1 food (one occupation played).
        // With E060 in play an explicit Food->Clay plan of amount 1 pays
        // the fee with 1 clay instead of food (contract E060-cost-sub-one-food:
        // 1 building resource covers a 1-food cost, no change).
        let occ2 = playable_occupation(&g, 1, Some(&occ1));
        g.public.players[0].supply.food = 0;
        g.public.players[0].supply.clay = 2;
        let act = Action {
            space: Space::Lessons,
            detail: Detail::WithCostSubstitution {
                detail: Box::new(Detail::PlayOccupation { card_id: occ2.clone() }),
                plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                    material_from: Good::Food,
                    material_to: Good::Clay,
                    amount: 1,
                }]),
            },
        };
        g.apply(act).expect("1-food fee paid with 1 clay via E060");
        let p = &g.public.players[0];
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.clay, 1);
        assert!(p.played_cards.iter().any(|id| id == &occ2));
    }

    #[test]
    fn e060_rejects_substitution_without_gloves_and_over_cap() {
        // Without E060 in play: explicit Food->Clay plan must fail and leave supply intact.
        let mut g = game_with_e060_in_hand();
        // Do not play E060. Play a first occupation (fee 0) through the
        // ordinary Lessons path, then a second one would cost 1 food.
        let occ1 = playable_occupation(&g, 0, None);
        g.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: occ1.clone() },
        })
        .expect("first occ");
        reset_turn_for_lessons(&mut g);
        let occ2 = playable_occupation(&g, 1, Some(&occ1));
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

    #[test]
    fn e060_gloves_only_player_enumerates_ratio_plans() {
        // Review fix (PR#3777): a gloves-only owner has no 1:1 pairs, so
        // enumerate_cost_substitution_plans must still append ratio plans
        // even though the 1:1 DFS is skipped.
        let mut p = crate::model::Player::new(0, 0);
        crate::alt_action_access::register_occupation_cost_substitution(&mut p, crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves());
        // Keep 1 food on hand so covered=1 plans (1 remaining food paid in
        // food) resolve as well as covered=2 plans.
        p.supply.food = 1; p.supply.clay = 1; p.supply.wood = 1;
        let base = BTreeMap::from([(Good::Food, 2)]);
        let plans = p.enumerate_cost_substitution_plans(crate::model::CostSubstitutionScope::OccupationCost, &base);
        let has_ratio = |to: Good, amount: u32| {
            plans.iter().any(|plan| plan.substitutions.iter().any(|e| e.material_from == Good::Food && e.material_to == to && e.amount == amount))
        };
        assert!(has_ratio(Good::Clay, 2), "covered=2 clay ratio plan enumerated");
        assert!(has_ratio(Good::Wood, 2), "covered=2 wood ratio plan enumerated");
        assert!(has_ratio(Good::Clay, 1), "covered=1 clay ratio plan enumerated");
        // Every enumerated plan must resolve.
        for plan in &plans {
            assert!(p.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base, Some(plan)).is_ok(), "enumerated plan resolves");
        }
    }

    #[test]
    fn e060_gloves_do_not_reinterpret_one_to_one_plan() {
        // Secondary review fix: with E060 plus a 1:1 Food->Wood rule (A028
        // Forest School), a Food->Wood amount 3 plan stays 1:1 (3 wood),
        // it is not rejected as an over-ratio amount or paid as 1 wood.
        let mut p = crate::model::Player::new(0, 0);
        crate::alt_action_access::register_occupation_cost_substitution(&mut p, crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves());
        p.cost_substitutions.push(crate::model::CostSubstitutionRule {
            scope: crate::model::CostSubstitutionScope::OccupationCost,
            material_from: Good::Food,
            material_to: Good::Wood,
            max_per_action: None,
        });
        p.supply.food = 1; p.supply.wood = 5; p.supply.clay = 2;
        let base3 = BTreeMap::from([(Good::Food, 3)]);
        let one_to_one = CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Wood, amount: 3 }]);
        let resolved = p.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base3, Some(&one_to_one)).expect("1:1 amount-3 plan stays valid with gloves");
        assert_eq!(resolved.get(&Good::Wood), Some(&3));
        assert_eq!(resolved.get(&Good::Food), None);
        // A pure ratio plan for a good without a 1:1 rule (Clay) still uses
        // the ratio meaning alongside the 1:1 rule for Wood.
        let ratio = CostSubstitutionPlan::new(vec![CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Clay, amount: 2 }]);
        let resolved = p.resolve_cost_with_substitution_plan(crate::model::CostSubstitutionScope::OccupationCost, &base3, Some(&ratio)).expect("ratio plan for clay still valid");
        assert_eq!(resolved.get(&Good::Clay), Some(&1));
        assert_eq!(resolved.get(&Good::Food), Some(&1));
    }
    #[test]
    fn e060_and_forest_school_pay_distinct_parts_of_real_extra_lessons_fee() {
        use crate::model::CostSubstitutionScope;
        let mut set = card_set_for_game(3, true);
        let named = ["A028", "E060", "A104"];
        set.definitions.sort_by_key(|card| !named.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 3];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 3, seed: 3732, additional_action_space_enabled: false },
            set, hands, 0,
        ).unwrap();
        for (space, detail) in [
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::MeetingPlace, Detail::PlayMinor { card_id: "A028".into() }),
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::MeetingPlace, Detail::PlayMinor { card_id: "E060".into() }),
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.active_player, 0);
        let before = game.public.players[0].supply.clone();
        assert!(before.wood >= 1 && before.clay >= 1);
        let plan = CostSubstitutionPlan::new(vec![
            CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Wood, amount: 1 },
            CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Clay, amount: 1 },
        ]);
        let quote = BTreeMap::from([(Good::Food, 2)]);
        let player = &game.public.players[0];
        assert!(player.enumerate_cost_substitution_plans(CostSubstitutionScope::OccupationCost, &quote).contains(&plan)
            || player.enumerate_cost_substitution_plans(CostSubstitutionScope::OccupationCost, &quote)
                .iter().any(|offered| offered.substitutions.len() == 2 && plan.substitutions.iter().all(|entry| offered.substitutions.contains(entry))));
        assert_eq!(player.resolve_cost_with_substitution_plan(CostSubstitutionScope::OccupationCost, &quote, Some(&plan)).unwrap(),
            BTreeMap::from([(Good::Wood, 1), (Good::Clay, 1)]));
        let illegal = CostSubstitutionPlan::new(vec![
            CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Clay, amount: 1 },
            CostSubstitutionEntry { material_from: Good::Food, material_to: Good::Reed, amount: 1 },
        ]);
        assert!(player.resolve_cost_with_substitution_plan(CostSubstitutionScope::OccupationCost, &quote, Some(&illegal)).unwrap_err().contains("one resource"));
        game.apply(Action {
            space: Space::ExtraLessons,
            detail: Detail::WithCostSubstitution {
                detail: Box::new(Detail::PlayOccupation { card_id: "A104".into() }),
                plan,
            },
        }).unwrap();
        let after = &game.public.players[0].supply;
        assert_eq!((after.wood, after.clay, after.food), (before.wood - 1, before.clay - 1, before.food));
        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, game.public);
    }

    #[test]
    fn e060_automatic_overlap_retries_the_one_resource_before_a028() {
        use crate::model::CostSubstitutionScope;
        let mut player = crate::model::Player::new(0, 0);
        crate::alt_action_access::register_occupation_cost_substitution(
            &mut player,
            crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves(),
        );
        player.cost_substitutions.push(crate::model::CostSubstitutionRule {
            scope: CostSubstitutionScope::OccupationCost,
            material_from: Good::Food,
            material_to: Good::Wood,
            max_per_action: None,
        });
        player.supply.wood = 1;
        let fee = BTreeMap::from([(Good::Food, 2)]);
        let legacy_explicit = CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
            material_from: Good::Food, material_to: Good::Wood, amount: 2,
        }]);
        assert!(player.resolve_cost_with_substitution_plan(CostSubstitutionScope::OccupationCost, &fee, Some(&legacy_explicit)).is_err());
        assert_eq!(player.resolve_cost_with_substitution_plan(CostSubstitutionScope::OccupationCost, &fee, None).unwrap(), BTreeMap::from([(Good::Wood, 1)]));
        player.supply.wood = 2;
        // A successful old automatic payment remains byte-for-byte the same.
        assert_eq!(player.resolve_cost_with_substitution_plan(CostSubstitutionScope::OccupationCost, &fee, None).unwrap(), BTreeMap::from([(Good::Wood, 2)]));
        player.supply.wood = 1;
        assert!(player.resolve_cost_with_substitution_plan(CostSubstitutionScope::OccupationCost, &BTreeMap::from([(Good::Food, 3)]), None).is_err());
    }

}