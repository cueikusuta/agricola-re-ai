//! Implementation tests for the 8 cards that grant an action ON PLAY
//! (t_92f9a414 Phase 3; contract checklist in
//! `tests/play_grants_action_8cards.rs`, which stays untouched).
//!
//! Cards: A013 改築事業所 / A027 窯置き場 / B001 裕福な生活 / B088 成功者 /
//! C016 畑の柵 / C095 カゴ編み / E094 預言者 / E097 受益者.
//!
//! Engine contract exercised here (see the `OnPlayRenovate`-family enum-tail
//! chapter comment in `src/cards/mod.rs`):
//! - the granted action runs immediately inside the play's Before chain,
//!   AFTER the card's resource gains (gained resources may pay the granted
//!   action's cost);
//! - an optional granted action that cannot execute or be paid degrades to a
//!   no-op — the play itself never fails and no partial state change remains;
//! - normal-cost renovations run the existing discounted cost path
//!   (rooms × target material + reed 1, C013/D081 discounts honoured) and a
//!   card-caused renovation still drives the ClayConstruction After scan;
//! - A027/C095 take the improvement from the public market at the card's own
//!   price (not `Improvement::cost()`).
//!
//! Deterministic policies (recorded in the PR): the granted renovation is
//! taken whenever possible, the granted fences enclose the first legal
//! single-cell region in farm order, and E097's extra plays choose the
//! ID-sorted-first playable card of the requested kind (the B003 Moonshine
//! policy).

use super::harness::Scenario;
use agricola_re_ai::model::{Good, House, Improvement};

// -----------------------------------------------------------------
// A013 改築事業所 (Renovation Company)
// -----------------------------------------------------------------

/// A013-normal (data/bga-card-tests/A013.json): play A013, renovate →
/// clay +3, house becomes clay, building resources spent 0 (even the
/// reed roof fee is waived). The play cost is the printed 4 wood.
#[test]
fn a013_normal_gain_then_free_renovation() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 2)
        .set_good(0, Good::Wood, 4)
        .set_good(0, Good::Clay, 0)
        .set_good(0, Good::Reed, 0)
        .give_hand_card(0, "A013");
    s.play_minor("A013").expect("A013 play succeeds");
    assert_eq!(s.good(0, Good::Clay), 3, "A013: gain 3 clay");
    assert_eq!(s.player(0).house, House::Clay, "A013: free renovation ran");
    assert_eq!(s.good(0, Good::Reed), 0, "A013: reed roof fee waived too");
    assert_eq!(s.good(0, Good::Wood), 0, "A013: printed 4-wood play cost");
}

/// A013-no-renovate (decline): the printed renovation is OPTIONAL. A013's
/// own prerequisites (wood house + exactly 2 rooms) always admit a
/// renovation target, so the engine's decline shape is unreachable through
/// a legal A013 play; the same free-renovation handler's no-target no-op is
/// exercised through B088 on a STONE house (2 rooms → the room condition
/// holds, no renovation target → the optional renovation is not taken, the
/// granted fences half still runs, and the play never fails).
#[test]
fn free_renovation_without_target_degrades_to_noop_b088() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Stone)
        .set_room_cells(0, &[0, 5])
        .add_pasture(0, 0, vec![2], None, 0)
        .set_good(0, Good::Wood, 4)
        .set_good(0, Good::Reed, 0)
        .set_good(0, Good::Clay, 0)
        .give_hand_card(0, "B088");
    s.play_occupation("B088").expect("B088 play succeeds");
    assert_eq!(
        s.player(0).house,
        House::Stone,
        "no renovation target: the optional renovation is not taken"
    );
    assert_eq!(s.player(0).fences.len(), 7, "the fences half still ran");
    assert_eq!(s.good(0, Good::Wood), 1, "3 new segments, normal cost");
}

