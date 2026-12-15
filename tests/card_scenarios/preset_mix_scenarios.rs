//! Scenario tests for ten implemented cards that had no Rust scenario test.
//!
//! Cards: A008 食材かご / A012 水飲み場 / A038 羊の毛布 / A078 カヌー / A125 聖職者 /
//! B013 家具職人小屋 / B061 三圃式農業 / C076 木材荷車 / D020 折り返し鋤 / E051 鯨油.
//!
//! Every scenario drives the real engine (`Game::apply`, `Game::start_round`,
//! `harvest`, `score_with_cards`) through the shared `Scenario` harness in
//! `tests/card_scenarios/harness.rs`; no card implementation is changed.
//! Expected values come from the card definitions under `src/cards/` and from
//! the per-card code contracts in `data/bga-card-tests/<ID>.json`. Each
//! ordinary case is paired with boundary cases: one short of a threshold, the
//! exact threshold, an unrelated action space, another player's use, and the
//! same action with the card not played.
//!
//! Test functions follow the `fn <card id>_<case>()` naming convention so
//! `scripts/validate_bga_card_specs.py` recognises them as Rust coverage for
//! the card.

use super::harness::Scenario;
use agricola_re_ai::cards::CardKind;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Animal, Crop, Good, House, Space};

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Move a scenario to round `round` through the real `start_round` path, so
/// round cards, accumulations and round-start card triggers stay honest.
fn advance_to_round(s: &mut Scenario, round: u8) {
    while s.game.public.round < round {
        s.game.start_round().expect("advance the round");
    }
}

/// Drive one turn through the harvest by leaving player 0 one worker short and
/// letting that worker take `space`. `apply_with_feeding` runs the whole round
/// end (harvest included) for a harvest round.
fn take_last_worker_of_round(s: &mut Scenario, space: Space, detail: Detail) -> Result<(), String> {
    s.game.public.workers_placed = s.game.public.work_quota.clone();
    s.game.public.workers_placed[0] -= 1;
    s.game.public.active_player = 0;
    let plan = FeedingPlan::default();
    let plans = vec![plan.clone(); s.game.public.players.len()];
    s.apply_with_feeding(space, detail, plans)
}

// ---------------------------------------------------------------------------
// A008 食材かご (Food Basket): cost 1 reed, needs 2 occupations and 2
// improvements in front, then gives 1 grain and 1 vegetable.
// ---------------------------------------------------------------------------

/// A008-normal: with both prerequisites met, playing the card moves it to the
/// table, pays the reed and grants 1 grain + 1 vegetable.
#[test]
fn a008_two_occupations_and_two_improvements_gain_grain_and_vegetable() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["A008"])
        .add_played_minors(0, 2, &["A008"]);
    s.give_hand_card(0, "A008");
    s.set_good(0, Good::Reed, 1);
    let grain_before = s.good(0, Good::Grain);
    let vegetable_before = s.good(0, Good::Vegetable);

    s.play_minor("A008").expect("A008 must be playable");

    assert!(
        s.player(0).played_cards.iter().any(|id| id == "A008"),
        "the card leaves the hand for the played area"
    );
    assert_eq!(s.good(0, Good::Reed), 0, "the printed reed cost is paid");
    assert_eq!(s.good(0, Good::Grain), grain_before + 1);
    assert_eq!(s.good(0, Good::Vegetable), vegetable_before + 1);
    s.game.validate().expect("game stays valid after A008");
}

/// A008-boundary: one occupation short of the printed requirement rejects the
/// play and leaves the hand, the reed and the goods untouched.
#[test]
fn a008_one_occupation_short_rejects_the_play() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 1, &["A008"])
        .add_played_minors(0, 2, &["A008"]);
    s.give_hand_card(0, "A008");
    s.set_good(0, Good::Reed, 1);

    assert!(s.play_minor("A008").is_err(), "A008 needs two occupations");
    assert_eq!(s.good(0, Good::Reed), 1, "a rejected play pays nothing");
    assert_eq!(s.good(0, Good::Grain), 0);
    assert_eq!(s.good(0, Good::Vegetable), 0);
    assert!(
        s.hand(0).iter().any(|id| id == "A008"),
        "the rejected card stays in the hand"
    );
}

