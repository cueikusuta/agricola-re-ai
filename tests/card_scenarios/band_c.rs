//! Band C card scenario tests (5 cards: C004, C005, C013, C066, C076).

use super::harness::Scenario;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Crop, Good, House, Improvement, RoundCard, Space};

// ---------------------------------------------------------------------------
// C004 筆記板 (Writing Boards): cost 1 food; gain 1 wood per occupation; pass left.
// ---------------------------------------------------------------------------

#[test]
fn c004_normal_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Wood, 0)
        .add_played_occupations(0, 3, &[])
        .give_hand_card(0, "C004");

    s.play_minor("C004").expect("C004 should play");
    assert_eq!(s.good(0, Good::Wood), 3);
    assert_eq!(s.good(0, Good::Food), 0);
    // Printed pass-left: the C004 definition encodes `PostPlayPassLeft` and
    // the merged dispatch passes it to the (2-player) left neighbour's hand
    // after it resolves; it does not stay in the owner's played area.
    assert!(!s.player(0).played_cards.iter().any(|id| id == "C004"));
    assert!(s.game.cards.hands[1].iter().any(|id| id == "C004"));
}

#[test]
fn c004_zero_occupations() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Wood, 0)
        .give_hand_card(0, "C004");

    s.play_minor("C004").expect("C004 should play with 0 occs");
    assert_eq!(s.good(0, Good::Wood), 0);
    // Still passes left after resolving (see c004_normal_and_pass_left).
    assert!(!s.player(0).played_cards.iter().any(|id| id == "C004"));
    assert!(s.game.cards.hands[1].iter().any(|id| id == "C004"));
}

// ---------------------------------------------------------------------------
// C005 改修 (Remodeling): cost 1 food; gain 1 clay per clay room and per
// improvement; pass left.
// ---------------------------------------------------------------------------

#[test]
fn c005_normal_and_pass_left() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_house(0, House::Clay)
        .set_rooms(0, 2)
        .add_major(0, Improvement::Fireplace2)
        .give_hand_card(0, "C005");

    s.play_minor("C005").expect("C005 should play");
    // Printed: 2 clay rooms + 1 major improvement = 3 clay; the card does not
    // count itself, and played minor-improvement cards are not majors.
    assert_eq!(s.good(0, Good::Clay), 3);
}

#[test]
fn c005_zero_clay_rooms_and_improvements() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Food, 1)
        .set_good(0, Good::Clay, 0)
        .set_house(0, House::Wood)
        .give_hand_card(0, "C005");

    s.play_minor("C005").expect("C005 should play");
    // No clay rooms (wood house) and no major improvements -> 0 clay.
    assert_eq!(s.good(0, Good::Clay), 0);
}

// ---------------------------------------------------------------------------
// C013 木製スライドハンマー (Wood Slide Hammer): cost 1 wood; on first
// renovation with 5+ wooden rooms, renovate directly to stone for 2 less stone.
// ---------------------------------------------------------------------------

#[test]
fn c013_cost_and_direct_wood_to_stone_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .set_good(0, Good::Wood, 1)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 3) // 5 rooms - 2 discount = 3 stone
        .set_house(0, House::Wood)
        .set_rooms(0, 5)
        .give_hand_card(0, "C013");

    s.play_minor("C013").expect("C013 costs 1 wood");
    assert_eq!(s.good(0, Good::Wood), 0);

    // P1 takes a benign space so turn returns to P0
    s.must_apply(Space::DayLaborer, Detail::None);

    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Stone);
    assert_eq!(s.good(0, Good::Stone), 0);
    assert_eq!(s.good(0, Good::Reed), 0);
}

#[test]
fn c013_fewer_than_five_rooms_no_direct_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "C013")
        .set_house(0, House::Wood)
        .set_rooms(0, 4)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Clay, 4)
        .set_good(0, Good::Stone, 2);

    // With 4 wooden rooms, normal renovation goes Wood -> Clay (not Stone).
    s.must_apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(s.player(0).house, House::Clay);
    assert_eq!(s.good(0, Good::Clay), 0);
    assert_eq!(s.good(0, Good::Stone), 2);
}