/// A013 prerequisites (spec: house_is wood + room_count 2) gate the PLAY:
/// a clay house or a 3-room wooden house cannot play A013.
#[test]
fn a013_prerequisites_gate_the_play() {
    // Clay house with exactly 2 rooms: house_is(wood) fails.
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Clay)
            .set_rooms(0, 2)
            .set_good(0, Good::Wood, 4)
            .give_hand_card(0, "A013");
        assert!(
            s.play_minor("A013").is_err(),
            "clay house must not admit A013"
        );
    }
    // Wooden house with 3 rooms: room_count(2) fails.
    {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Wood)
            .set_rooms(0, 3)
            .set_good(0, Good::Wood, 4)
            .give_hand_card(0, "A013");
        assert!(s.play_minor("A013").is_err(), "3 rooms must not admit A013");
    }
    // Wood house, exactly 2 rooms: playable (covered by a013_normal).
}

// -----------------------------------------------------------------
// A027 窯置き場 (Oven Site)
// -----------------------------------------------------------------

/// A027-normal (data/bga-card-tests/A027.json): with a fireplace AND a
/// cooking hearth in front, playing A027 gains 2 wood and builds the
/// Clay Oven for 1 clay + 1 stone (the card's own price — the printed
/// Clay Oven cost clay 3 + stone 1 is NOT charged).
#[test]
fn a027_normal_builds_clay_oven_at_card_price() {
    let mut s = Scenario::new(2);
    s.add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::Hearth4)
        .set_good(0, Good::Clay, 1)
        .set_good(0, Good::Stone, 1)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "A027");
    s.play_minor("A027").expect("A027 play succeeds");
    assert_eq!(
        s.good(0, Good::Wood),
        2,
        "A027: gain 2 wood first (order 0)"
    );
    assert_eq!(s.good(0, Good::Clay), 0, "A027: card price 1 clay");
    assert_eq!(s.good(0, Good::Stone), 0, "A027: card price 1 stone");
    assert!(
        s.player(0).improvements.contains(&Improvement::ClayOven),
        "A027: clay oven built"
    );
    assert!(
        !s.game
            .public
            .improvement_market
            .contains(&Improvement::ClayOven),
        "A027: the oven left the public market"
    );
}

/// A027: the market has no Clay Oven → the second listed option (Stone
/// Oven) is built at the same card price.
#[test]
fn a027_builds_second_option_when_first_is_gone() {
    let mut s = Scenario::new(2);
    s.add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::Hearth4);
    s.game
        .public
        .improvement_market
        .retain(|&i| i != Improvement::ClayOven);
    s.set_good(0, Good::Clay, 1)
        .set_good(0, Good::Stone, 1)
        .give_hand_card(0, "A027");
    s.play_minor("A027").expect("A027 play succeeds");
    assert!(
        s.player(0).improvements.contains(&Improvement::StoneOven),
        "A027: stone oven built when the clay oven is unavailable"
    );
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 0);
}

/// A027-declined: nothing affordable → the optional build is declined,
/// the wood gain still lands, and the play succeeds.
#[test]
fn a027_declined_build_still_gains_wood() {
    let mut s = Scenario::new(2);
    s.add_major(0, Improvement::Fireplace2)
        .add_major(0, Improvement::Hearth4)
        .set_good(0, Good::Clay, 0)
        .set_good(0, Good::Stone, 0)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "A027");
    s.play_minor("A027").expect("A027 play succeeds");
    assert_eq!(s.good(0, Good::Wood), 2, "A027: gain 2 wood");
    assert!(
        !s.player(0)
            .improvements
            .iter()
            .any(|i| matches!(i, Improvement::ClayOven | Improvement::StoneOven)),
        "A027: no oven built without 1 clay + 1 stone"
    );
}

/// A027 prerequisites (spec: has_improvement fireplace AND
/// has_improvement cooking_hearth): only one of the two is not enough.
#[test]
fn a027_prerequisites_require_both_fireplace_and_hearth() {
    let fireplace_only = {
        let mut s = Scenario::new(2);
        s.add_major(0, Improvement::Fireplace2)
            .set_good(0, Good::Clay, 1)
            .set_good(0, Good::Stone, 1)
            .give_hand_card(0, "A027");
        s.play_minor("A027").is_err()
    };
    let hearth_only = {
        let mut s = Scenario::new(2);
        s.add_major(0, Improvement::Hearth4)
            .set_good(0, Good::Clay, 1)
            .set_good(0, Good::Stone, 1)
            .give_hand_card(0, "A027");
        s.play_minor("A027").is_err()
    };
    assert!(fireplace_only, "fireplace alone must not admit A027");
    assert!(hearth_only, "cooking hearth alone must not admit A027");
}

