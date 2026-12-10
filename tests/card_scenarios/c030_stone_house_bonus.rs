//! C030 木骨の屋敷 (Half-Timbered House) and D034 豪華な宿泊所 (Luxurious Hostel)
//! stone-house bonus exclusivity scenario tests.

use super::harness::Scenario;
use agricola_re_ai::model::{Good, House};

#[test]
fn c030_plays_for_printed_cost_and_scores_each_stone_room() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 1)
        .set_good(0, Good::Clay, 1)
        .set_good(0, Good::Stone, 2)
        .set_good(0, Good::Reed, 1)
        .give_hand_card(0, "C030");

    s.play_minor("C030").expect("C030 pays its printed cost");
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 0);
    assert_eq!(s.good(0, Good::Reed), 0);

    s.set_house(0, House::Stone).set_rooms(0, 5);
    assert_eq!(s.score(0).categories.get("card_bonus"), Some(&5));
}

#[test]
fn c030_scores_zero_without_a_stone_house() {
    for house in [House::Wood, House::Clay] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "C030")
            .set_house(0, house)
            .set_rooms(0, 5);
        assert_eq!(
            s.score(0).categories.get("card_bonus"),
            Some(&0),
            "{house:?} rooms are not stone rooms"
        );
    }

    let mut stone = Scenario::new(2);
    stone
        .place_played_card(0, "C030")
        .set_house(0, House::Stone)
        .set_rooms(0, 2);
    assert_eq!(stone.score(0).categories.get("card_bonus"), Some(&2));
}

#[test]
fn c030_d034_highest_bonus_wins_regardless_of_play_order() {
    for (rooms, expected) in [(3, 4), (4, 4), (5, 5)] {
        for order in [["C030", "D034"], ["D034", "C030"]] {
            let mut s = Scenario::new(2);
            s.set_house(0, House::Stone)
                .set_rooms(0, rooms)
                .set_family(0, 2);
            for card in order {
                s.place_played_card(0, card);
            }
            assert_eq!(
                s.score(0).categories.get("card_bonus"),
                Some(&expected),
                "rooms={rooms}, play order={order:?}: only one highest stone-house bonus pays"
            );
        }
    }
}

#[test]
fn c030_d034_zero_candidate_does_not_suppress_the_other_card() {
    // Two stone rooms do not exceed two family members, so D034's candidate is
    // zero. It must not consume the exclusive group and erase C030's 2 points.
    for order in [["C030", "D034"], ["D034", "C030"]] {
        let mut s = Scenario::new(2);
        s.set_house(0, House::Stone)
            .set_rooms(0, 2)
            .set_family(0, 2);
        for card in order {
            s.place_played_card(0, card);
        }
        assert_eq!(
            s.score(0).categories.get("card_bonus"),
            Some(&2),
            "play order={order:?}: a zero candidate cannot suppress a positive one"
        );
    }
}

#[test]
fn c030_d034_exclusive_group_does_not_suppress_unrelated_bonuses() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Stone)
        .set_rooms(0, 15)
        .set_family(0, 2)
        .place_played_card(0, "C030")
        .place_played_card(0, "D034")
        .place_played_card(0, "E034");

    // C030=15 and D034=4 compete, so only C030's 15 counts. E034 is outside
    // the stone-house group and adds 2 because all 15 farmyard spaces are used.
    assert_eq!(s.score(0).categories.get("card_bonus"), Some(&17));
}