#[test]
fn c013_second_renovation_from_clay_no_discount() {
    let mut s = Scenario::new(2);
    s.reveal_round_card(RoundCard::HouseRedevelopment)
        .place_played_card(0, "C013")
        .set_house(0, House::Clay)
        .set_rooms(0, 5)
        .set_good(0, Good::Reed, 1)
        .set_good(0, Good::Stone, 4); // Full 5 stone needed; 4 is insufficient

    let err = s.apply(
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert!(
        err.is_err(),
        "clay->stone second renovation gets no C013 discount"
    );
}

// ---------------------------------------------------------------------------
// C066 永遠のライ麦畑 (Eternal Rye Cultivation): prereq 1 grain field;
// after harvest: 2 grain -> +1 food; 3+ grain -> +1 grain (or optional +1 food).
// ---------------------------------------------------------------------------

#[test]
fn c066_prereq_rejected_without_grain_field() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "C066");
    let err = s.play_minor("C066");
    assert!(err.is_err(), "C066 requires at least 1 grain field");
}

#[test]
fn c066_after_harvest_one_two_three_and_decline_grain() {
    // 1 grain -> no bonus
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 1)
            .set_good(0, Good::Food, 10)
            .set_good(1, Good::Food, 10);
        // Set workers already placed so finish_round runs harvest immediately via DayLaborer/Fishing
        let food_before = s.good(0, Good::Food);
        s.finish_round();
        // P0 eats 4 food (2 family); check no grain gained
        assert_eq!(s.good(0, Good::Grain), 1);
        assert!(s.good(0, Good::Food) >= food_before - 4);
    }

    // 2 grain -> +1 food (use non-food fallback check by placing P0 on ClayPit/ReedBank)
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 2)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None); // P0
        s.must_apply(Space::ClayPit, Detail::None); // P1
        s.must_apply(Space::ReedBank, Detail::None); // P0
        s.must_apply(Space::DayLaborer, Detail::None); // P1 -> harvest!
                                                       // P0 started with 4 food, fed 4 food, gained +1 food from C066 -> 1 food
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Grain), 2);
    }

    // 3 grain -> default +1 grain instead of food
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 3)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.must_apply(Space::DayLaborer, Detail::None);
        assert_eq!(s.good(0, Good::Food), 0);
        assert_eq!(s.good(0, Good::Grain), 4);
    }

    // 3 grain -> optional decline grain (`c066_take_food_instead: true`) -> +1 food
    {
        let mut s = Scenario::new(2);
        s.set_round(4)
            .place_played_card(0, "C066")
            .set_good(0, Good::Grain, 3)
            .set_good(0, Good::Food, 4)
            .set_good(1, Good::Food, 10);
        let p0_plan = FeedingPlan {
            c066_take_food_instead: true,
            ..Default::default()
        };
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ClayPit, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        s.apply_with_feeding(
            Space::DayLaborer,
            Detail::None,
            vec![p0_plan, FeedingPlan::default()],
        )
        .expect("harvest with C066 take food instead");
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Grain), 3);
    }

    // Playable when grain field exists
    {
        let mut s = Scenario::new(2);
        s.set_field(0, 2, Some((Crop::Grain, 2)))
            .give_hand_card(0, "C066");
        s.play_minor("C066").expect("C066 plays with 1 grain field");
    }
}

// ---------------------------------------------------------------------------
// C076 木材荷車 (Wood Cart): cost 3 wood, prereq 3 occs; Forest/Copse/Grove -> +2 wood.
// ---------------------------------------------------------------------------

#[test]
fn c076_prereq_rejected_below_three_occupations() {
    let mut s = Scenario::new(4);
    s.set_good(0, Good::Wood, 3)
        .add_played_occupations(0, 2, &[])
        .give_hand_card(0, "C076");
    let err = s.play_minor("C076");
    assert!(err.is_err(), "C076 requires 3 occupations");
}

#[test]
fn c076_forest_copse_grove_and_non_matching_space() {
    // Forest (+3 base + 2 C076 = +5)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Forest).unwrap();
        s.must_apply(Space::Forest, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // Copse (4p: +1 base + 2 C076)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Copse).unwrap();
        s.must_apply(Space::Copse, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // Grove (4p: +2 base + 2 C076)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        let accum = *s.game.public.accumulations.get(&Space::Grove).unwrap();
        s.must_apply(Space::Grove, Detail::None);
        assert_eq!(s.good(0, Good::Wood), accum + 2);
    }
    // ClayPit (non-matching -> 0 extra wood)
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "C076").set_good(0, Good::Wood, 0);
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Wood), 0);
    }
}