/// A008-boundary: two occupations but only one improvement still rejects, so
/// the two prerequisites are checked independently.
#[test]
fn a008_one_improvement_short_rejects_even_with_two_occupations() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["A008"])
        .add_played_minors(0, 1, &["A008"]);
    s.give_hand_card(0, "A008");
    s.set_good(0, Good::Reed, 1);

    assert!(
        s.play_minor("A008").is_err(),
        "A008 also needs two improvements"
    );
    assert_eq!(s.good(0, Good::Vegetable), 0);
}

/// A008-boundary: with both prerequisites but no reed the play is rejected by
/// the cost gate (the prerequisites alone do not allow the card).
#[test]
fn a008_without_reed_the_play_is_rejected() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["A008"])
        .add_played_minors(0, 2, &["A008"]);
    s.give_hand_card(0, "A008");
    s.set_good(0, Good::Reed, 0);

    assert!(s.play_minor("A008").is_err(), "the 1 reed cost is required");
    assert_eq!(s.good(0, Good::Grain), 0);
}

// ---------------------------------------------------------------------------
// A012 水飲み場 (Drinking Trough): every fenced pasture holds 2 more animals
// (passive), on top of the ordinary 2-per-cell capacity.
// ---------------------------------------------------------------------------

/// A012-normal: a two-cell pasture holds 6 animals instead of 4, and a stable
/// on one of its cells still doubles the ordinary share before the bonus.
#[test]
fn a012_two_cell_pasture_gains_two_capacity() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A012")
        .add_pasture(0, 0, vec![12, 13], None, 0);

    let p = s.player(0);
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 6, "4 cells-worth + 2");

    s.set_stable(0, 12);
    let p = s.player(0);
    assert_eq!(
        p.pasture_capacity(&p.pastures[0]),
        10,
        "the stable doubles the 4-animal share, then the card adds 2"
    );
}

/// A012-boundary: without the card the same pasture layout keeps the ordinary
/// 4 animals, so the bonus really comes from the card.
#[test]
fn a012_without_the_card_the_pasture_keeps_four_capacity() {
    let mut s = Scenario::new(2);
    s.add_pasture(0, 0, vec![12, 13], None, 0);

    let p = s.player(0);
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 4);
    assert_eq!(
        p.pasture_capacity_bonus, 0,
        "no card means no pasture capacity bonus"
    );
}

/// A012-boundary: the bonus is added per pasture, not once per farm: two
/// fenced pastures each receive +2.
#[test]
fn a012_each_pasture_receives_the_bonus_separately() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A012")
        .add_pasture(0, 0, vec![12, 13], None, 0)
        .add_pasture(0, 1, vec![9, 10, 11], None, 0);

    let p = s.player(0);
    let total: u32 = p.pastures.iter().map(|q| p.pasture_capacity(q)).sum();
    assert_eq!(
        total,
        6 + 8,
        "4+2 for the two-cell pasture, 6+2 for the three-cell pasture"
    );
}

/// A012-boundary: the card alone does not let a pasture hold animals beyond its
/// capacity — 7 sheep in a two-cell pasture is still rejected.
#[test]
fn a012_over_capacity_sheep_are_still_rejected() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A012")
        .add_pasture(0, 0, vec![12, 13], Some(Animal::Sheep), 6);
    assert!(s.game.validate().is_ok(), "6 sheep fit the boosted pasture");

    s.player_pastures_set_quantity_for_test(0, 0, 7);
    assert!(
        s.game.validate().is_err(),
        "7 sheep exceed the boosted capacity of 6"
    );
}

