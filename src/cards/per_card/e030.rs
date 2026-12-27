// E030 子供のおもちゃ (Child's Toy) - per-card definition (Issue #3436).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E030 `card_text`, the
// authoritative transcription the Issue names):
//   各収穫の食料供給フェイズに、あなたの新生児は食料1ではなく食料2が必要となる。
// ("During the feeding phase of each harvest, each of your newborns requires
// 2 food instead of 1.")
//
// Identity (ledger row + data/bga-card-specs/E030.json): minor improvement,
// choice cost 1 wood OR 1 clay with no separate base cost (ledger
// 「1 木/1_レンガ」; spec `play.cost = null` + `play.cost_expr = one_of`),
// printed prerequisite 「ちょうど大人2人」 (exactly 2 adults, newborns
// excluded), 2 printed points, `post_play = played_area`.
//
// Vocabulary: the choice cost rides the existing D080 shape
// (`CardEffect::PlayCost` + `PlayCostExpr::OneOf`; every play path charges it
// and the first affordable option wins when the owner does not name one,
// tests/d080_brick_hammer.rs `D080-pay-food`). The other two printed rules
// have no registered CardRequirement / PassiveRule vocabulary —
// docs/rule-decisions.md (2026-12-14 Lane-C Batch C4-3) keeps the spec at
// `needs_resolution` for exactly those gaps (`family_exactly` adults_only, the
// `harvest_feeding` trigger, `newborn_food_requirement`). As the Issue
// directs (「語彙が無ければカード専用実装で進める」), they are implemented
// card-specifically on the exception-ops module that already encodes E030
// (src/housing_family_exceptions_ops.rs, from PR #1530) instead of growing
// shared vocabulary:
// - the prerequisite is judged inside the shared play validator's
//   card-specific gate (the D048 市民のはりぼて shape,
//   `prerequisites_met_in_context`) through
//   `housing_family_exceptions_ops::e030_adult_prerequisite_met`, so actual
//   payment, hints and legal-action generation share one reading;
// - the feeding requirement is applied inside the canonical feeding
//   resolution (`harvest::feed`) and mirrored in `hints::feeding_hints`
//   through `housing_family_exceptions_ops::e030_newborn_feeding_cost`.
//
// Rule readings (docs/rule-decisions.md Lane-C Batch C4-3, E030 entry; spec
// `review.notes`):
// - Cost: 1 wood OR 1 clay, no separate base cost (ledger 「1 木/1_レンガ」,
//   the `/` alternative-cost notation).
// - Prerequisite: exactly 2 adults EXCLUDING newborns — 2 adults + 1 newborn
//   born the same round still plays the card, 3 adults cannot, and the
//   exactly-2 reading (not "at most 2") is what the spec predicate and the
//   PR #1530 review note both record.
// - Feeding: each newborn (the family members the engine counts in
//   `Player::newborns` for this feeding phase, reset after each harvest)
//   requires 2 food instead of 1. The inflation enters the per-newborn base
//   BEFORE the shared feeding discount (E159 老いた守銭奴) subtracts its
//   「家族1人あたり…1つ減る」, because both cards modify the same effective
//   requirement. That composition is the project's own reading; no official
//   or community ruling on E030+E159 was found (see the PR description).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (E030
// matches no C-deck prefix and none of that chain's documented exact-id
// exclusions), so the definition reaches the default registry and every deal
// pool exactly once. E030 was never listed in a band file, and this change
// adds none (band files are outside this Issue's scope).
//
// Spec: data/bga-card-specs/E030.json — `review.status` stays
// `needs_resolution` because the recorded unresolved fields are the missing
// FORMAL vocabulary registration, not the rule semantics implemented here;
// this file is not edited to flip it. Contract:
// data/bga-card-tests/E030.json (all five cases are covered below).
//
// Sources: data/bga-card-specs/E030.json `bga.references` — third-party BGA
// wiki (https://agricola.cloudfree.jp/?p=2723, ちょうど大人2人 / 1 木/1 レンガ /
// 2VP) and the unofficial Agricola Revised Edition Unofficial Compendium v4.1
// (Cost 1W/1C, Req Exactly 2 Adults, newborns 2 food), both checked
// 2026-12-14; the official rulebook for the newborn baseline (a newborn eats
// 1 food); docs/rule-decisions.md Lane-C Batch C4-3 (PR #1207) and the PR
// #1530 review note for the exactly-2 prerequisite reading. No official
// Lookout erratum specific to this card was found.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PlayCostAtom, PlayCostExpr, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for E030 子供のおもちゃ (Child's Toy).
///
/// Minor improvement, choice cost 1 wood OR 1 clay (the D080 `PlayCost`
/// shape, so `cost` stays empty and the whole printed cost is the
/// expression), exactly-2-adults prerequisite enforced by the shared
/// validator's E030 gate, 2 printed points, played area. The newborn
/// feeding requirement is harvest-phase state resolved by
/// `harvest::feed`, so it carries no `CardEffect` either.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E030".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 2,
        effects: vec![CardEffect::PlayCost {
            expr: PlayCostExpr::OneOf {
                options: vec![
                    PlayCostExpr::Item {
                        item: PlayCostAtom::Good {
                            good: Good::Wood,
                            amount: 1,
                        },
                    },
                    PlayCostExpr::Item {
                        item: PlayCostAtom::Good {
                            good: Good::Clay,
                            amount: 1,
                        },
                    },
                ],
            },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardEffect, CardKind,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::harvest::FeedingPlan;
    use crate::hints::feeding_hints;
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::registry::build_default_registry;

    const ID: &str = "E030";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E030.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E030.json"
    ));

    // ---------------- definition / spec / contract ----------------

    /// Definition parity with the printed card, the spec and the test
    /// contract: minor improvement, choice cost 1 wood OR 1 clay with no
    /// separate base cost, exactly-2-adults (newborns excluded) prerequisite,
    /// 2 printed points, played area, and a mandatory every-harvest
    /// feeding-phase newborn requirement of 2 food resolved by the harvest
    /// engine instead of a CardEffect.
    #[test]
    fn e030_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(
            definition.cost,
            Vec::<(Good, u32)>::new(),
            "the whole printed cost is the one_of expression"
        );
        assert_eq!(definition.points, 2);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 1, "only the PlayCost expression");
        let CardEffect::PlayCost { expr } = &definition.effects[0] else {
            panic!("E030 must carry the choice-cost expression");
        };
        // The printed 1 木/1 レンガ choice, in printed order. PlayCostExpr's
        // serde shape (tag "type") is verbatim the spec's `play.cost_expr`,
        // so the definition and the recorded spec cannot drift apart.
        assert_eq!(
            serde_json::to_value(expr).expect("E030 cost expression JSON"),
            serde_json::json!({
                "type": "one_of",
                "options": [
                    {"type": "item", "item": {"kind": "good", "good": "wood", "amount": 1}},
                    {"type": "item", "item": {"kind": "good", "good": "clay", "amount": 1}}
                ]
            })
        );
        // (effects.len() == 1 already pins that no CardRequirement
        // approximation rides along: the exactly-2-adults prerequisite is
        // judged by the card-specific gate in the shared play validator.)

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E030 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "子供のおもちゃ");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert!(
            spec["play"]["cost"].is_null(),
            "the ledger records 1 木/1_レンガ as a choice cost, not a base cost"
        );
        assert_eq!(
            spec["play"]["cost_expr"],
            serde_json::json!({
                "type": "one_of",
                "options": [
                    {"type": "item", "item": {"kind": "good", "good": "wood", "amount": 1}},
                    {"type": "item", "item": {"kind": "good", "good": "clay", "amount": 1}}
                ]
            })
        );
        assert_eq!(
            spec["play"]["prerequisites"][0]["predicate"], "family_exactly",
            "the printed 「ちょうど大人2人」"
        );
        assert_eq!(spec["play"]["prerequisites"][0]["params"]["count"], 2);
        assert_eq!(
            spec["play"]["prerequisites"][0]["params"]["adults_only"], true,
            "newborns do not count toward the prerequisite"
        );
        assert_eq!(spec["play"]["printed_points"], 2);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_feeding");
        assert_eq!(effect["steps"][0]["params"]["kind"], "newborn_food_requirement");
        assert_eq!(effect["steps"][0]["params"]["amount"], 2);
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "every_harvest");
        assert_eq!(effect["duration"], "permanent");
        // The spec stays needs_resolution (fail-closed): the recorded
        // unresolved fields are the missing formal vocabulary registration,
        // not the semantics implemented here. Flipping it is owned by a
        // later vocabulary-registration step, which would also update this
        // assertion.
        assert_eq!(spec["review"]["status"], "needs_resolution");
        let unresolved = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("E030 unresolved fields");
        let joined = unresolved
            .iter()
            .map(|value| value.as_str().expect("unresolved field text"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("family_exactly"), "{joined}");
        assert!(joined.contains("harvest_feeding"), "{joined}");
        assert!(joined.contains("newborn_food_requirement"), "{joined}");
        let status = spec["review"]["implementation_status"]
            .as_str()
            .expect("E030 implementation_status");
        assert!(
            ["not_started", "in_progress", "implemented", "tested"].contains(&status),
            "unexpected E030 implementation_status {status}"
        );

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("E030 contract JSON");
        assert_eq!(contract["card_id"], ID);
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("E030 contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            vec![
                "E030-newborn",
                "E030-no-newborn",
                "E030-points",
                "E030-prereq-two-adults-with-newborn",
                "E030-prereq-three-adults-rejected",
            ]
        );
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("E030 spec test ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "the spec ids must match the contract");
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends,
    /// so E030 reaches the default registry and every deal pool without any
    /// band file entry.
    #[test]
    fn e030_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "E030 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E030 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("E030 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    // ---------------- play: choice cost + exactly-2-adults ----------------

    /// Two-player game with E030 in seat 0's hand, dealt from the default
    /// registry pool. `CardState::from_hands` requires exactly seven
    /// occupations and seven minor improvements per seat, so both hands are
    /// filled from the same deal pool (seat 0 keeps E030).
    fn e030_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "E030 must be registered in the default deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![ID.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3436,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E030 scenario game setup")
    }

    /// The printed play: the choice cost is charged from the owner's supply,
    /// then the card is in front of them with its 2 printed points.
    fn play_e030(game: &mut Game) {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing E030 must succeed");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));
    }

    fn plans_for(game: &Game) -> Vec<FeedingPlan> {
        vec![FeedingPlan::default(); game.public.players.len()]
    }

    fn is_offered(game: &Game) -> bool {
        game.detail_hints(Space::MeetingPlace)
            .minors
            .iter()
            .any(|id| id == ID)
    }

    /// The printed choice cost: exactly one of 1 wood / 1 clay is charged.
    /// With only wood the wood branch pays; with only clay the clay branch
    /// pays; with both the first option (wood) wins — the recorded D080
    /// semantics for owner-unnamed one_of costs.
    #[test]
    fn e030_plays_for_one_wood_or_one_clay() {
        let mut wood_game = e030_game();
        wood_game.public.players[0].supply.wood = 1;
        play_e030(&mut wood_game);
        let owner = &wood_game.public.players[0];
        assert_eq!(owner.supply.wood, 0, "the wood branch is charged");
        assert_eq!(owner.supply.clay, 0, "no clay is charged alongside");

        let mut clay_game = e030_game();
        clay_game.public.players[0].supply.clay = 1;
        play_e030(&mut clay_game);
        let owner = &clay_game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "the clay branch is charged");
        assert_eq!(owner.supply.wood, 0, "no wood is charged alongside");

        let mut both_game = e030_game();
        both_game.public.players[0].supply.wood = 1;
        both_game.public.players[0].supply.clay = 1;
        play_e030(&mut both_game);
        let owner = &both_game.public.players[0];
        assert_eq!(
            owner.supply.wood, 0,
            "the first option wins when the owner does not name one"
        );
        assert_eq!(owner.supply.clay, 1);
    }

    /// `E030-prereq-two-adults-with-newborn`: the prerequisite counts ADULTS
    /// only, so 2 adults + 1 newborn born the same round may still play the
    /// card (rule-decisions.md Lane-C Batch C4-3), paying the printed cost
    /// and scoring its 2 printed points (`E030-points`). The legal-action
    /// hints offer the card to that family.
    #[test]
    fn e030_two_adults_with_a_newborn_can_play() {
        let mut game = e030_game();
        game.public.players[0].family = 3;
        game.public.players[0].newborns = 1;
        game.public.players[0].supply.wood = 1;
        assert!(is_offered(&game), "2 adults + a newborn is a legal E030 play");
        play_e030(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 0, "wood_delta -1");
        assert_eq!(owner.card_points, 2, "the printed 2 points land at play time");
    }

    /// `E030-prereq-three-adults-rejected` plus the exactly-2 reading: 3
    /// adults cannot play the card, and neither can 1 adult — the printed
    /// 「ちょうど大人2人」 is an equality (spec `family_exactly count:2
    /// adults_only:true`; the PR #1530 review note flags the old
    /// at-most-2 helper guard as the deviation). A rejected play changes
    /// nothing.
    #[test]
    fn e030_rejects_families_other_than_two_adults() {
        for (family, newborns, adults) in [(3, 0, 3), (1, 0, 1)] {
            let mut game = e030_game();
            game.public.players[0].family = family;
            game.public.players[0].newborns = newborns;
            game.public.players[0].supply.clay = 1;
            assert!(!is_offered(&game), "E030 must not be offered to a {adults}-adult family");
            let before = game.public.clone();
            let error = game
                .apply(Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: ID.to_owned(),
                    },
                })
                .expect_err("E030 requires exactly 2 adults");
            assert!(
                error.contains("prerequisites are unmet"),
                "unexpected error: {error}"
            );
            assert_eq!(game.public, before, "a rejected play changes nothing");
            assert_eq!(game.public.players[0].family.saturating_sub(newborns), adults);
        }
    }

    // ---------------- harvest feeding phase ----------------

    /// `E030-newborn`: with E030 played, each newborn requires 2 food
    /// instead of 1 in this feeding phase. 3 adults + 1 newborn owe
    /// 3*2 + 1*2 = 8 with the card and 3*2 + 1*1 = 7 without it; both pay
    /// through the same canonical feeding resolution.
    #[test]
    fn e030_newborn_requires_two_food_in_the_feeding_phase() {
        let mut with_card = e030_game();
        // Grant the printed cost first: the choice cost needs 1 wood or
        // 1 clay in supply, and the default supply carries none.
        with_card.public.players[0].supply.wood = 1;
        play_e030(&mut with_card);
        with_card.public.players[0].family = 4;
        with_card.public.players[0].newborns = 1;
        with_card.public.players[0].supply.food = 8;
        let plans = plans_for(&with_card);
        with_card
            .feed_after_fields(&plans)
            .expect("the E030 feeding phase resolves");
        let owner = &with_card.public.players[0];
        assert_eq!(owner.supply.food, 0, "all 8 food are consumed");
        assert_eq!(owner.begging, 0, "8 owed is exactly payable");

        let mut plain = e030_game();
        plain.public.players[0].family = 4;
        plain.public.players[0].newborns = 1;
        plain.public.players[0].supply.food = 8;
        let plans = plans_for(&plain);
        plain
            .feed_after_fields(&plans)
            .expect("the plain feeding phase resolves");
        assert_eq!(
            plain.public.players[0].supply.food, 1,
            "without E030 the newborn eats the printed 1 food (7 owed)"
        );
        assert_eq!(plain.public.players[0].begging, 0);
    }

    /// `E030-no-newborn`: with no newborn the card adds nothing — the owed
    /// figure equals the plain family's.
    #[test]
    fn e030_without_newborns_costs_no_extra_food() {
        let mut with_card = e030_game();
        with_card.public.players[0].supply.wood = 1;
        play_e030(&mut with_card);
        with_card.public.players[0].family = 3;
        with_card.public.players[0].newborns = 0;
        with_card.public.players[0].supply.food = 6;
        let plans = plans_for(&with_card);
        with_card
            .feed_after_fields(&plans)
            .expect("the E030 feeding phase resolves");
        let owner = &with_card.public.players[0];
        assert_eq!(owner.supply.food, 0, "6 owed = 3 adults * 2 food");
        assert_eq!(owner.begging, 0);

        let mut plain = e030_game();
        plain.public.players[0].family = 3;
        plain.public.players[0].newborns = 0;
        plain.public.players[0].supply.food = 6;
        let plans = plans_for(&plain);
        plain
            .feed_after_fields(&plans)
            .expect("the plain feeding phase resolves");
        assert_eq!(plain.public.players[0].supply.food, 0);
        assert_eq!(plain.public.players[0].begging, 0);
    }

    /// E159 老いた守銭奴 composition: the shared per-person discount reduces
    /// the EFFECTIVE newborn requirement, so it applies after the E030
    /// inflation and floors at 0 — with E030 + discount 1 a newborn eats 1
    /// (2-1), not 0+1; with discount 2 both requirements floor at 0. The
    /// discount figure is the same `feeding_discount_per_person` the E159
    /// passive accumulates.
    #[test]
    fn e030_feeding_cost_composes_with_the_feeding_discount() {
        let mut game = e030_game();
        game.public.players[0].supply.wood = 1;
        play_e030(&mut game);
        game.public.players[0].family = 4;
        game.public.players[0].newborns = 1;
        game.public.players[0].feeding_discount_per_person = 1;
        game.public.players[0].supply.food = 4;
        let plans = plans_for(&game);
        game
            .feed_after_fields(&plans)
            .expect("the discounted E030 feeding phase resolves");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0, "owed = 3 adults * 1 + newborn * (2-1) = 4");
        assert_eq!(owner.begging, 0);

        let mut floored = e030_game();
        floored.public.players[0].supply.wood = 1;
        play_e030(&mut floored);
        floored.public.players[0].family = 4;
        floored.public.players[0].newborns = 1;
        floored.public.players[0].feeding_discount_per_person = 2;
        floored.public.players[0].supply.food = 4;
        let plans = plans_for(&floored);
        floored
            .feed_after_fields(&plans)
            .expect("the floored E030 feeding phase resolves");
        assert_eq!(
            floored.public.players[0].supply.food, 4,
            "a discount of 2 floors both requirements at zero"
        );
        assert_eq!(floored.public.players[0].begging, 0);
    }

    /// The feeding hints mirror the canonical owed figure (web feeding
    /// previews read them), so the E030 newborn inflation is visible to the
    /// player before the plan is submitted.
    #[test]
    fn e030_feeding_hints_reflect_the_inflated_newborn_cost() {
        let mut owner = Player::new(0, 0);
        owner.family = 4;
        owner.newborns = 1;
        assert_eq!(feeding_hints(&owner).owed_food, 7, "3 adults * 2 + newborn * 1");
        owner.played_cards.push(ID.to_owned());
        assert_eq!(feeding_hints(&owner).owed_food, 8, "the newborn now requires 2 food");
        owner.newborns = 0;
        owner.family = 3;
        assert_eq!(feeding_hints(&owner).owed_food, 6, "no newborn, no extra food");
    }
}
