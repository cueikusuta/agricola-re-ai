//! A110 Roughcaster and B121 Geologist scenario tests.
//!
//! The scenarios exercise the implemented card effects through `Game::apply`.
//! Card-specific boundary cases are based on the Rust card definitions and
//! `data/bga-card-tests/{A110,B121}.json`; no card implementation is changed.

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Good, House, RoundCard, Space};

/// A110-normal: adding a room to a clay house grants three food.
#[test]
fn a110_clay_room_construction_gains_three_food() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Clay)
        .set_good(0, Good::Clay, 20)
        .set_good(0, Good::Reed, 10)
        .place_played_card(0, "A110");
    let food_before = s.good(0, Good::Food);
    let rooms_before = s.player(0).rooms();

    s.must_apply(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );

    assert_eq!(s.player(0).rooms(), rooms_before + 1);
    assert_eq!(s.good(0, Good::Food), food_before + 3);
}

/// A110-boundary: a room built while the house is still wooden does not pay.
#[test]
fn a110_wooden_room_construction_gains_no_food() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 30)
        .set_good(0, Good::Reed, 10)
        .place_played_card(0, "A110");
    let food_before = s.good(0, Good::Food);

    s.must_apply(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    );

    assert_eq!(s.good(0, Good::Food), food_before);
}

/// A110-renovate: upgrading a clay house to stone is also a qualifying event.
#[test]
fn a110_clay_to_stone_renovation_gains_three_food() {
    let mut s = Scenario::new(2);
    s.set_house(0, House::Clay)
        .set_good(0, Good::Clay, 20)
        .set_good(0, Good::Reed, 10)
        .set_good(0, Good::Stone, 20)
        .reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "A110");
    let food_before = s.good(0, Good::Food);

    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );

    assert_eq!(s.player(0).house, House::Stone);
    assert_eq!(s.good(0, Good::Food), food_before + 3);
}

/// B121-normal: using the Forest grants its owner one clay.
#[test]
fn b121_owner_gains_clay_on_forest() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B121");
    let clay_before = s.good(0, Good::Clay);

    s.must_apply(Space::Forest, Detail::None);

    assert_eq!(s.good(0, Good::Clay), clay_before + 1);
}

/// B121-normal: using the Reed Bank also grants one clay.
#[test]
fn b121_owner_gains_clay_on_reed_bank() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B121");
    let clay_before = s.good(0, Good::Clay);

    s.must_apply(Space::ReedBank, Detail::None);

    assert_eq!(s.good(0, Good::Clay), clay_before + 1);
}

/// B121-boundary: a space outside its listed spaces grants no clay.
#[test]
fn b121_unlisted_space_grants_no_clay() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B121");
    let clay_before = s.good(0, Good::Clay);

    s.must_apply(Space::DayLaborer, Detail::None);

    assert_eq!(s.good(0, Good::Clay), clay_before);
}

/// B121-owner: another player's qualifying action does not reward the card owner.
#[test]
fn b121_other_players_forest_use_grants_owner_no_clay() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "B121");
    let owner_clay_before = s.good(0, Good::Clay);

    // Player 0 takes an unrelated space so player 1 becomes active, then player
    // 1 uses Forest. B121 belongs to player 0 and must not react to that use.
    s.must_apply(Space::DayLaborer, Detail::None);
    s.must_apply(Space::Forest, Detail::None);

    assert_eq!(s.good(0, Good::Clay), owner_clay_before);
}

/// B121-player-count: Clay Pit is included only in games with at least 3 players.
#[test]
fn b121_clay_pit_bonus_starts_at_three_players() {
    let mut two_player = Scenario::new(2);
    two_player.place_played_card(0, "B121");
    let two_player_clay_before = two_player.good(0, Good::Clay);
    two_player.must_apply(Space::ClayPit, Detail::None);
    assert_eq!(
        two_player.good(0, Good::Clay),
        two_player_clay_before + 1,
        "two-player Clay Pit still grants its normal accumulated clay"
    );

    let mut three_player = Scenario::new(3);
    three_player.place_played_card(0, "B121");
    let three_player_clay_before = three_player.good(0, Good::Clay);
    three_player.must_apply(Space::ClayPit, Detail::None);
    assert_eq!(
        three_player.good(0, Good::Clay),
        three_player_clay_before + 2,
        "three-player Clay Pit grants its normal clay plus B121's bonus"
    );
}