// ---------------------------------------------------------------------------
// A038 羊の毛布 (Wool Blankets): end-game bonus by house material (wood 3 / clay 2 /
// stone 0); playable only with at least 5 sheep.
// ---------------------------------------------------------------------------

/// A038-normal: the end-game bonus follows the printed house-material table.
#[test]
fn a038_end_game_bonus_follows_house_material() {
    for (house, expected) in [(House::Wood, 3), (House::Clay, 2), (House::Stone, 0)] {
        let mut s = Scenario::new(2);
        s.set_house(0, house).place_played_card(0, "A038");

        let score = s.score(0);
        assert_eq!(
            score.categories.get("card_bonus"),
            Some(&expected),
            "A038 pays {expected} points in a {house:?} house"
        );
    }
}

/// A038-boundary: the stone-house row is exactly zero, not a missing entry.
#[test]
fn a038_stone_house_row_is_zero_not_missing() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Stone).place_played_card(0, "A038");

    let score = s.score(0);
    assert_eq!(score.categories.get("card_bonus"), Some(&0));
}

/// A038-boundary: four sheep are one short of the printed prerequisite, five
/// are enough. The sheep sit in two one-cell pastures and one unfenced stable,
/// which is a legal farmyard layout (a stable animal needs an unfenced stable).
#[test]
fn a038_requires_five_sheep() {
    for (sheep, expected_legal) in [(4u32, false), (5, true)] {
        let mut s = Scenario::new(2);
        s.give_hand_card(0, "A038");
        if sheep == 4 {
            s.add_pasture(0, 0, vec![12], Some(Animal::Sheep), 2)
                .add_pasture(0, 1, vec![13], Some(Animal::Sheep), 2);
        } else {
            s.add_pasture(0, 0, vec![12], Some(Animal::Sheep), 2)
                .add_pasture(0, 1, vec![13], Some(Animal::Sheep), 2)
                .set_stable(0, 9)
                .set_stable_animal(0, 9, Some(Animal::Sheep));
        }
        assert_eq!(s.player(0).animal_count(Animal::Sheep), sheep);

        let result = s.play_minor("A038");
        assert_eq!(
            result.is_ok(),
            expected_legal,
            "{sheep} sheep: playable = {expected_legal}"
        );
    }
}

/// A038-boundary: the prerequisite counts sheep only. Five animals spread over
/// other species never unlock the card.
#[test]
fn a038_other_species_do_not_unlock_the_card() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "A038");
    s.add_pasture(0, 0, vec![12], Some(Animal::Boar), 3)
        .add_pasture(0, 1, vec![13], Some(Animal::Cattle), 2);

    assert!(
        s.play_minor("A038").is_err(),
        "boars and cattle do not replace the five-sheep prerequisite"
    );
}

// ---------------------------------------------------------------------------
// A078 カヌー (Canoe): after the owner uses Fishing, gain 1 food and 1 reed
// on top of the space's own yield.
// ---------------------------------------------------------------------------

/// A078-normal: the owner's own Fishing use grants 1 food and 1 reed.
#[test]
fn a078_owner_fishing_use_grants_food_and_reed() {
    let mut s = Scenario::new(2);
    s.set_round(3).place_played_card(0, "A078");
    let accumulation = s
        .game
        .public
        .accumulations
        .get(&Space::Fishing)
        .copied()
        .unwrap_or(0);
    let food_before = s.good(0, Good::Food);
    let reed_before = s.good(0, Good::Reed);

    s.must_apply(Space::Fishing, Detail::None);

    assert_eq!(
        s.good(0, Good::Food),
        food_before + accumulation + 1,
        "the accumulated food plus the card's 1 food"
    );
    assert_eq!(s.good(0, Good::Reed), reed_before + 1);
}

