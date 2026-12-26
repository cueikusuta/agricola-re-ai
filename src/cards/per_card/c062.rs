// C062 Cooking Hearth Extension - per-card definition (Issue #3440).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, authoritative):
// each harvest, once, using each cooking (pot) improvement, when cooking
// 1 animal or 1 vegetable gain double the food.
//
// Cost: 2 clay, 0 printed points, no prerequisite, played_area.
// Ledger row: cost clay:2, points 0, eligible 2/3/4 players.
//
// Sources (official/unofficial recorded per AGENTS.md item 3):
// - Primary: printed card text in the ledger (above). It fixes the scope:
//   harvest only, once per cooking improvement, exactly 1 animal or
//   1 vegetable, double food.
// - Unofficial corroborating: The Unofficial Agricola Compendium
//   (https://www.reedstonefood.com/agricola/compendium) C062 entry:
//   "Each harvest, you can use each of your cooking improvements once to
//   get double the amount of food for 1 animal or vegetable."
// - Unofficial corroborating: BGA Agricola card list wiki
//   (https://agricola.cloudfree.jp/cardlist_en/) C062 row prints the same
//   scope. No official Lookout FAQ entry for C062 was found, so no
//   unresolved ruling is claimed beyond the printed text.
//
// Mechanism: engine-level like D056/C053, so effects stays empty on
// purpose. c_cooking_and_bundle_ops::c062_doubled_food computes the
// extra (one additional base yield per cooking improvement owned; every
// cooking improvement, hearth or fireplace, brings its own slot, with
// the base rate taken from the engine's best cooking rate). src/harvest.rs feed
// applies it to fireplace-rate vegetable conversions and feed_animals
// to slaughtered animals; the extra joins the yield before the owed
// split, so it can cover meals. Anytime cooking outside harvest does
// not trigger (printed scope is harvest only, and the slots are reset
// every feeding phase because they are local to feed).
//
// Registration: build.rs auto-collects this file; verified_band_c_cards
// chains C-prefixed per-card definitions, so C062 joins exactly once.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C062 (Cooking Hearth Extension).
///
/// Minor improvement, cost 2 clay, no prerequisite, 0 printed points,
/// played_area. The harvest doubling is applied by the engine feeding
/// phase (see header), so the effect vector stays empty by design.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C062".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::c_cooking_and_bundle_ops::{c062_doubled_food, c062_doubling_slots};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards, CardKind,
        CardSet,
    };
    use crate::harvest::{FeedSource, FeedingPlan};
    use crate::model::{pasture_border, Animal, Config, Game, Good, Improvement, Pasture, Player, Tile};

    const CARD: &str = "C062";
    const SPEC: &str =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/C062.json"));
    const TESTS: &str =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/C062.json"));
    const LEDGER: &str =
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-base-ledger.csv"));

    #[test]
    fn c062_definition_matches_printed_card_spec_and_ledger() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, crate::cards::PostPlayDestination::PlayedArea);
        assert!(card.effects.is_empty(), "engine-wired harvest doubling (D056 pattern)");

        let row = LEDGER.lines().find(|l| l.starts_with("C062,")).expect("ledger row");
        let cols: Vec<&str> = row.split(',').collect();
        assert_eq!(cols[2], "minor_improvement");
        assert_eq!(cols[6], "clay:2");
        assert_eq!(cols[9], "0");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("spec");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["play"]["cost"], serde_json::json!([{"good": "clay", "amount": 2}]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("contract");
        let ids: Vec<&str> = contract["cases"].as_array().expect("cases")
            .iter().map(|c| c["id"].as_str().expect("id")).collect();
        assert_eq!(ids, vec!["C062-normal", "C062-once-per-improvement", "C062-no-cooking-improvement"]);
    }

    #[test]
    fn c062_registered_exactly_once_and_playable_for_two_clay() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert_eq!(verified_band_c_cards().iter().filter(|c| c.id == CARD).count(), 1);
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition(CARD).is_some());
        }
        let set = CardSet { definitions: vec![card_definition()] };
        let def = card_definition();
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, &def, &p, 1, 0), "needs 2 clay");
        p.supply.set(Good::Clay, 2);
        assert!(can_play(&set, &def, &p, 1, 0));
        assert!(can_play(&set, &def, &p, 14, 0));
    }

    #[test]
    fn c062_helper_requires_card_improvement_and_a_conversion() {
        let mut owner = Player::new(0, 0);
        owner.improvements.push(Improvement::Fireplace2);
        assert_eq!(c062_doubled_food(&owner, 1, 0, 2), 0, "no C062 played");
        owner.played_cards.push(CARD.into());
        assert_eq!(c062_doubled_food(&owner, 0, 0, 2), 0, "no conversion");
        assert_eq!(c062_doubled_food(&owner, 1, 0, 2), 2, "first conversion doubles");
        assert_eq!(c062_doubled_food(&owner, 3, 1, 2), 0, "slot already used this harvest");
        owner.improvements.push(Improvement::Fireplace3);
        assert_eq!(c062_doubled_food(&owner, 3, 1, 2), 2, "second improvement has its own slot");
        let mut mixed = Player::new(3, 0);
        mixed.played_cards.push(CARD.into());
        mixed.improvements.push(Improvement::Hearth4);
        mixed.improvements.push(Improvement::Fireplace2);
        assert_eq!(c062_doubling_slots(&mixed), 2, "hearth and fireplace each bring a slot");
        assert_eq!(c062_doubled_food(&mixed, 2, 0, 2), 4, "hearth+fireplace each double once");
        let bare = Player::new(1, 0);
        let mut bare = bare;
        bare.played_cards.push(CARD.into());
        assert_eq!(c062_doubled_food(&bare, 1, 0, 2), 0, "no cooking improvement, no doubling");
    }

    fn game_with(owned: bool, improvements: &[Improvement]) -> Game {
        let mut game = Game::new(Config::default());
        game.replace_card_set(CardSet::new(vec![card_definition()]));
        game.public.round = 4;
        let p0 = &mut game.public.players[0];
        if owned {
            p0.played_cards.push(CARD.into());
        }
        p0.improvements = improvements.to_vec();
        // Game::new seeds the start player with 2 food (3 for others);
        // start from zero so leftovers measure only the conversions
        // under test, not the trimmed initial stock.
        p0.supply.food = 0;
        game.public.players[1].supply.food = 4;
        game
    }

    fn harvest(game: &mut Game, first: FeedSource) {
        // validate() requires every source exactly once; put the source
        // under test first and keep the default order for the rest.
        let mut priorities: Vec<FeedSource> = FeedSource::ALL
            .into_iter()
            .filter(|source| *source != first)
            .collect();
        priorities.insert(0, first);
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0] = FeedingPlan { priorities, preserve_pairs_first: false, ..Default::default() };
        // Breeding eligibility is judged after feeding, and every case
        // here leaves a post-feeding sheep count below the threshold
        // (0 or 1), so no birth decision is eligible. A pre-feeding
        // simple() plan would wrongly demand one for the 3-sheep case.
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(|_| BreedingPlan {
                births: Vec::new(),
                before_birth: None,
                e090_plows: 0,
            })
            .collect();
        game.harvest(&feeding, &breeding).expect("harvest succeeds");
    }

    fn add_pasture(game: &mut Game, id: u8, cells: &[usize], animal: Animal, quantity: u32) {
        let p = &mut game.public.players[0];
        for &cell in cells {
            p.farm[cell].tile = Tile::Pasture { id };
        }
        p.fences.extend(pasture_border(cells));
        p.pastures.push(Pasture { id, cells: cells.to_vec(), animal: Some(animal), quantity });
    }

    /// C062-normal: 1 sheep cooked at Fireplace2 (base 2) doubles to 4,
    /// exactly covering a family of 2 (owed 4) with no begging marker.
    #[test]
    fn c062_normal_sheep_doubles_to_four_food() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        add_pasture(&mut game, 1, &[0, 1], Animal::Sheep, 1);
        harvest(&mut game, FeedSource::Sheep);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0, "doubled sheep (2+2) covers the meal");
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }

    /// Without the played card the same sheep yields only 2. The engine
    /// records every unmet food as a begging marker (`begging += owed`),
    /// so 2 owed food leaves 2 markers.
    #[test]
    fn c062_not_played_sheep_yields_base_only() {
        let mut game = game_with(false, &[Improvement::Fireplace2]);
        add_pasture(&mut game, 1, &[0, 1], Animal::Sheep, 1);
        harvest(&mut game, FeedSource::Sheep);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 2, "base 2 leaves 2 owed");
        assert_eq!(p.supply.food, 0);
    }

    /// C062-once-per-improvement: family of 3 owes 6. First sheep 2+2,
    /// second sheep base 2 only; the third sheep is never touched.
    #[test]
    fn c062_doubles_only_first_conversion_per_improvement() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        game.public.players[0].family = 3;
        add_pasture(&mut game, 1, &[0, 1], Animal::Sheep, 3);
        harvest(&mut game, FeedSource::Sheep);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0);
        assert_eq!(p.supply.food, 0, "second conversion must not double");
        assert_eq!(p.animal_count(Animal::Sheep), 1);
    }

    /// Vegetable path: first vegetable at fireplace rate 2 doubles;
    /// a second owned improvement doubles a second vegetable.
    #[test]
    fn c062_vegetable_doubles_once_per_improvement() {
        let mut game = game_with(true, &[Improvement::Fireplace2]);
        game.public.players[0].supply.vegetable = 2;
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0, "2 + doubled 2 covers owed 4");
        assert_eq!(p.supply.vegetable, 1, "second vegetable untouched");
        assert_eq!(p.supply.food, 0);

        let mut game = game_with(true, &[Improvement::Fireplace2, Improvement::Fireplace3]);
        game.public.players[0].family = 3;
        game.public.players[0].supply.vegetable = 3;
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!(p.begging, 0);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.supply.food, 2, "two base yields + two doubled extras = 8, owed 6");
    }

    /// C062-no-cooking-improvement: card played but no pot improvement,
    /// vegetables convert raw 1:1 and nothing doubles.
    #[test]
    fn c062_without_cooking_improvement_nothing_doubles() {
        let mut game = game_with(true, &[]);
        game.public.players[0].supply.vegetable = 2;
        harvest(&mut game, FeedSource::Vegetables);
        let p = &game.public.players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.begging, 2, "raw 1:1 conversions leave 2 owed");
    }
}