// -----------------------------------------------------------------
// B001 裕福な生活 (Upscale Lifestyle)
// -----------------------------------------------------------------

/// B001-normal (data/bga-card-tests/B001.json): gain 5 clay, then one
/// Renovation action AT THE NORMAL COST — the gained clay pays it
/// (order 0 before order 1). 2 rooms → clay 2 + reed 1. The card then
/// passes to the left neighbour's hand.
#[test]
fn b001_normal_gained_clay_pays_the_renovation() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 2)
        .set_good(0, Good::Wood, 3)
        .set_good(0, Good::Clay, 0)
        .set_good(0, Good::Reed, 1)
        .give_hand_card(0, "B001");
    s.play_minor("B001").expect("B001 play succeeds");
    // 0 + 5 gained - 2 renovation clay = 3.
    assert_eq!(s.good(0, Good::Clay), 3, "B001: 5 gained, 2 paid for clay");
    assert_eq!(s.good(0, Good::Reed), 0, "B001: reed roof fee paid");
    assert_eq!(s.player(0).house, House::Clay, "B001: renovation ran");
    assert!(
        !s.player(0).played_cards.iter().any(|c| c == "B001"),
        "B001 leaves the played area"
    );
    assert!(
        s.hand(1).contains(&"B001".to_string()),
        "B001 passes to the left neighbour's hand"
    );
}

/// B001 with an unpayable renovation (no reed): the mandatory granted
/// action degrades to a no-op, the clay gain stays, the play succeeds.
#[test]
fn b001_unpayable_renovation_is_a_noop() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 2)
        .set_good(0, Good::Wood, 3)
        .set_good(0, Good::Clay, 0)
        .set_good(0, Good::Reed, 0)
        .give_hand_card(0, "B001");
    s.play_minor("B001").expect("B001 play succeeds");
    assert_eq!(s.good(0, Good::Clay), 5, "B001: clay gain still lands");
    assert_eq!(
        s.player(0).house,
        House::Wood,
        "B001: unpayable renovation did not partially pay"
    );
    assert!(
        s.hand(1).contains(&"B001".to_string()),
        "B001 still passes left when its granted action was declined"
    );
}

// -----------------------------------------------------------------
// B088 成功者 (Established Person)
// -----------------------------------------------------------------

/// B088-normal (data/bga-card-tests/B088.json): wood house with exactly
/// 2 rooms → free renovation (building resources spent 0, reed 0) and
/// the granted Build Fences action. With a fenced pasture and wood in
/// stock the fences action encloses the first legal single-cell region
/// (farm order), extending the 1-cell pasture [2] with cell [1]:
/// 3 new segments for 3 wood.
#[test]
fn b088_normal_free_renovation_then_fences() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_room_cells(0, &[0, 5])
        .add_pasture(0, 0, vec![2], None, 0)
        .set_good(0, Good::Wood, 4)
        .set_good(0, Good::Reed, 0)
        .give_hand_card(0, "B088");
    s.play_occupation("B088").expect("B088 play succeeds");
    assert_eq!(s.player(0).house, House::Clay, "B088: free renovation ran");
    assert_eq!(s.good(0, Good::Reed), 0, "B088: reed roof fee waived too");
    assert_eq!(
        s.player(0).fences.len(),
        7,
        "B088: pasture [2] + [1] fenced"
    );
    assert_eq!(s.good(0, Good::Wood), 1, "B088: 3 new segments, 3 wood");
    assert!(
        s.player(0).pastures.iter().any(|p| p.cells.contains(&1)),
        "B088: the granted action enclosed cell 1"
    );
}

/// B088 with no wood: the optional fences action cannot be paid and
/// degrades to a no-op while the free renovation still runs
/// (「build_fences_granted」 but unexecuted shape of the contract table).
#[test]
fn b088_unpayable_fences_do_not_block_the_renovation() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_room_cells(0, &[0, 5])
        .add_pasture(0, 0, vec![2], None, 0)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "B088");
    s.play_occupation("B088").expect("B088 play succeeds");
    assert_eq!(s.player(0).house, House::Clay, "B088: renovation is free");
    assert_eq!(
        s.player(0).fences.len(),
        4,
        "B088: no fences built without wood"
    );
    assert_eq!(s.good(0, Good::Wood), 0);
}