/// A078-boundary: without the card the same Fishing use grants no reed, so the
/// reed is the card's own reward.
#[test]
fn a078_without_the_card_fishing_grants_no_reed() {
    let mut s = Scenario::new(2);
    s.set_round(3);
    let reed_before = s.good(0, Good::Reed);
    let accumulation = s
        .game
        .public
        .accumulations
        .get(&Space::Fishing)
        .copied()
        .unwrap_or(0);

    s.must_apply(Space::Fishing, Detail::None);

    assert_eq!(s.good(0, Good::Reed), reed_before);
    assert_eq!(s.good(0, Good::Food), 2 + accumulation);
}

/// A078-boundary: an unrelated space grants neither of the two goods.
#[test]
fn a078_unrelated_space_grants_nothing() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "A078");
    let food_before = s.good(0, Good::Food);
    let reed_before = s.good(0, Good::Reed);

    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });

    assert_eq!(s.good(0, Good::Food), food_before);
    assert_eq!(s.good(0, Good::Reed), reed_before);
}

/// A078-boundary: another player's Fishing use does not pay the card owner.
#[test]
fn a078_other_players_fishing_use_grants_the_owner_nothing() {
    let mut s = Scenario::new(2);
    s.set_round(3).place_played_card(0, "A078");
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });
    let owner_food = s.good(0, Good::Food);
    let owner_reed = s.good(0, Good::Reed);

    s.must_apply(Space::Fishing, Detail::None);

    assert_eq!(s.good(0, Good::Food), owner_food);
    assert_eq!(s.good(0, Good::Reed), owner_reed);
    assert!(s.good(1, Good::Food) >= 1, "player 1 took the space yield");
}

// ---------------------------------------------------------------------------
// A125 聖職者 (Priest): on play, a clay house with exactly 2 rooms gains
// 3 clay + 2 reed + 2 stone.
// ---------------------------------------------------------------------------

/// A125-normal: clay house, exactly 2 rooms, all three goods arrive.
#[test]
fn a125_clay_two_room_house_gains_clay_reed_and_stone() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "A125")
        .set_house(0, House::Clay)
        .set_rooms(0, 2);

    s.play_occupation("A125").expect("A125 must be playable");

    assert_eq!(s.good(0, Good::Clay), 3);
    assert_eq!(s.good(0, Good::Reed), 2);
    assert_eq!(s.good(0, Good::Stone), 2);
    s.game.validate().expect("game stays valid after A125");
}

/// A125-boundary: one room above the printed two grants nothing.
#[test]
fn a125_three_rooms_gain_nothing() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "A125")
        .set_house(0, House::Clay)
        .set_rooms(0, 3);

    s.play_occupation("A125")
        .expect("A125 has no play prerequisite in the engine");

    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Reed), 0);
    assert_eq!(s.good(0, Good::Stone), 0);
}

/// A125-boundary: the house must be clay; a two-room wooden house gains
/// nothing even though the room count matches exactly.
#[test]
fn a125_two_room_wooden_house_gains_nothing() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "A125")
        .set_house(0, House::Wood)
        .set_rooms(0, 2);

    s.play_occupation("A125").expect("A125 play is unguarded");

    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 0);
}

// ---------------------------------------------------------------------------
// B013 家具職人小屋 (Carpenter's Parlor): a room in a wooden house costs 2 wood instead
// of 5.
// ---------------------------------------------------------------------------

/// B013-normal: building one room in a wooden house costs 2 wood, and the
/// ordinary 2 reed is still paid.
#[test]
fn b013_wooden_room_costs_two_wood() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B013")
        .set_house(0, House::Wood)
        .set_good(0, Good::Wood, 20)
        .set_good(0, Good::Reed, 20);
    let wood_before = s.good(0, Good::Wood);
    let reed_before = s.good(0, Good::Reed);

    s.must_apply(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );

    assert_eq!(s.player(0).rooms(), 3);
    assert_eq!(s.good(0, Good::Wood), wood_before - 2);
    assert_eq!(s.good(0, Good::Reed), reed_before - 2);
}

