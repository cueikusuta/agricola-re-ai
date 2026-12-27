// C041 農産店 (Farm Store) - per-card definition (Issue #3437).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row C041
// `card_text`): 「収穫の食料供給フェイズの後に、ちょうど食料1を異なる種類の資材2
// または野菜1と交換できる。」 ("After the harvest feeding phase, you may exchange
// exactly 1 food for 2 different kinds of building resource or for 1 vegetable.")
//
// Identity (ledger row + data/bga-card-specs/C041.json): minor improvement,
// cost 2 wood + 2 clay, 0 printed points, no printed prerequisite
// (`play.prerequisites` is `[]`), `post_play = played_area`, eligible at 2, 3,
// and 4 players (ledger `eligible_2/3/4 = yes`).
//
// Effect: the existing `CardEffect::SpendResource` vocabulary with the new
// `SpendResourceTrigger::HarvestAfterFeeding` trigger. Seven owner options,
// each paying exactly 1 food:
// - 6 options, one per unordered pair of DISTINCT building resources
//   (wood/clay/reed/stone), granting 1 of each — the "異なる種類の資材2" reading
//   (a pair of the same resource is not offered);
// - 1 option granting 1 vegetable — the "野菜1" reading.
// `optional: true` keeps the exchange an owner choice (「交換できる」).
//
// Timing: the printed window is 「収穫の食料供給フェイズの後」, i.e. after the
// feeding payment and before breeding. The engine runs the trigger in the same
// window as the D076 post-feeding relief (`src/harvest.rs`, live path and
// `feed_after_fields` preview), so the exchange only sees food left over after
// the meals are paid. It must not run in the earlier pre-feeding window used by
// D108/D133/D155, which would let the exchange consume food that the family
// needs. Execution stays plan-driven: `FeedingPlan::spend_choices["C041"]`
// carries at most one option index per harvest; a declined plan (no entry), an
// out-of-range index, and an unaffordable option (no food left) all resolve to
// nothing, never a partial payment.
//
// Sources for the rule reading (checked 2026-12-25):
// - Printed text: the ledger `card_text` above (the card's own wording).
// - Secondary, third-party: BGA wiki card page
//   https://agricola.cloudfree.jp/cardlist_377/ (農産店, last updated 2024/10/10),
//   which states the same effect 「収穫の食料供給フェイズの後に、ちょうど食料1を
//   異なる種類の資材2または野菜1と交換できる。」. This is not an official ruling.
// - Official publisher rules (Consul Dirigens, listed in the ledger as
//   eligibility_source_url) were not fetched by this change, and the unofficial
//   Compendium v4.1 entry for this card was not found by search. No official FAQ
//   or ruling on the timing or on the "2 different" wording was found, so the
//   printed text is taken at face value. The text is unambiguous on both points.
//
// Spec: data/bga-card-specs/C041.json (`review.status = bga_checked`,
// `unresolved_fields` empty).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains for
// C-band ids, so the definition reaches the default registry and the 2-, 3-,
// and 4-player pools exactly once. No band file is touched.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::Good;

/// One printed C041 option: pay exactly 1 food, receive `goods` (one each).
fn c041_one_food_for(goods: &[Good]) -> SpendResourceOption {
    SpendResourceOption {
        costs: vec![(Good::Food, ResourceAmount::Fixed(1))],
        gain_goods: goods
            .iter()
            .map(|good| (*good, ResourceAmount::Fixed(1)))
            .collect(),
        gain_animal: None,
        gain_animals: Vec::new(),
        gain_points: 0,
                    fence_cost: 0,
    }
}

/// The seven printed options in ledger order: the six pairs of distinct
/// building resources (wood-clay, wood-reed, wood-stone, clay-reed,
/// clay-stone, reed-stone), then the single vegetable.
fn c041_printed_options() -> Vec<SpendResourceOption> {
    let building = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
    let mut options = Vec::new();
    for (index, first) in building.iter().enumerate() {
        for second in &building[index + 1..] {
            options.push(c041_one_food_for(&[*first, *second]));
        }
    }
    options.push(c041_one_food_for(&[Good::Vegetable]));
    options
}