// ---------------------------------------------------------------------------
// C021 石の心臓 (Heart of Stone): minor improvement, cost 4 food, 0 points.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, sourced from
// agricola.cloudfree.jp ?p=3068): 「累積スペース「石切り場」が公開されるたび、
// あなたの家に空き部屋がある場合すぐに、人物を配置せずに「家族を増やす」
// アクションを行うことができる。」 Each time a stone-quarry accumulation space
// is revealed, a free-room owner immediately grows the family without placing
// a person. The spec marks the effect `optional: false`; only the card
// revealed at THIS round start counts, so an earlier quarry never fires late.
// ---------------------------------------------------------------------------

/// Build a round-start scenario through the real engine path: the round card
/// currently on top of the hidden deck becomes the newly revealed card of the
/// next round (`Game::start_round` pops the deck and pushes onto `revealed`).
fn c021_scenario(rooms: usize, family: u8) -> Scenario {
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, rooms).set_family(0, family);
    s
}

/// Force `next_card` to be the top of the hidden round deck and start round 6.
fn start_round_revealing(s: &mut Scenario, next_card: RoundCard) {
    // `Game::start_round` pops the LAST element of the hidden deck.
    *s.game.hidden_round_deck.last_mut().expect("deck") = next_card;
    s.game.start_round().expect("round start");
    assert_eq!(
        s.game.public.revealed.last(),
        Some(&next_card),
        "the newly revealed card must be {next_card:?}"
    );
}

#[test]
fn c021_quarry_reveal_grows_family_with_free_room() {
    // rooms 3 > family 2 and the newly revealed card is West Quarry: family
    // grows by one, the newborn is recorded, and no worker is placed.
    for quarry in [RoundCard::WesternQuarry, RoundCard::EasternQuarry] {
        let mut s = c021_scenario(3, 2);
        s.place_played_card(0, "C021");
        let workers_before = s.game.public.workers_placed.clone();
        start_round_revealing(&mut s, quarry);
        assert_eq!(s.player(0).family, 3, "C021 grows on {quarry:?}");
        assert_eq!(s.player(0).newborns, 1);
        assert_eq!(
            s.game.public.workers_placed, workers_before,
            "C021 places no person"
        );
        assert!(
            s.game.pending.is_none(),
            "C021 is automatic: no decision is raised"
        );
    }
}