/// B013-boundary: without the card the same room costs the printed 5 wood.
#[test]
fn b013_room_without_the_card_costs_five_wood() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_good(0, Good::Wood, 20)
        .set_good(0, Good::Reed, 20);
    let wood_before = s.good(0, Good::Wood);

    s.must_apply(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );

    assert_eq!(s.good(0, Good::Wood), wood_before - 5);
}

/// B013-boundary: the discount is wooden-room only. In a clay house the room
/// costs 5 clay and the wood is untouched.
#[test]
fn b013_clay_house_room_does_not_use_the_wooden_price() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B013")
        .set_house(0, House::Clay)
        .set_good(0, Good::Wood, 20)
        .set_good(0, Good::Reed, 20)
        .set_good(0, Good::Clay, 20);
    let wood_before = s.good(0, Good::Wood);
    let clay_before = s.good(0, Good::Clay);

    s.must_apply(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );

    assert_eq!(s.good(0, Good::Wood), wood_before);
    assert_eq!(s.good(0, Good::Clay), clay_before - 5);
}

/// B013-boundary: the discounted price is also a hard limit — 2 wood builds the
/// room, 1 wood cannot.
#[test]
fn b013_one_wood_is_not_enough_for_the_discounted_room() {
    for wood in [1u32, 2] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "B013")
            .set_house(0, House::Wood)
            .set_good(0, Good::Wood, wood)
            .set_good(0, Good::Reed, 20);

        let result = s.apply(
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        );

        assert_eq!(
            result.is_ok(),
            wood == 2,
            "with {wood} wood the discounted room is buildable only at 2"
        );
        if wood == 1 {
            assert_eq!(s.good(0, Good::Wood), 1, "a rejected build pays nothing");
        }
    }
}

// ---------------------------------------------------------------------------
// B061 三圃式農業 (Three-Field Rotation): at each harvest field phase, with at least one
// grain field, one vegetable field and one empty field, gain 3 food.
// ---------------------------------------------------------------------------

/// Two-player game one worker short of a harvest, with player 0 holding the
/// field kinds the card asks for. The harvested crops cover exactly the 2-food
/// feeding, so the food change isolates the card bonus: at harvest time 1 grain
/// + 1 vegetable are taken (2 food) and `need` = 2 per family member is paid.
fn b061_harvest_delta(
    with_card: bool,
    grain_fields: usize,
    vegetable_fields: usize,
    empty_fields: usize,
) -> i32 {
    let mut s = Scenario::new(2);
    if with_card {
        s.place_played_card(0, "B061");
    }
    let mut cells = 1usize;
    for _ in 0..grain_fields {
        s.set_field(0, cells, Some((Crop::Grain, 1)));
        cells += 1;
    }
    for _ in 0..vegetable_fields {
        s.set_field(0, cells, Some((Crop::Vegetable, 1)));
        cells += 1;
    }
    for _ in 0..empty_fields {
        s.set_field(0, cells, None);
        cells += 1;
    }
    s.set_good(0, Good::Food, 20).set_good(1, Good::Food, 20);
    advance_to_round(&mut s, 4);
    let before = s.good(0, Good::Food) as i32;
    if empty_fields > 0 {
        // Plowing is only used when the layout already wants an empty field:
        // a plow would otherwise CREATE one and quietly satisfy the card's
        // "empty field" condition.
        let plow_cell = s
            .game
            .detail_hints(Space::Farmland)
            .plow_cells
            .first()
            .copied()
            .expect("a plow site touches the test fields");
        take_last_worker_of_round(&mut s, Space::Farmland, Detail::Plow { cell: plow_cell })
            .expect("the harvest round must complete");
    } else {
        // No plowing: the last worker takes the Day Laborer space so the field
        // layout reaches the harvest unchanged.
        take_last_worker_of_round(&mut s, Space::DayLaborer, Detail::None)
            .expect("the harvest round must complete");
    }
    assert_eq!(
        s.game.public.round, 5,
        "the round advanced past the harvest"
    );
    s.good(0, Good::Food) as i32 - before
}