/// B088-not-triggered: 3 rooms → the room_count condition fails, neither
/// half fires (house stays wood, no fences).
#[test]
fn b088_not_triggered_at_three_rooms() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 3)
        .add_pasture(0, 0, vec![3], None, 0)
        .set_good(0, Good::Wood, 4)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Clay, 2)
        .give_hand_card(0, "B088");
    s.play_occupation("B088").expect("B088 play succeeds");
    assert_eq!(
        s.player(0).house,
        House::Wood,
        "B088: no renovation at 3 rooms"
    );
    assert_eq!(s.good(0, Good::Clay), 2, "B088: nothing paid");
    assert_eq!(s.player(0).fences.len(), 4, "B088: no fences granted");
}

// -----------------------------------------------------------------
// C016 畑の柵 (Field Fences)
// -----------------------------------------------------------------

/// C016 (data/bga-card-tests/C016.json) with the deterministic pasture
/// extension [2]+[1]: one of the 3 new segments borders a field tile
/// (cell 6 below cell 1), so it is free — 2 wood instead of 3.
#[test]
fn c016_field_adjacent_segment_is_free() {
    let mut s = Scenario::new(2);
    s.add_pasture(0, 0, vec![2], None, 0)
        .set_field(0, 6, None)
        .set_good(0, Good::Wood, 4)
        .set_good(0, Good::Food, 2)
        .give_hand_card(0, "C016");
    s.play_minor("C016").expect("C016 play succeeds");
    assert_eq!(s.good(0, Good::Food), 0, "C016: printed 2-food play cost");
    assert_eq!(s.player(0).fences.len(), 7, "C016: pasture [2] + [1]");
    assert_eq!(
        s.good(0, Good::Wood),
        2,
        "C016: 3 new segments, the field-adjacent one is free"
    );
}

/// C016-zero-adjacent: no field next to the new segments → the full
/// normal wood price (3 segments, 3 wood).
#[test]
fn c016_zero_adjacent_segments_cost_full_wood() {
    let mut s = Scenario::new(2);
    s.add_pasture(0, 0, vec![2], None, 0)
        .set_good(0, Good::Wood, 4)
        .set_good(0, Good::Food, 2)
        .give_hand_card(0, "C016");
    s.play_minor("C016").expect("C016 play succeeds");
    assert_eq!(s.player(0).fences.len(), 7, "C016: pasture [2] + [1]");
    assert_eq!(
        s.good(0, Good::Wood),
        1,
        "C016: 3 new segments, none field-adjacent, 3 wood"
    );
}

/// C016-cost (declined shape): with no affordable fence region the
/// optional action does nothing — only the printed 2-food play cost is
/// charged and the play still succeeds.
#[test]
fn c016_play_cost_only_when_no_fences_possible() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 2)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "C016");
    s.play_minor("C016").expect("C016 play succeeds");
    assert_eq!(s.good(0, Good::Food), 0, "C016: play cost 2 food");
    assert_eq!(
        s.player(0).fences.len(),
        0,
        "C016: no pasture → the optional fence action is not taken"
    );
}

// -----------------------------------------------------------------
// C095 カゴ編み (Basket Weaver)
// -----------------------------------------------------------------

/// C095-normal (data/bga-card-tests/C095.json): 1 stone + 1 reed → the
/// Basketmaker's Workshop is built from the public market at the card's
/// own price (printed Basketry cost reed 2 + stone 2 is NOT charged).
#[test]
fn c095_normal_builds_basketmakers_workshop() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Stone, 1)
        .set_good(0, Good::Reed, 1)
        .give_hand_card(0, "C095");
    s.play_occupation("C095").expect("C095 play succeeds");
    assert_eq!(s.good(0, Good::Stone), 0, "C095: card price 1 stone");
    assert_eq!(s.good(0, Good::Reed), 0, "C095: card price 1 reed");
    assert!(
        s.player(0).improvements.contains(&Improvement::Basketry),
        "C095: basketmaker's workshop built"
    );
    assert!(
        !s.game
            .public
            .improvement_market
            .contains(&Improvement::Basketry),
        "C095: the workshop left the public market"
    );
}

