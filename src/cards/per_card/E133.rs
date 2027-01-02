// E133 チャンピオンブリーダー (Champion Breeder) - per-card definition (Issue #3442).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E133 `card_text`, the
// authoritative transcription the Issue names):
//   収穫の繁殖フェイズに2/3以上の家畜の子を農場に新しく飼うたび、それぞれボーナス1/2点を得る。
// ("During the breeding phase of a harvest, each time you newly keep 2/3 or
// more animal offspring on your farm, you get 1/2 bonus points respectively.")
//
// Identity (ledger row + data/bga-card-specs/E133.json): occupation, no cost,
// no prerequisite, 0 printed points, `post_play = played_area`.
//
// Rule reading (recorded in docs/rule-decisions.md, E123-E136 block): the
// printed "2/3以上" pairs with "1/2点", so the tier is the TOTAL number of
// newborn animals the owner keeps on the farm in that breeding phase -
// 2 newborns -> 1 bonus point, 3 or more -> 2 bonus points. It is neither a
// per-species count nor a fractional 0.5-point-per-newborn rate: the base game
// breeds at most one offspring per species per harvest (3 in total), and the
// third-party BGA card wiki's strategy note caps the card at 12 points over
// the six harvests (= 2 points per harvest), which only holds for this tiered
// reading. The unofficial Revised Edition Compendium v4.1 (E133 entry) reads
// the card the same way: "Each time you place 2 or 3+ newborn animals on your
// farm during the breeding phase of the harvest, you get 1 or 2 bonus points,
// respectively." Both are secondary sources; the printed text is the primary
// one and they agree with it.
//
// "Newly keep ... on your farm" is the engine's kept-vs-discarded split of
// `BreedingPlan`: a birth the owner places in a pasture, an unfenced stable,
// the single pet slot, or a card holding space is kept; a birth that cannot be
// accommodated is returned to the general supply (`BirthDestination::Discard`)
// and is not "newly kept", so it does not count. No source spells out the pet
// slot explicitly; the project reads a pet as a kept animal (the house is on
// the farm board and a pet is a normal animal in every other respect), and
// data/bga-card-specs/E133.json records that as the remaining open point.
//
// Vocabulary: the effect is automatic and needs no player decision, so -
// exactly like E073 大鎌 in this directory - the definition carries no
// CardEffect and the printed rule is resolved inside the harvest's breeding
// phase. `harvest::run_harvest_from_stage` applies each owner's
// `BreedingPlan`, then calls `award_breeding_phase_bonus` for owners whose
// card set holds this definition. The award adds to `Player::bonus_points`
// (the same accumulator B132 地主 uses); `card_points` stays the printed
// points only.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains, so the
// definition reaches the default registry without a second `id:` literal.

use crate::breeding::{BirthDestination, BreedingPlan};
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Player;

/// Returns the CardDefinition for E133 チャンピオンブリーダー (Champion Breeder).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E133".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        // Automatic harvest-breeding rule, resolved by the harvest engine (see
        // the file header). No CardEffect keeps the play/dispatch chain inert.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Bonus points the card pays for one breeding phase with `kept_newborns`
/// newborn animals newly kept on the owner's farm: 0/1 -> none, 2 -> 1 point,
/// 3 or more -> 2 points (the tier does not keep growing per animal).
pub fn bonus_points_for_newborns(kept_newborns: u32) -> i32 {
    match kept_newborns {
        0 | 1 => 0,
        2 => 1,
        _ => 2,
    }
}

/// Newborn animals of `plan` that stay on the owner's farm: every birth the
/// plan keeps (pasture, unfenced stable, pet slot, card holding space) and not
/// the births returned to the general supply.
pub fn kept_newborns(plan: &BreedingPlan) -> u32 {
    let kept = plan
        .births
        .iter()
        .filter(|birth| !matches!(birth.destination, BirthDestination::Discard))
        .count();
    u32::try_from(kept).unwrap_or(u32::MAX)
}

/// Awards E133's breeding-phase bonus points to `player` after `plan` has been
/// applied. A player without the card in front of them scores nothing; the
/// caller decides whether the card set even holds this definition.
pub fn award_breeding_phase_bonus(player: &mut Player, plan: &BreedingPlan) {
    if !player.played_cards.iter().any(|id| id == "E133") {
        return;
    }
    let points = bonus_points_for_newborns(kept_newborns(plan));
    player.bonus_points = player.bonus_points.saturating_add(points);
}