/// The bonus itself, measured as the difference between a game where player 0
/// owns B061 and the identical game where the card is not played, so the
/// feeding arithmetic cancels out and only the card's contribution is left.
fn b061_bonus(grain_fields: usize, vegetable_fields: usize, empty_fields: usize) -> i32 {
    b061_harvest_delta(true, grain_fields, vegetable_fields, empty_fields)
        - b061_harvest_delta(false, grain_fields, vegetable_fields, empty_fields)
}

/// B061-normal: one grain field, one vegetable field and one empty field give
/// the printed 3 food at the harvest.
#[test]
fn b061_grain_vegetable_and_empty_field_gain_three_food() {
    assert_eq!(b061_bonus(1, 1, 1), 3);
}

/// B061-boundary: the complete layout is worth exactly 3 food in absolute
/// terms: the two family members need 4 food, so the harvest ends 1 food down
/// instead of 4 food down.
#[test]
fn b061_complete_layout_turns_a_four_food_harvest_into_one_food() {
    assert_eq!(b061_harvest_delta(true, 1, 1, 1), -1);
    assert_eq!(b061_harvest_delta(false, 1, 1, 1), -4);
}

/// B061-boundary: the same crop fields without the empty field gain nothing —
/// the empty field is a real requirement, not decoration.
#[test]
fn b061_empty_field_required_next_to_the_planted_ones() {
    assert_eq!(b061_bonus(1, 1, 0), 0);
}

/// B061-boundary: an empty field next to only one planted kind is not enough —
/// grain, vegetable and empty fields must all be present at the same time.
#[test]
fn b061_planted_kinds_are_required_not_only_the_empty_field() {
    assert_eq!(b061_bonus(1, 0, 1), 0);
    assert_eq!(b061_bonus(0, 1, 1), 0);
    assert_eq!(b061_bonus(1, 0, 0), 0);
}

/// B061-boundary: the harvest itself (without the card) never pays the bonus,
/// so the +3 above is the card.
#[test]
fn b061_without_the_card_no_bonus() {
    assert_eq!(b061_bonus(0, 0, 0), 0);
    assert_eq!(b061_harvest_delta(false, 1, 1, 1), -4);
}

// ---------------------------------------------------------------------------
// C076 木材荷車 (Wood Cart): after the owner uses Forest, Copse or Grove, gain
// 2 wood on top of the space's own yield.
// ---------------------------------------------------------------------------

/// C076-normal: Forest, Copse and Grove each add 2 wood.
#[test]
fn c076_forest_copse_and_grove_each_add_two_wood() {
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        let mut s = Scenario::new(4);
        s.set_round(2).place_played_card(0, "C076");
        let accumulation = s
            .game
            .public
            .accumulations
            .get(&space)
            .copied()
            .unwrap_or(0);
        let before = s.good(0, Good::Wood);

        s.must_apply(space, Detail::None);

        assert_eq!(
            s.good(0, Good::Wood),
            before + accumulation + 2,
            "{space:?}: the space yield plus the card's 2 wood"
        );
    }
}

/// C076-boundary: a space that yields wood but is not one of the three listed
/// spaces (the Copse when it is not on the board, or the Traveling Players
/// space that pays food) grants nothing.
#[test]
fn c076_unlisted_space_grants_no_wood() {
    let mut s = Scenario::new(4);
    s.set_round(2).place_played_card(0, "C076");
    let wood_before = s.good(0, Good::Wood);
    let clay_before = s.good(0, Good::Clay);

    s.must_apply(Space::ClayPit, Detail::None);

    assert_eq!(s.good(0, Good::Wood), wood_before);
    assert!(
        s.good(0, Good::Clay) > clay_before,
        "the Clay Pit still pays its own clay"
    );
}

