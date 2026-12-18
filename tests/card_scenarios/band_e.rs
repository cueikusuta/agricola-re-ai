//! Bonus-point and play-legality contracts in data/bga-card-tests/{E098,E101}.json.

use super::harness::Scenario;
use agricola_re_ai::cards::{self, CardKind};
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, Improvement, Space};

/// Compare the chooser's projection (before the new occupation is in play)
/// with actual Lessons dispatch and the final scoring breakdown.
fn check_bonus(s: &mut Scenario, card: &str, fee: u32, expected: i32) {
    s.give_hand_card(0, card);
    let before = s.score(0);
    let mut projected = s.player(0).clone();
    let mut hand = s.hand(0).to_vec();
    cards::play(
        &s.game.card_set,
        &mut hand,
        &mut projected,
        card,
        CardKind::Occupation,
        s.game.public.round,
        fee,
    )
    .unwrap();
    s.play_occupation(card).unwrap();
    let after = s.score(0);
    assert_eq!(projected.bonus_points, expected);
    assert_eq!(s.player(0).bonus_points, projected.bonus_points);
    assert_eq!(after.categories["bonus_points"], expected);
    assert_eq!(after.total - before.total, expected);
}

#[test]
fn e098_first_occupation_counts_only_owned_improvements() {
    let majors = [
        Improvement::Fireplace2,
        Improvement::ClayOven,
        Improvement::Joinery,
    ];
    // First, not first, mixed major/minor ownership, and the empty boundary.
    for (prior, count, expected) in [(false, 2, 2), (true, 3, 0), (false, 4, 4), (false, 0, 0)] {
        let mut s = Scenario::new(2);
        s.add_major(1, Improvement::Well);
        if prior {
            s.place_played_card(0, "D100").set_good(0, Good::Food, 2);
        }
        if count > 0 {
            s.place_played_card(0, "B062");
            for &major in &majors[..count - 1] {
                s.add_major(0, major);
            }
        }
        check_bonus(&mut s, "E098", u32::from(prior), expected);
    }
}

#[test]
fn e098_later_improvement_is_not_retroactive() {
    let mut s = Scenario::new(2);
    s.add_major(0, Improvement::Well)
        .give_hand_card(0, "B062")
        .set_good(0, Good::Wood, 1);
    check_bonus(&mut s, "E098", 0, 1);
    s.must_apply(Space::Forest, Detail::None);
    s.play_minor("B062").unwrap();
    assert_eq!(s.good(0, Good::Wood), 0);
    assert_eq!(s.score(0).categories["bonus_points"], 1);
}

#[test]
fn e101_unstarted_stages_change_after_the_harvest() {
    for (round, expected) in [(1, 5), (4, 5), (5, 4), (8, 3), (14, 0)] {
        let mut s = Scenario::new(2);
        s.set_round(round);
        check_bonus(&mut s, "E101", 0, expected);
    }
}

#[test]
fn e101_blocks_lessons_but_allows_a_minor_improvement() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E101")
        .give_hand_card(0, "A085")
        .give_hand_card(0, "B062")
        .set_good(0, Good::Food, 2)
        .set_good(0, Good::Wood, 1);
    let set = &s.game.card_set;
    assert!(!cards::can_play(
        set,
        set.definition("A085").unwrap(),
        s.player(0),
        s.game.public.round,
        1,
    ));
    let before = s.game.save_json().unwrap();
    assert!(s.play_occupation("A085").is_err());
    assert_eq!(s.game.save_json().unwrap(), before);
    s.play_minor("B062").unwrap();
    assert!(s.player(0).played_cards.iter().any(|id| id == "B062"));
    assert_eq!(s.good(0, Good::Wood), 0);
}

#[test]
fn e101_blocks_moonshine_occupation_even_with_food_available() {
    // The same draw is affordable with a different first occupation.
    for (prior, forbidden) in [("D100", false), ("E101", true)] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, prior)
            .give_hand_card(0, "A085")
            .give_hand_card(0, "B003")
            .set_good(0, Good::Food, 5);
        // Test E101 against the same single-card draw, not a particular random seed.
        let hand = std::mem::take(&mut s.game.cards.hands[0]);
        for card in hand {
            if matches!(card.as_str(), "A085" | "B003") {
                s.game.cards.hands[0].push(card);
            } else {
                s.game.cards.undealt.push(card);
            }
        }
        s.play_minor("B003").unwrap();
        assert_eq!(s.good(0, Good::Food), if forbidden { 5 } else { 3 });
        assert_eq!(
            s.player(0).played_cards.iter().any(|id| id == "A085"),
            !forbidden
        );
        assert_eq!(s.hand(1).iter().any(|id| id == "A085"), forbidden);
        assert!(s.hand(1).iter().any(|id| id == "B003"));
    }
}