#[cfg(test)]
mod tests {
    use super::{
        award_breeding_phase_bonus, bonus_points_for_newborns, card_definition, kept_newborns,
    };
    use crate::breeding::{BirthChoice, BirthDestination, BreedingPlan};
    use crate::cards::{CardKind, CardSet, PostPlayDestination};
    use crate::model::{Animal, Config, Game, Pasture, Player, Tile};

    const CARD: &str = "E133";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E133.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E133.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e133_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // The harvest engine owns the printed rule, so there is no dispatch
        // effect and no printed cost/prerequisite rule either.
        assert!(definition.effects.is_empty());
    }

    #[test]
    fn e133_spec_and_contract_describe_the_same_reading() {
        // The spec is the research record: identity, no cost, no prerequisite,
        // 0 printed points, played area, and the tiered newborn-count reading.
        assert!(SPEC.contains("\"card_id\": \"E133\""));
        assert!(SPEC.contains("\"kind\": \"occupation\""));
        assert!(SPEC.contains("\"printed_points\": 0"));
        assert!(SPEC.contains("\"destination\": \"played_area\""));
        assert!(SPEC.contains("2 newborns"));
        // The contract cases are the ones the Rust tests replay: two kept
        // newborns -> 1 point, three kept newborns -> 2 points, none -> 0.
        assert!(TESTS.contains("\"E133-normal\""));
        assert!(TESTS.contains("\"newborns_kept\": 2"));
        assert!(TESTS.contains("\"points_delta\": 1"));
        assert!(TESTS.contains("\"E133-three\""));
        assert!(TESTS.contains("\"E133-not-triggered\""));
        assert!(TESTS.contains("\"points_delta\": 0"));
    }

    // ---------------- printed tiers ----------------

    #[test]
    fn e133_bonus_tiers_are_two_and_three_or_more() {
        assert_eq!(bonus_points_for_newborns(0), 0);
        assert_eq!(bonus_points_for_newborns(1), 0);
        assert_eq!(bonus_points_for_newborns(2), 1);
        assert_eq!(bonus_points_for_newborns(3), 2);
        // Four or more keeps the printed ceiling of the harvest tier, so the
        // whole game caps at 2 points per harvest (12 over six harvests).
        assert_eq!(bonus_points_for_newborns(4), 2);
    }

    fn birth(species: Animal, destination: BirthDestination) -> BirthChoice {
        BirthChoice {
            species,
            destination,
        }
    }

    fn plan(births: Vec<BirthChoice>) -> BreedingPlan {
        BreedingPlan {
            births,
            before_birth: None,
            e090_plows: 0,
        }
    }

    #[test]
    fn e133_counts_only_newborns_kept_on_the_farm() {
        let one_kept = plan(vec![
            birth(Animal::Sheep, BirthDestination::Pasture(0)),
            birth(Animal::Boar, BirthDestination::Discard),
        ]);
        assert_eq!(kept_newborns(&one_kept), 1);

        let two_kept = plan(vec![
            birth(Animal::Sheep, BirthDestination::Pasture(0)),
            birth(Animal::Boar, BirthDestination::Stable(7)),
            birth(Animal::Cattle, BirthDestination::Discard),
        ]);
        assert_eq!(kept_newborns(&two_kept), 2);

        // The pet slot and a card holding space keep the animal on the farm.
        let pet_and_card = plan(vec![
            birth(Animal::Sheep, BirthDestination::Pet),
            birth(Animal::Boar, BirthDestination::Card("E084".to_owned())),
        ]);
        assert_eq!(kept_newborns(&pet_and_card), 2);

        assert_eq!(kept_newborns(&plan(vec![])), 0);
    }

    // ---------------- engine wiring ----------------

    fn game_with_e133() -> Game {
        let defs = vec![card_definition()];
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new((CardSet { definitions: defs }).into());
        game
    }

    /// Two sheep on a 2-cell pasture (capacity 4) and two boar on another one,
    /// so the simple breeding plan places one newborn of each species.
    fn owner_with_two_bred_species(owner: &mut Player) {
        owner.played_cards.push(CARD.to_owned());
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![6, 7],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![8, 9],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        for cell in [6usize, 7] {
            owner.farm[cell].tile = Tile::Pasture { id: 0 };
        }
        for cell in [8usize, 9] {
            owner.farm[cell].tile = Tile::Pasture { id: 1 };
        }
    }

    fn run_harvest(game: &mut Game) {
        let feeding: Vec<crate::harvest::FeedingPlan> =
            vec![Default::default(), Default::default()];
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.run_harvest_from_stage(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            false,
        )
        .expect("harvest");
    }

    #[test]
    fn e133_two_newborns_score_one_bonus_point_in_a_harvest() {
        let mut game = game_with_e133();
        owner_with_two_bred_species(&mut game.public.players[0]);
        run_harvest(&mut game);
        // Both species bred and both newborns were kept -> 2 newborns = 1 point.
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 3);
        assert_eq!(game.public.players[0].bonus_points, 1);
        // The seat without the card scores nothing for its own births.
        assert_eq!(game.public.players[1].bonus_points, 0);
    }

    #[test]
    fn e133_three_newborns_score_two_bonus_points_in_a_harvest() {
        let mut game = game_with_e133();
        owner_with_two_bred_species(&mut game.public.players[0]);
        let owner = &mut game.public.players[0];
        owner.pastures.push(Pasture {
            id: 2,
            cells: vec![10, 11],
            animal: Some(Animal::Cattle),
            quantity: 2,
        });
        for cell in [10usize, 11] {
            owner.farm[cell].tile = Tile::Pasture { id: 2 };
        }
        run_harvest(&mut game);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 3);
        assert_eq!(game.public.players[0].bonus_points, 2);
    }

    #[test]
    fn e133_newborn_returned_to_supply_scores_nothing() {
        // Two sheep in unfenced stables and the pet slot already taken: the
        // birth cannot be accommodated, so nothing is newly kept on the farm.
        let mut game = game_with_e133();
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        owner.farm[6].stable = true;
        owner.farm[6].stable_animal = Some(Animal::Sheep);
        owner.farm[7].stable = true;
        owner.farm[7].stable_animal = Some(Animal::Sheep);
        owner.pet = Some(Animal::Cattle);
        run_harvest(&mut game);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(game.public.players[0].bonus_points, 0);
    }

    #[test]
    fn e133_without_the_card_scores_nothing() {
        let mut game = game_with_e133();
        owner_with_two_bred_species(&mut game.public.players[0]);
        game.public.players[0].played_cards.clear();
        run_harvest(&mut game);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[0].bonus_points, 0);
    }

    #[test]
    fn e133_award_only_reads_the_plan_it_is_given() {
        // The harvest is the only caller, right after the plan applies; the
        // helper itself adds exactly one tier payment per plan.
        let mut game = game_with_e133();
        owner_with_two_bred_species(&mut game.public.players[0]);
        let breeding = BreedingPlan::simple(&game.public.players[0]);
        award_breeding_phase_bonus(&mut game.public.players[0], &breeding);
        assert_eq!(game.public.players[0].bonus_points, 1);
        // A plan without kept newborns adds nothing to the same player.
        award_breeding_phase_bonus(&mut game.public.players[0], &plan(vec![]));
        assert_eq!(game.public.players[0].bonus_points, 1);
    }

    #[test]
    fn e133_two_harvests_award_independently() {
        // The frequency is once_per_breeding_phase, so every harvest judges
        // its own plan again: two consecutive harvests with two kept newborns
        // each pay 1 + 1 = 2, not a single one-time payment.
        let mut game = game_with_e133();
        owner_with_two_bred_species(&mut game.public.players[0]);
        run_harvest(&mut game);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[0].bonus_points, 1);
        // The 2-cell pastures (capacity 4) still hold room after the first
        // births, so the second harvest breeds again and pays again.
        run_harvest(&mut game);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 4);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 4);
        assert_eq!(game.public.players[0].bonus_points, 2);
    }

    #[test]
    fn e133_other_seat_breeding_does_not_score() {
        // Seat 0 holds the card but has no animals, so its own plan has no
        // births; seat 1 breeds two newborns but does not hold the card.
        // The award is per seat and per its own plan, so neither seat scores.
        let mut game = game_with_e133();
        game.public.players[0].played_cards.push(CARD.to_owned());
        owner_with_two_bred_species(&mut game.public.players[1]);
        game.public.players[1].played_cards.clear();
        run_harvest(&mut game);
        // Seat 1's births really happened (the plan was applied).
        assert_eq!(game.public.players[1].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.players[1].animal_count(Animal::Boar), 3);
        // ... but no seat collects E133's bonus from it.
        assert_eq!(game.public.players[0].bonus_points, 0);
        assert_eq!(game.public.players[1].bonus_points, 0);
    }
}