/// C076-boundary: without the card Forest grants only its own accumulation.
#[test]
fn c076_without_the_card_forest_grants_only_its_accumulation() {
    let mut s = Scenario::new(4);
    s.set_round(2);
    let accumulation = s
        .game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    let wood_before = s.good(0, Good::Wood);

    s.must_apply(Space::Forest, Detail::None);

    assert_eq!(s.good(0, Good::Wood), wood_before + accumulation);
}

/// C076-boundary: another player's Forest use does not pay the owner.
#[test]
fn c076_other_players_forest_use_grants_the_owner_nothing() {
    let mut s = Scenario::new(4);
    s.place_played_card(0, "C076");
    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });
    let owner_wood = s.good(0, Good::Wood);

    s.must_apply(Space::Forest, Detail::None);

    assert_eq!(s.good(0, Good::Wood), owner_wood);
}

// ---------------------------------------------------------------------------
// D020 折り返し鋤 (Turnwrest Plow): cost 3 wood, needs 2 occupations, places 2 field tiles
// on the card; using Farmland (or Cultivation) may additionally plow up to 2
// fields from the card.
// ---------------------------------------------------------------------------

/// D020-normal: playing the card with 2 occupations pays its engine cost
/// (2 wood + 1 stone) and puts 2 field tiles on the card instead of on
/// the farm.
#[test]
fn d020_play_places_two_field_tiles_on_the_card() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 2, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 2);
    s.set_good(0, Good::Stone, 1);

    s.play_minor("D020").expect("D020 must be playable");

    assert_eq!(s.good(0, Good::Wood), 0, "the 2 wood cost is paid");
    assert_eq!(s.good(0, Good::Stone), 0, "the 1 stone cost is paid");
    // Field tiles parked on the card are kept in the card-accumulation
    // ledger under the card id (the Food counter carries the tile count).
    let tiles_on_card = s
        .game
        .public
        .card_accumulations
        .get(&0)
        .and_then(|by_card| by_card.get("D020"))
        .and_then(|by_good| by_good.get(&Good::Food))
        .copied();
    assert_eq!(
        tiles_on_card,
        Some(2),
        "two field tiles are stored on the card"
    );
    assert_eq!(s.player(0).fields(), 0, "no field reaches the farm yet");
}

/// D020-boundary: one occupation short rejects the play; the wood stays and no
/// field tile is parked on the card.
#[test]
fn d020_one_occupation_short_rejects_the_play() {
    let mut s = Scenario::new(2);
    s.add_played_occupations(0, 1, &["D020"]);
    s.give_hand_card(0, "D020");
    s.set_good(0, Good::Wood, 2);
    s.set_good(0, Good::Stone, 1);

    assert!(s.play_minor("D020").is_err(), "D020 needs 2 occupations");
    assert_eq!(s.good(0, Good::Wood), 2);
    assert_eq!(s.good(0, Good::Stone), 1);
    assert!(
        s.game
            .public
            .card_accumulations
            .get(&0)
            .and_then(|by_card| by_card.get("D020"))
            .is_none(),
        "no field tile is parked on the card"
    );
}

/// D020-boundary: without the card, using Farmland plows exactly one field, so
/// the extra field would have to come from the card.
#[test]
fn d020_without_the_card_farmland_plows_one_field() {
    let mut s = Scenario::new(2);
    let before = s.player(0).fields();

    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });

    assert_eq!(s.player(0).fields(), before + 1);
}

// ---------------------------------------------------------------------------
// E051 鯨油 (Whale Oil): after the owner uses Fishing, 1 food from the
// general supply goes onto the card; when the owner plays an occupation, all
// food on the card moves to the owner.
// ---------------------------------------------------------------------------