/// C095-not-triggered: without the stone the mandatory build degrades to
/// a no-op — the play succeeds and nothing is paid.
#[test]
fn c095_missing_stone_is_a_noop() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Stone, 0)
        .set_good(0, Good::Reed, 1)
        .give_hand_card(0, "C095");
    s.play_occupation("C095").expect("C095 play succeeds");
    assert_eq!(s.good(0, Good::Reed), 1, "C095: nothing paid");
    assert!(
        !s.player(0).improvements.contains(&Improvement::Basketry),
        "C095: no workshop without the stone"
    );
    assert!(
        s.player(0).played_cards.iter().any(|c| c == "C095"),
        "C095: the play itself still succeeded"
    );
}

// -----------------------------------------------------------------
// E094 預言者 (Prophet)
// -----------------------------------------------------------------

/// E094-renovate-only (data/bga-card-tests/E094.json): wood house with
/// 3 rooms → the mandatory renovation at the normal cost (clay 3 +
/// reed 1), the optional fences stay unbuilt without a pasture.
#[test]
fn e094_renovate_only_at_normal_cost() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 3)
        .set_good(0, Good::Clay, 3)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "E094");
    s.play_occupation("E094").expect("E094 play succeeds");
    assert_eq!(s.player(0).house, House::Clay, "E094: mandatory renovation");
    assert_eq!(s.good(0, Good::Clay), 0, "E094: 3 clay paid");
    assert_eq!(s.good(0, Good::Reed), 0, "E094: reed paid");
    assert_eq!(
        s.player(0).fences.len(),
        0,
        "E094: no fences without a site"
    );
}

/// E094-both: renovation AND the optional fences (pasture [2] extended
/// with cell [1]: 3 new segments, 3 wood).
#[test]
fn e094_renovation_then_fences() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_room_cells(0, &[0, 5, 1])
        .add_pasture(0, 0, vec![2], None, 0)
        .set_good(0, Good::Clay, 3)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Wood, 5)
        .give_hand_card(0, "E094");
    s.play_occupation("E094").expect("E094 play succeeds");
    assert_eq!(s.player(0).house, House::Clay);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Reed), 0);
    assert_eq!(
        s.player(0).fences.len(),
        7,
        "E094: fences built after renovating"
    );
    assert_eq!(
        s.good(0, Good::Wood),
        2,
        "E094: 3 fence segments, normal cost"
    );
}

/// E094 with an unpayable mandatory renovation: no-op (no partial
/// payment), the play succeeds, the optional fences still run.
#[test]
fn e094_unpayable_renovation_does_not_fail_the_play() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 3)
        .add_pasture(0, 0, vec![2], None, 0)
        .set_good(0, Good::Clay, 0)
        .set_good(0, Good::Reed, 0)
        .set_good(0, Good::Wood, 4)
        .give_hand_card(0, "E094");
    s.play_occupation("E094").expect("E094 play succeeds");
    assert_eq!(
        s.player(0).house,
        House::Wood,
        "E094: unpayable renovation is a no-op"
    );
    assert_eq!(s.player(0).fences.len(), 7, "E094: fences half still ran");
    assert_eq!(s.good(0, Good::Wood), 1);
}

/// A card-caused renovation drives the ClayConstruction After scan like
/// an ordinary one: D081 屋根梯子 (Roof Ladder, played earlier) gains its
/// 1 stone when E094's granted action renovates.
#[test]
fn e094_card_cause_renovation_fires_clay_construction_scan() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Wood)
        .set_rooms(0, 3)
        .set_good(0, Good::Clay, 3)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 0)
        .place_played_card(0, "D081")
        .give_hand_card(0, "E094");
    s.play_occupation("E094").expect("E094 play succeeds");
    assert_eq!(s.player(0).house, House::Clay);
    assert_eq!(
        s.good(0, Good::Stone),
        1,
        "D081: the card-caused renovation still grants its stone"
    );
}

// -----------------------------------------------------------------
// E097 受益者 (Beneficiary)
// -----------------------------------------------------------------