#[test]
fn c021_without_free_room_does_not_grow() {
    // Two rooms for two people: printed 「空き部屋がある場合」 is not met.
    let mut s = c021_scenario(2, 2);
    s.place_played_card(0, "C021");
    start_round_revealing(&mut s, RoundCard::WesternQuarry);
    assert_eq!(s.player(0).family, 2);
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn c021_family_cap_of_five_is_respected() {
    let mut s = c021_scenario(5, 5);
    s.place_played_card(0, "C021");
    start_round_revealing(&mut s, RoundCard::WesternQuarry);
    assert_eq!(
        s.player(0).family,
        5,
        "the five-person cap is never exceeded"
    );
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn c021_non_quarry_reveal_does_not_grow() {
    // Every other round card, including the other accumulation spaces, is
    // outside the printed 「石切り場」 trigger.
    for card in [
        RoundCard::SheepMarket,
        RoundCard::FamilyGrowthWithRoom,
        RoundCard::Cultivation,
    ]
    .into_iter()
    {
        let mut s = c021_scenario(3, 2);
        s.place_played_card(0, "C021");
        start_round_revealing(&mut s, card);
        assert_eq!(s.player(0).family, 2, "C021 must not fire on {card:?}");
        assert_eq!(s.player(0).newborns, 0, "C021 must not fire on {card:?}");
    }
}

#[test]
fn c021_only_the_newly_revealed_card_counts() {
    // A quarry that was revealed BEFORE the round start (i.e. earlier in the
    // revealed history) must not fire when a different card is revealed now.
    let mut s = c021_scenario(3, 2);
    s.reveal_round_card(RoundCard::WesternQuarry);
    assert!(
        s.game.public.revealed.contains(&RoundCard::WesternQuarry),
        "the earlier quarry stays in the revealed history"
    );
    s.place_played_card(0, "C021");
    start_round_revealing(&mut s, RoundCard::Cultivation);
    assert_eq!(
        s.player(0).family,
        2,
        "an earlier quarry reveal must not fire retroactively"
    );
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn c021_played_after_the_quarry_reveal_does_not_fire_retroactively() {
    // The card is played in round 5 AFTER the quarry was revealed; the next
    // round reveals a non-quarry card, so nothing happens (the printed
    // trigger is the reveal itself, not owning the card while a quarry is
    // already on the table).
    let mut s = c021_scenario(3, 2);
    s.reveal_round_card(RoundCard::EasternQuarry);
    s.place_played_card(0, "C021");
    start_round_revealing(&mut s, RoundCard::Cultivation);
    assert_eq!(s.player(0).family, 2);
}

#[test]
fn c021_only_the_owner_grows() {
    // P0 owns C021, but P0's family is full while P1 has a free room: only
    // the owner is evaluated, and the owner cannot grow, so nobody grows.
    let mut s = Scenario::new(2);
    s.set_round(5);
    s.set_rooms(0, 2).set_family(0, 2);
    s.set_rooms(1, 3).set_family(1, 2);
    s.place_played_card(0, "C021");
    start_round_revealing(&mut s, RoundCard::WesternQuarry);
    assert_eq!(s.player(0).family, 2, "P0 has no free room");
    assert_eq!(s.player(1).family, 2, "a non-owner never grows from C021");
}

#[test]
fn c021_unplayed_card_has_no_effect() {
    let mut s = c021_scenario(3, 2);
    start_round_revealing(&mut s, RoundCard::WesternQuarry);
    assert_eq!(s.player(0).family, 2);
    assert_eq!(s.player(0).newborns, 0);
}

#[test]
fn c021_costs_four_food_and_plays_through_the_meeting_place() {
    // Cost food 4, 0 points, no prerequisite.
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Food, 4)
        .give_hand_card(0, "C021");
    s.play_minor("C021").expect("C021 plays with 4 food");
    assert_eq!(s.good(0, Good::Food), 0, "C021 pays its printed 4 food");
    assert!(s.player(0).played_cards.iter().any(|id| id == "C021"));
}

#[test]
fn c021_requires_its_four_food_cost() {
    let mut s = Scenario::new(2);
    s.set_round(5)
        .set_good(0, Good::Food, 3)
        .give_hand_card(0, "C021");
    assert!(
        s.play_minor("C021").is_err(),
        "3 food cannot pay C021's printed cost of 4"
    );
}

// ---------------------------------------------------------------------------
// A021 家族向け住宅 commonization regressions.
//
// A021 itself is exercised end-to-end in tests/ch03_afterworker_space_cards.rs.
// These two scenarios pin the shared-growth properties the commonization
// introduced: B010's extra housing does NOT satisfy A021's printed
// 「部屋の数が人物より多い」 window, and the five-person cap still grants
// neither the growth nor the food.
// ---------------------------------------------------------------------------

/// Play A021 for free (1 prerequisite occupation) on a 3-room board.
fn a021_scenario(rooms: usize, family: u8) -> Scenario {
    let mut s = Scenario::new(2);
    s.set_round(5).set_rooms(0, rooms).set_family(0, family);
    s.add_played_occupations(0, 1, &[]);
    s.give_hand_card(0, "A021");
    s.play_minor("A021").expect("A021 plays with 1 occupation");
    s
}

/// The A021 runs need the printed Farm Expansion action, and A021 itself
/// spends one of P0's placements; the filler placement hands the Farm
/// Expansion back to P0. `build` is the exact Farm Expansion detail, so a run
/// can build a room or only a stable (the printed "room building" action
/// allows both, and A021's own window is the room count).
fn p0_farm_expansion(s: &mut Scenario, build: Detail) {
    s.must_apply(Space::DayLaborer, Detail::None); // P1 filler placement
    s.set_good(0, Good::Wood, 5)
        .set_good(0, Good::Reed, 2)
        .must_apply(Space::FarmExpansion, build);
}

#[test]
fn a021_extra_housing_alone_does_not_satisfy_rooms_exceed_people() {
    // B010 grants one housing slot, so `Player::empty_rooms()` reports a free
    // slot — but A021's scan condition is the PRINTED room count, and two
    // rooms for two people do not exceed the family. The Farm Expansion use
    // (one printed room, cell 2 next to the initial room at 1) leaves 3 rooms
    // for 3 people, so neither the growth nor the food is granted.
    //
    // B010 is placed through the harness's played-card seam (its effect is
    // the passive housing slot, so the passive is applied exactly as a real
    // play would); B010's own play path is covered by
    // `b010_extra_housing_vs_unplayed`.
    let mut s = a021_scenario(2, 2);
    s.place_played_card(0, "B010");
    assert_eq!(s.player(0).extra_housing, 1);
    assert_eq!(s.player(0).empty_rooms(), 1, "B010 slot is visible");
    let food_before = s.good(0, Good::Food);
    // Stable-only use of the printed Build Rooms space: the printed room count
    // stays 2 for a 2-person family, so A021's window is closed even though
    // `empty_rooms()` reports B010's slot.
    p0_farm_expansion(
        &mut s,
        Detail::Build {
            rooms: vec![],
            stables: vec![2],
        },
    );
    assert_eq!(s.player(0).rooms(), 2);
    assert_eq!(s.player(0).family, 2, "extra housing does not trigger A021");
    assert_eq!(s.player(0).newborns, 0);
    assert_eq!(s.good(0, Good::Food), food_before);
}

#[test]
fn a021_family_cap_grants_neither_growth_nor_food() {
    // Five printed rooms and a full five-person family: `Player::grow_family`
    // rejects the growth, and A021's printed benefits come together, so the
    // food is not granted either (pre-commonization behaviour preserved).
    let mut s = a021_scenario(5, 5);
    let food_before = s.good(0, Good::Food);
    p0_farm_expansion(
        &mut s,
        Detail::Build {
            rooms: vec![6],
            stables: vec![],
        },
    );
    assert_eq!(s.player(0).family, 5);
    assert_eq!(s.player(0).newborns, 0);
    assert_eq!(
        s.good(0, Good::Food),
        food_before,
        "no growth means no food"
    );
}

#[test]
fn a021_growth_uses_the_shared_rule_and_grants_food() {
    // The commonized path: 3 printed rooms for 2 people -> +1 family through
    // `Player::grow_family(true)` and +1 food. The new room itself makes the
    // printed count exceed the family (4 > 2).
    let mut s = a021_scenario(3, 2);
    let food_before = s.good(0, Good::Food);
    p0_farm_expansion(
        &mut s,
        Detail::Build {
            rooms: vec![6],
            stables: vec![],
        },
    );
    assert_eq!(s.player(0).rooms(), 4);
    assert_eq!(s.player(0).family, 3);
    assert_eq!(s.player(0).newborns, 1);
    assert_eq!(s.good(0, Good::Food), food_before + 1);
}

// ---------------------------------------------------------------------------
// C157 資源分析者 (Resource Analyzer): occupation, no cost, 0 printed points.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, sourced from
// agricola.cloudfree.jp ?p=2932): 「各ラウンドの開始前、あなたの所有する建築
// 資材2種類以上が他の全てのプレイヤーより多ければ、食料1を得る。」 Before each
// round starts, gain 1 food when the owner holds strictly more than EVERY other
// player in at least 2 of the 4 building resources (wood/clay/reed/stone).
// Printed for 4 players only (Consul Dirigens card-number rule 148-168).
// ---------------------------------------------------------------------------

/// Drive the real round-start dispatcher with one C157 holder at seat 0 and
/// the given supplies for the other three seats. Returns player 0's food.
fn c157_round_start_food(owner_supply: &[(Good, u32)], rivals: &[[(Good, u32); 4]; 3]) -> u32 {
    use agricola_re_ai::card_events::dispatch_start_round;
    use agricola_re_ai::cards::{CardSet, CardState};
    use agricola_re_ai::model::Player;
    let set = CardSet {
        definitions: agricola_re_ai::cards::verified_band_c_cards(),
    };
    let mut players = vec![
        Player::new(0, 0),
        Player::new(1, 0),
        Player::new(2, 0),
        Player::new(3, 0),
    ];
    players[0].played_cards.push("C157".into());
    for (good, amount) in owner_supply {
        players[0].supply.set(*good, *amount);
    }
    for (seat, supply) in rivals.iter().enumerate() {
        for (good, amount) in supply {
            players[seat + 1].supply.set(*good, *amount);
        }
    }
    let mut cards = CardState::default();
    let mut accumulations = std::collections::BTreeMap::new();
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut event_budget = 100;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        2,
        &std::collections::BTreeSet::new(),
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .expect("round start dispatch");
    players[0].supply.food
}

/// A rival row that holds nothing of any building resource.
const C157_NOTHING: [(Good, u32); 4] = [
    (Good::Wood, 0),
    (Good::Clay, 0),
    (Good::Reed, 0),
    (Good::Stone, 0),
];

#[test]
fn c157_gains_food_with_two_leading_building_resources() {
    // Wood 5 and clay 5, every rival strictly lower: two classes lead -> 1 food.
    let food = c157_round_start_food(
        &[(Good::Wood, 5), (Good::Clay, 5)],
        &[
            [
                (Good::Wood, 4),
                (Good::Clay, 4),
                (Good::Reed, 0),
                (Good::Stone, 0),
            ],
            [
                (Good::Wood, 0),
                (Good::Clay, 2),
                (Good::Reed, 0),
                (Good::Stone, 0),
            ],
            [
                (Good::Wood, 0),
                (Good::Clay, 0),
                (Good::Reed, 0),
                (Good::Stone, 9),
            ],
        ],
    );
    assert_eq!(food, 1, "two leading building resources pay 1 food");
}

#[test]
fn c157_requires_strictly_more_than_every_other_player() {
    // A tie with any single rival on clay kills that class, leaving only wood.
    let food = c157_round_start_food(
        &[(Good::Wood, 5), (Good::Clay, 5)],
        &[
            [
                (Good::Wood, 1),
                (Good::Clay, 1),
                (Good::Reed, 0),
                (Good::Stone, 0),
            ],
            [
                (Good::Wood, 0),
                (Good::Clay, 5),
                (Good::Reed, 0),
                (Good::Stone, 0),
            ],
            C157_NOTHING,
        ],
    );
    assert_eq!(food, 0, "a tie is not a lead");
}

#[test]
fn c157_needs_two_classes_not_one() {
    // One dominant class is not enough: the printed card asks for two.
    let food = c157_round_start_food(
        &[(Good::Wood, 9)],
        &[
            C157_NOTHING,
            [
                (Good::Wood, 0),
                (Good::Clay, 0),
                (Good::Reed, 0),
                (Good::Stone, 9),
            ],
            C157_NOTHING,
        ],
    );
    assert_eq!(food, 0);
}

#[test]
fn c157_counts_reed_and_stone_as_building_resources() {
    // "Building resources" is the four-resource class, so reed + stone alone
    // satisfies the printed condition.
    let food = c157_round_start_food(
        &[(Good::Reed, 3), (Good::Stone, 3)],
        &[
            [
                (Good::Wood, 0),
                (Good::Clay, 0),
                (Good::Reed, 2),
                (Good::Stone, 0),
            ],
            [
                (Good::Wood, 7),
                (Good::Clay, 0),
                (Good::Reed, 0),
                (Good::Stone, 0),
            ],
            C157_NOTHING,
        ],
    );
    assert_eq!(food, 1);
}

#[test]
fn c157_is_four_player_only() {
    // Printed for 4 players only: the MinimumPlayers(4) guard makes the card
    // ineligible below four seats (registry review + experimental pool, the
    // A155/C142 pattern) and the 4-player projection keeps the gain.
    use agricola_re_ai::card_pool::Eligibility;
    use agricola_re_ai::registry::{build_default_registry, CardPool};
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("C157").expect("C157 must be registered");
    let review = registry.review(card_id).expect("C157 review metadata");
    for players in [2usize, 3] {
        assert_eq!(
            review.eligibility_at(players),
            Some(Eligibility::No),
            "C157 must not be eligible at {players} players"
        );
        assert!(
            !CardPool::new(&registry, players, true).contains(card_id),
            "C157 must not be in the experimental {players}-player pool"
        );
    }
    assert_eq!(review.eligibility_at(4), Some(Eligibility::Yes));
    assert!(CardPool::new(&registry, 4, true).contains(card_id));
    let projected = registry
        .get(card_id)
        .expect("C157 registered")
        .to_card_definition_for_players(4)
        .effects;
    assert!(
        projected.iter().any(|effect| matches!(
            effect,
            agricola_re_ai::cards::CardEffect::StartRoundGainIfBuildingResourcesExceedAll { .. }
        )),
        "the 4-player projection keeps the round-start gain"
    );
}

#[test]
fn c157_definition_matches_the_printed_card() {
    let card = agricola_re_ai::cards::verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C157")
        .expect("C157 definition");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
}

// ---------------------------------------------------------------------------
// C159 漁師の友人 (Fisherman's Friend): occupation, no cost, 0 printed points.
//
// Printed text (agricola.cloudfree.jp ?p=2930): 「各ラウンドの開始時、置いて
// ある食料が累積スペース「漁」よりも「小劇場」のほうが多い場合、その差分の
// 食料を共通のストックから得る。」 At each round start, when 小劇場 (Small
// Theater = Space::TravelingPlayers) holds more food than 漁 (Fishing), gain the
// difference from the general supply. Printed for 4 players only.
// ---------------------------------------------------------------------------

/// Drive the real round-start dispatcher with a C159 holder at seat 0 and the
/// given standing food on the two accumulation spaces. Returns player 0's food.
fn c159_round_start_food(
    theater: u32,
    fishing: u32,
) -> (u32, std::collections::BTreeMap<Space, u32>) {
    use agricola_re_ai::card_events::dispatch_start_round;
    use agricola_re_ai::cards::{CardSet, CardState};
    use agricola_re_ai::model::Player;
    let set = CardSet {
        definitions: agricola_re_ai::cards::verified_band_c_cards(),
    };
    let mut players = vec![
        Player::new(0, 0),
        Player::new(1, 0),
        Player::new(2, 0),
        Player::new(3, 0),
    ];
    players[0].played_cards.push("C159".into());
    let mut cards = CardState::default();
    let mut accumulations = std::collections::BTreeMap::from([
        (Space::TravelingPlayers, theater),
        (Space::Fishing, fishing),
    ]);
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut event_budget = 100;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        2,
        &std::collections::BTreeSet::new(),
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .expect("round start dispatch");
    (players[0].supply.food, accumulations)
}

#[test]
fn c159_gains_the_accumulation_difference() {
    let (food, accumulations) = c159_round_start_food(4, 1);
    assert_eq!(food, 3, "theater 4 vs fishing 1 pays the 3-food difference");
    // Reading the ledger must not consume it: both spaces keep their counts.
    assert_eq!(accumulations.get(&Space::TravelingPlayers), Some(&4));
    assert_eq!(accumulations.get(&Space::Fishing), Some(&1));
}

#[test]
fn c159_pays_nothing_when_fishing_is_not_behind() {
    assert_eq!(c159_round_start_food(2, 2).0, 0, "a tie pays nothing");
    assert_eq!(c159_round_start_food(0, 5).0, 0, "a deficit pays nothing");
    assert_eq!(c159_round_start_food(2, 1).0, 1, "a one-food lead pays one");
}

#[test]
fn c159_is_four_player_only() {
    // 小劇場 is a 4-player board space, so the card carries the same guard as
    // C157: ineligible below four seats, gain intact at four.
    use agricola_re_ai::card_pool::Eligibility;
    use agricola_re_ai::registry::{build_default_registry, CardPool};
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("C159").expect("C159 must be registered");
    let review = registry.review(card_id).expect("C159 review metadata");
    for players in [2usize, 3] {
        assert_eq!(
            review.eligibility_at(players),
            Some(Eligibility::No),
            "C159 must not be eligible at {players} players"
        );
        assert!(
            !CardPool::new(&registry, players, true).contains(card_id),
            "C159 must not be in the experimental {players}-player pool"
        );
    }
    assert_eq!(review.eligibility_at(4), Some(Eligibility::Yes));
    assert!(CardPool::new(&registry, 4, true).contains(card_id));
    let projected = registry
        .get(card_id)
        .expect("C159 registered")
        .to_card_definition_for_players(4)
        .effects;
    assert!(
        projected.iter().any(|effect| matches!(
            effect,
            agricola_re_ai::cards::CardEffect::StartRoundGainAccumulationDifference { .. }
        )),
        "the 4-player projection keeps the round-start gain"
    );
}

#[test]
fn c159_definition_matches_the_printed_card() {
    let card = agricola_re_ai::cards::verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C159")
        .expect("C159 definition");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![
            agricola_re_ai::cards::CardEffect::Prerequisite {
                rule: agricola_re_ai::cards::CardRequirement::MinimumPlayers(4),
            },
            agricola_re_ai::cards::CardEffect::StartRoundGainAccumulationDifference {
                space_a: Space::TravelingPlayers,
                space_b: Space::Fishing,
                good: Good::Food,
                amount: 1,
            }
        ]
    );
}