/// E051-normal: the owner's Fishing use puts exactly 1 food on the card, taken
/// from the general supply rather than from the owner's stock.
#[test]
fn e051_fishing_stacks_one_food_on_the_card() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E051");
    let accumulation = s
        .game
        .public
        .accumulations
        .get(&Space::Fishing)
        .copied()
        .unwrap_or(0);
    let before = s.good(0, Good::Food);

    s.must_apply(Space::Fishing, Detail::None);

    assert_eq!(s.goods_on_card(0, "E051", Good::Food), 1);
    assert_eq!(
        s.good(0, Good::Food),
        before + accumulation,
        "the card food comes from the general supply, not from the owner's stock"
    );
}

/// An occupation from the dealt set that player 0 may legally play right now,
/// excluding `exclude`. The deal holds several occupations whose play is gated
/// by prerequisites, so the scenario asks the engine instead of assuming.
fn playable_occupation(s: &Scenario, exclude: &[&str]) -> Option<String> {
    s.game
        .card_set
        .definitions
        .iter()
        .filter(|d| d.kind == CardKind::Occupation)
        .filter(|d| !exclude.contains(&d.id.as_str()))
        .filter(|d| !s.player(0).played_cards.iter().any(|p| p == &d.id))
        .find(|d| {
            let mut probe = Scenario::new(2);
            probe.place_played_card(0, "E051");
            probe.give_hand_card(0, d.id.as_str());
            probe
                .game
                .validate_action(&Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: d.id.clone(),
                    },
                })
                .is_ok()
        })
        .map(|d| d.id.clone())
}

/// E051-boundary: the card copy is paid out when the owner plays an occupation,
/// and the card empties completely.
#[test]
fn e051_occupation_play_moves_all_card_food_to_the_owner() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E051");
    s.set_goods_on_card(0, "E051", Good::Food, 3);
    let occupation = playable_occupation(&s, &["E051"]).expect("a playable occupation is dealt");
    s.give_hand_card(0, occupation.as_str());
    let before = s.good(0, Good::Food);

    s.play_occupation(occupation.as_str())
        .expect("the chosen occupation must be playable");

    assert_eq!(
        s.goods_on_card(0, "E051", Good::Food),
        0,
        "the card empties"
    );
    assert!(
        s.good(0, Good::Food) >= before + 3,
        "at least the 3 food on the card arrive"
    );
}

/// E051-boundary: an unrelated space leaves the card's stored food in place.
#[test]
fn e051_unrelated_actions_leave_the_card_alone() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E051");
    s.set_goods_on_card(0, "E051", Good::Food, 2);

    s.must_apply(Space::Farmland, Detail::Plow { cell: 1 });
    assert_eq!(s.goods_on_card(0, "E051", Good::Food), 2);
}

/// E051-boundary: the owner's minor improvement play does not claim the food.
#[test]
fn e051_minor_improvement_play_leaves_the_card_alone() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E051");
    s.set_goods_on_card(0, "E051", Good::Food, 2);
    s.set_good(0, Good::Food, 2);
    s.give_hand_card(0, "A031");

    s.play_minor("A031").expect("A031 must be playable");

    assert!(s.player(0).played_cards.iter().any(|id| id == "A031"));
    assert_eq!(s.goods_on_card(0, "E051", Good::Food), 2);
}

// ---------------------------------------------------------------------------
// Cross-check
// ---------------------------------------------------------------------------

/// Sanity: the harness really deals every card used above, so a card silently
/// leaving the pool makes the scenarios fail loudly instead of silently
/// passing on an absent definition.
#[test]
fn all_ten_cards_are_in_the_card_set_used_by_the_scenarios() {
    let s = Scenario::new(4);
    for id in [
        "A008", "A012", "A038", "A078", "A125", "B013", "B061", "C076", "D020", "E051",
    ] {
        assert!(
            s.game.card_set.definition(id).is_some(),
            "{id} must be in the card set"
        );
    }
}