/// E097-both: played as the 3rd occupation → half (a) plays one more
/// occupation from hand for 1 food AND half (b) plays one minor
/// improvement at its normal cost. Both halves are independent, and the
/// gate is evaluated once on the after-play snapshot (which includes
/// E097 itself), so (a)'s own play cannot invalidate (b).
#[test]
fn e097_third_occupation_plays_both_halves() {
    let mut s = Scenario::new(2);
    clear_hand(&mut s, 0);
    s.add_played_occupations(0, 2, &["E097", "E094", "A099", "C095"])
        .set_good(0, Good::Food, 5)
        .give_hand_card(0, "E097")
        .give_hand_card(0, "A099")
        .give_hand_card(0, "C016");
    s.play_occupation("E097").expect("E097 play succeeds");
    let played = s.player(0).played_cards.clone();
    // Lessons fee for the 3rd occupation: 1 food. Half (a): 1 food.
    // Half (b): C016's printed 2-food cost.
    assert_eq!(
        s.good(0, Good::Food),
        1,
        "E097: fee 1 + occupation 1 + minor 2"
    );
    assert!(played.contains(&"E097".to_string()));
    assert!(
        played.contains(&"A099".to_string()),
        "E097 half (a): the hand occupation was played for 1 food"
    );
    assert!(
        played.contains(&"C016".to_string()),
        "E097 half (b): the hand minor was played at its normal cost"
    );
}

/// E097-not-3rd: played as the 2nd occupation → the occupation-count
/// condition fails, neither half fires (the extra cards stay in hand).
#[test]
fn e097_not_third_occupation_fires_nothing() {
    let mut s = Scenario::new(2);
    clear_hand(&mut s, 0);
    s.add_played_occupations(0, 1, &["E097", "E094", "A099", "C095"])
        .set_good(0, Good::Food, 5)
        .give_hand_card(0, "E097")
        .give_hand_card(0, "A099")
        .give_hand_card(0, "C016");
    s.play_occupation("E097").expect("E097 play succeeds");
    assert_eq!(
        s.good(0, Good::Food),
        4,
        "E097: only the Lessons fee for the 2nd occupation"
    );
    assert!(s.hand(0).contains(&"A099".to_string()));
    assert!(s.hand(0).contains(&"C016".to_string()));
    let played = s.player(0).played_cards.clone();
    assert!(!played.contains(&"A099".to_string()));
    assert!(!played.contains(&"C016".to_string()));
}

/// E097 half independence: when the hand holds no occupation but an
/// affordable minor, only half (b) runs — and vice versa.
#[test]
fn e097_halves_are_independent() {
    // Minor only: half (b) runs, half (a) declines.
    {
        let mut s = Scenario::new(2);
        clear_hand(&mut s, 0);
        s.add_played_occupations(0, 2, &["E097", "E094", "A099", "C095"])
            .set_good(0, Good::Food, 5)
            .give_hand_card(0, "E097")
            .give_hand_card(0, "C016");
        s.play_occupation("E097").expect("E097 play succeeds");
        let played = s.player(0).played_cards.clone();
        assert_eq!(
            s.good(0, Good::Food),
            5 - 1 - 2,
            "E097: lessons fee + C016's own 2-food cost only"
        );
        assert!(played.contains(&"C016".to_string()));
    }
    // Occupation only: half (a) runs, half (b) declines.
    {
        let mut s = Scenario::new(2);
        clear_hand(&mut s, 0);
        s.add_played_occupations(0, 2, &["E097", "E094", "A099", "C095"])
            .set_good(0, Good::Food, 3)
            .give_hand_card(0, "E097")
            .give_hand_card(0, "A099");
        s.play_occupation("E097").expect("E097 play succeeds");
        let played = s.player(0).played_cards.clone();
        assert_eq!(
            s.good(0, Good::Food),
            3 - 1 - 1,
            "E097: lessons fee + half (a)'s 1 food"
        );
        assert!(played.contains(&"A099".to_string()));
    }
}

/// Move the whole dealt hand back to `undealt` so a test can set up an exact
/// hand (E097's extra plays read the hand deterministically).
fn clear_hand(s: &mut Scenario, player: usize) {
    while let Some(id) = s.game.cards.hands[player].pop() {
        s.game.cards.undealt.push(id);
    }
}