/// Returns the CardDefinition for C041 農産店 (Farm Store).
///
/// Minor improvement, cost 2 wood + 2 clay, 0 printed points, no prerequisite.
/// One optional `SpendResource` on the post-feeding trigger offers the seven
/// printed exchanges — see the file header for sources and timing.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C041".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2), (Good::Clay, 2)],
        points: 0,
        effects: vec![CardEffect::SpendResource {
            trigger: SpendResourceTrigger::HarvestAfterFeeding,
            options: c041_printed_options(),
            optional: true,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{all_per_card_definitions, card_set_for_game, default_registry};
    use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
    use crate::cards::{ResourceAmount, SpendResourceTrigger};
    use crate::harvest::FeedingPlan;
    use crate::model::{Config, Game, Good};

    const CARD: &str = "C041";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C041.json"
    ));

    // ---------------- definition / spec ----------------

    #[test]
    fn c041_definition_matches_the_printed_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 2), (Good::Clay, 2)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::SpendResource {
                trigger,
                options,
                optional,
            }] => {
                assert_eq!(*trigger, SpendResourceTrigger::HarvestAfterFeeding);
                assert!(*optional, "「交換できる」 is an owner choice, not a mandate");
                assert_eq!(options.len(), 7, "six distinct pairs plus one vegetable");
                for option in options {
                    assert_eq!(
                        option.costs,
                        vec![(Good::Food, ResourceAmount::Fixed(1))],
                        "every printed exchange gives up exactly 1 food"
                    );
                    assert!(option.gain_animal.is_none(), "no animal is granted");
                    assert!(option.gain_animals.is_empty(), "no animal is granted");
                    assert_eq!(option.gain_points, 0, "no bonus point is granted");
                }
                let fixed = |good: Good| (good, ResourceAmount::Fixed(1));
                let gains: Vec<Vec<(Good, ResourceAmount)>> =
                    options.iter().map(|o| o.gain_goods.clone()).collect();
                assert_eq!(gains[0], vec![fixed(Good::Wood), fixed(Good::Clay)]);
                assert_eq!(gains[1], vec![fixed(Good::Wood), fixed(Good::Reed)]);
                assert_eq!(gains[2], vec![fixed(Good::Wood), fixed(Good::Stone)]);
                assert_eq!(gains[3], vec![fixed(Good::Clay), fixed(Good::Reed)]);
                assert_eq!(gains[4], vec![fixed(Good::Clay), fixed(Good::Stone)]);
                assert_eq!(gains[5], vec![fixed(Good::Reed), fixed(Good::Stone)]);
                assert_eq!(
                    gains[6],
                    vec![(Good::Vegetable, ResourceAmount::Fixed(1))],
                    "the vegetable option grants exactly 1 vegetable"
                );
            }
            other => panic!("unexpected C041 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C041 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "農産店");
        assert_eq!(spec["identity"]["name_en"], "Farm Store");
        assert_eq!(spec["play"]["cost"][0]["good"], "wood");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(spec["play"]["cost"][1]["good"], "clay");
        assert_eq!(spec["play"]["cost"][1]["amount"], 2);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_harvest_feeding");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["decision_owner"], "owner");
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "exchange");
        assert_eq!(step["params"]["give"]["food"], 1);
        assert_eq!(
            step["params"]["receive_options"].as_array().map(Vec::len),
            Some(7),
            "six pairs plus one vegetable"
        );
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn c041_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(); exactly one C041 reaches the default
        // registry, and the printed 2/3/4-player eligibility puts it in every
        // pool.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("C041 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("C041 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        for players in [2, 3, 4] {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "C041 is in the {players}-player deal pool"
            );
        }
    }

    // ---------------- real-engine behaviour ----------------

    /// A four-player game with C041 in seat 0's played area. The set is
    /// padded with inert cards so `CardSet::validate` and the deal stay
    /// deterministic. Every seat starts with `food`; whatever the meals leave
    /// over is what the post-feeding window may exchange.
    fn setup(food: u32) -> Game {
        let mut definitions = vec![card_definition()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 341,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("4p C041 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players {
            player.supply.food = food;
        }
        game
    }

    /// Every good the supply tracks, compared one by one (`Supply` has no
    /// `PartialEq`).
    fn assert_same_supply(actual: &crate::model::Supply, expected: &crate::model::Supply) {
        for good in [
            Good::Wood,
            Good::Clay,
            Good::Reed,
            Good::Stone,
            Good::Food,
            Good::Grain,
            Good::Vegetable,
        ] {
            assert_eq!(actual.get(good), expected.get(good), "{good:?} differs");
        }
    }

    /// Runs one harvest (round 4) for the prepared game. `choice` puts the
    /// option index into seat 0's `spend_choices`; `None` declines. Every
    /// other plan field stays at its default, so runs differ only in the
    /// printed choice.
    fn run_harvest(mut game: Game, choice: Option<usize>) -> Game {
        game.public.round = 4;
        let mut feeding = vec![FeedingPlan::default(); 4];
        if let Some(index) = choice {
            feeding[0].spend_choices.insert(CARD.to_owned(), index);
        }
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.harvest(&feeding, &breeding)
            .expect("the harvest must complete");
        game
    }

    /// Option 0 (wood + clay) pays exactly 1 food after the meals and grants
    /// one wood and one clay; the declined control run keeps its supplies.
    #[test]
    fn c041_exchange_pays_one_food_for_two_distinct_building_resources() {
        let declined = run_harvest(setup(6), None);
        let accepted = run_harvest(setup(6), Some(0));
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.food + 1, before.food, "exactly 1 food is paid");
        assert_eq!(after.wood, before.wood + 1, "1 wood is granted");
        assert_eq!(after.clay, before.clay + 1, "1 clay is granted");
        assert_eq!(after.reed, before.reed, "no reed is granted");
        assert_eq!(after.stone, before.stone, "no stone is granted");
        assert_eq!(after.vegetable, before.vegetable, "no vegetable is granted");
    }

    /// Option 5 (reed + stone) maps to the printed pair, not to a wood or
    /// clay option; the index-to-pair order is the ledger order.
    #[test]
    fn c041_reed_and_stone_option_grants_the_matching_pair() {
        let declined = run_harvest(setup(6), None);
        let accepted = run_harvest(setup(6), Some(5));
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.food + 1, before.food, "exactly 1 food is paid");
        assert_eq!(after.reed, before.reed + 1, "1 reed is granted");
        assert_eq!(after.stone, before.stone + 1, "1 stone is granted");
        assert_eq!(after.wood, before.wood, "no wood is granted");
        assert_eq!(after.clay, before.clay, "no clay is granted");
    }

    /// Option 6 pays 1 food for exactly 1 vegetable and no building resource.
    #[test]
    fn c041_vegetable_option_grants_one_vegetable() {
        let declined = run_harvest(setup(6), None);
        let accepted = run_harvest(setup(6), Some(6));
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.food + 1, before.food, "exactly 1 food is paid");
        assert_eq!(after.vegetable, before.vegetable + 1, "1 vegetable is granted");
        assert_eq!(after.wood, before.wood, "no wood is granted");
        assert_eq!(after.clay, before.clay, "no clay is granted");
        assert_eq!(after.reed, before.reed, "no reed is granted");
        assert_eq!(after.stone, before.stone, "no stone is granted");
    }

    /// The window is after the feeding payment: with food for exactly the
    /// meals there is no leftover food, so the exchange cannot be paid from
    /// food the family needs. Accepting the option changes nothing. (A
    /// pre-feeding exchange would take that food and leave the family short.)
    #[test]
    fn c041_exchange_cannot_use_food_needed_for_the_meals() {
        let declined = run_harvest(setup(4), None);
        let accepted = run_harvest(setup(4), Some(0));
        assert_eq!(
            declined.public.players[0].supply.food, 0,
            "the meals consume all 4 food"
        );
        assert_same_supply(
            &accepted.public.players[0].supply,
            &declined.public.players[0].supply,
        );
    }

    /// An out-of-range option index is declined, not an error: the harvest
    /// completes and no supply changes.
    #[test]
    fn c041_out_of_range_choice_resolves_to_nothing() {
        let declined = run_harvest(setup(6), None);
        let accepted = run_harvest(setup(6), Some(7));
        assert_same_supply(
            &accepted.public.players[0].supply,
            &declined.public.players[0].supply,
        );
    }

    /// C108 居候: the owner skips the whole harvest and has no feeding
    /// phase, so the post-feeding exchange must not resolve for them even
    /// with leftover food and an accepted choice. The declined control runs
    /// the same skipped harvest, so both supplies stay identical.
    #[test]
    fn c041_exchange_does_not_fire_for_a_c108_skipped_owner() {
        let mut skipped_declined = setup(6);
        skipped_declined.public.players[0].c108_next_harvest_skip.arm();
        let declined = run_harvest(skipped_declined, None);
        let mut skipped_accepted = setup(6);
        skipped_accepted.public.players[0].c108_next_harvest_skip.arm();
        let accepted = run_harvest(skipped_accepted, Some(0));
        assert_same_supply(
            &accepted.public.players[0].supply,
            &declined.public.players[0].supply,
        );
    }
}
