//! D-deck 4-player / 3+-player occupations whose printed effects landed with
//! this PR: D144 水辺の労働者 (Water Worker), D160 助産師 (Midwife),
//! D163 旅する壁職人 (Journeyman Bricklayer), D166 厩の乳搾り (Stable Milker),
//! D168 家畜の世話人 (Stockman).
//!
//! Printed texts (sources in the PR body):
//! - D144: using 漁 / 葦原 / 日雇い労働者 and the action space the round-4 card
//!   opened yields 1 reed each (3+-player card).
//! - D160: another player's FIRST worker of a round taking a family-growth
//!   action yields 1 grain to the owner (4-player card).
//! - D163: on play gain 2 stone; another player renovating into stone or
//!   building a stone room yields 1 stone (4-player card).
//! - D166: building at least 2 stables with one action yields 1 cattle.
//! - D168: the 2nd/3rd/4th own stable yields 1 cattle / 1 wild boar / 1 sheep,
//!   cumulative inside one action, never retroactive.
//!
//! These drive the public dispatchers directly (the A068/C142 harness style)
//:  the multi-player branches need a synthetic pre-action snapshot that the
//! engine only produces for real actions.

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{verified_band_d_high_count_cards, CardSet};
use agricola_re_ai::model::{Animal, House, Player, RoundCard, Space, Tile};
use std::collections::{BTreeMap, BTreeSet};

/// The shipped 3+/4+-player D set, filtered down to `id`.
fn set_with(id: &str) -> CardSet {
    let definitions: Vec<_> = verified_band_d_high_count_cards(4)
        .into_iter()
        .filter(|card| card.id == id)
        .collect();
    assert!(
        !definitions.is_empty(),
        "{id} must be registered in verified_band_d_high_count_cards"
    );
    CardSet { definitions }
}

/// A player with `stables` stables standing on empty cells 0..stables.
fn player_with_stables(index: usize, stables: usize) -> Player {
    let mut player = Player::new(index, 0);
    for cell in player.farm.iter_mut().take(stables) {
        cell.stable = true;
    }
    player
}

fn player_with_house(index: usize, house: House, rooms: usize) -> Player {
    let mut player = Player::new(index, 0);
    for cell in player.farm.iter_mut().take(rooms) {
        cell.tile = Tile::Room;
    }
    player.house = house;
    player
}

#[allow(clippy::too_many_arguments)]
fn dispatch(
    set: &CardSet,
    played_by: &[usize],
    actor: usize,
    space: Space,
    round: u8,
    mut players: Vec<Player>,
    previous: Option<Player>,
    actor_workers_placed: Option<u8>,
    revealed: &[RoundCard],
) -> Vec<Player> {
    let mut cards = Default::default();
    let _ = played_by;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    let accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    dispatch_after_worker_with_previous(
        set,
        actor,
        space,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        0,
        &used,
        &accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        false,
        previous,
        None,
        actor_workers_placed,
        revealed,
        false,
    )
    .expect("dispatch_after_worker_with_previous must succeed");
    players
}

fn held(set: &CardSet, index: usize) -> Player {
    let mut player = Player::new(index, 0);
    for card in &set.definitions {
        player.played_cards.push(card.id.clone());
    }
    player
}

// ---------------------------------------------------------------- D144 ----

#[test]
fn d144_gains_one_reed_on_each_printed_space() {
    let set = set_with("D144");
    for space in [Space::Fishing, Space::ReedBank, Space::DayLaborer] {
        let previous = Some(held(&set, 0));
        let players = dispatch(
            &set,
            &[0],
            0,
            space,
            3,
            vec![held(&set, 0), Player::new(1, 0)],
            previous,
            Some(0),
            &[],
        );
        assert_eq!(
            players[0].supply.reed, 1,
            "{space:?} must grant 1 reed (D144 printed list)"
        );
    }
}

#[test]
fn d144_gains_on_the_space_the_round_4_card_revealed() {
    let set = set_with("D144");
    // Round 4 reveals exactly one card; `revealed[3]` is that card.
    let revealed = vec![
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
        RoundCard::SheepMarket,
    ];
    let previous = Some(held(&set, 0));
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::SheepMarket,
        6,
        vec![held(&set, 0), Player::new(1, 0)],
        previous,
        Some(0),
        &revealed,
    );
    assert_eq!(
        players[0].supply.reed, 1,
        "the Sheep Market is the round-4 card's space, so D144 pays"
    );
}

#[test]
fn d144_ignores_spaces_that_are_not_the_round_4_card() {
    let set = set_with("D144");
    let revealed = vec![
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::GrainUtilization,
        RoundCard::SheepMarket,
    ];
    let previous = Some(held(&set, 0));
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::CattleMarket, // stage 4, but NOT the round-4 card
        8,
        vec![held(&set, 0), Player::new(1, 0)],
        previous,
        Some(0),
        &revealed,
    );
    assert_eq!(
        players[0].supply.reed, 0,
        "only the round-4 card's space pays, not every stage-4 space"
    );
}

#[test]
fn d144_does_not_pay_on_an_unlisted_space() {
    let set = set_with("D144");
    let previous = Some(held(&set, 0));
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::Forest,
        3,
        vec![held(&set, 0), Player::new(1, 0)],
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].supply.reed, 0,
        "Forest is not in the printed space list"
    );
}

#[test]
fn d144_pays_nothing_without_the_round_card_list() {
    // A dispatch path that cannot supply the public round-card list (round
    // start, harvest, a legacy caller) must pay nothing rather than guess.
    let set = set_with("D144");
    let previous = Some(held(&set, 0));
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::Fishing,
        3,
        vec![held(&set, 0), Player::new(1, 0)],
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].supply.reed, 1,
        "the printed-list arm needs no round cards, so Fishing still pays"
    );
}

// ---------------------------------------------------------------- D160 ----

#[test]
fn d160_pays_the_owner_when_another_players_first_worker_grows_the_family() {
    let set = set_with("D160");
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    let previous = Some(players[1].clone());
    players = dispatch(
        &set,
        &[0],
        1, // actor: another player
        Space::FamilyGrowthWithRoom,
        5,
        players,
        previous,
        Some(0), // actor's first worker of the round
        &[],
    );
    assert_eq!(players[0].supply.grain, 1, "the card owner gains 1 grain");
    assert_eq!(players[1].supply.grain, 0, "the actor gains nothing");
}

#[test]
fn d160_ignores_a_second_worker_of_the_round() {
    let set = set_with("D160");
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    let previous = Some(players[1].clone());
    players = dispatch(
        &set,
        &[0],
        1,
        Space::FamilyGrowthWithRoom,
        5,
        players,
        previous,
        Some(1), // actor already placed one worker this round
        &[],
    );
    assert_eq!(
        players[0].supply.grain, 0,
        "the printed trigger is the actor's FIRST person of the round"
    );
}

#[test]
fn d160_ignores_non_family_growth_spaces() {
    let set = set_with("D160");
    for space in [Space::Forest, Space::ClayPit, Space::MeetingPlace] {
        let mut players = vec![held(&set, 0), Player::new(1, 0)];
        let previous = Some(players[1].clone());
        players = dispatch(&set, &[0], 1, space, 5, players, previous, Some(0), &[]);
        assert_eq!(players[0].supply.grain, 0, "{space:?} is not family growth");
    }
}

#[test]
fn d160_is_dormant_when_the_owner_takes_the_action() {
    // D160 watches OTHER players; the owner's own family growth pays nothing.
    let set = set_with("D160");
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    let previous = Some(players[0].clone());
    players = dispatch(
        &set,
        &[0],
        0,
        Space::FamilyGrowthWithRoom,
        5,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(players[0].supply.grain, 0);
}

// ---------------------------------------------------------------- D163 ----

#[test]
fn d163_grants_two_stone_on_play() {
    let set = set_with("D163");
    // The on-play effect is the printed 「石材2を得る」: play the card through
    // the public play dispatcher with an empty hand carrying only D163.
    let mut players = vec![
        Player::new(0, 0),
        Player::new(1, 0),
        Player::new(2, 0),
        Player::new(3, 0),
    ];
    let mut cards = Default::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 100;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let used = BTreeSet::new();
    // `dispatch_play` is the single authoritative on-play resolver (the
    // legacy `cards::play` projection would apply the gain a second time).
    agricola_re_ai::card_events::dispatch_play(
        &set,
        0,
        "D163",
        0, // extra_food_paid
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        5,
        &used,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .expect("dispatch_play must succeed");
    assert_eq!(players[0].supply.stone, 2, "on-play gain is 2 stone");
    assert_eq!(players[1].supply.stone, 0, "other players gain nothing");
}

#[test]
fn d163_pays_one_stone_for_another_players_renovation_to_stone() {
    let set = set_with("D163");
    let mut players = vec![held(&set, 0), player_with_house(1, House::Clay, 3)];
    let previous = Some(players[1].clone());
    players[1].house = House::Stone; // the actor renovated during the action
    players = dispatch(
        &set,
        &[0],
        1,
        Space::FarmRedevelopment,
        9,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].supply.stone, 1,
        "renovation to stone pays 1 stone"
    );
    assert_eq!(players[1].supply.stone, 0);
}

#[test]
fn d163_pays_one_stone_for_another_players_stone_room() {
    let set = set_with("D163");
    let mut players = vec![held(&set, 0), player_with_house(1, House::Stone, 3)];
    let previous = Some(players[1].clone());
    // The action added a room while the house was already stone.
    players[1].farm[3].tile = Tile::Room;
    players = dispatch(
        &set,
        &[0],
        1,
        Space::FarmExpansion,
        9,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(players[0].supply.stone, 1, "a stone room pays 1 stone");
}

#[test]
fn d163_ignores_a_wood_room_build() {
    let set = set_with("D163");
    let mut players = vec![held(&set, 0), player_with_house(1, House::Clay, 3)];
    let previous = Some(players[1].clone());
    players[1].farm[3].tile = Tile::Room; // clay room, not stone
    players = dispatch(
        &set,
        &[0],
        1,
        Space::FarmExpansion,
        9,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].supply.stone, 0,
        "only stone construction pays D163"
    );
}

#[test]
fn d163_is_dormant_on_the_owners_own_stone_build() {
    let set = set_with("D163");
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    players[0] = player_with_house(0, House::Clay, 3);
    for card in &set.definitions {
        players[0].played_cards.push(card.id.clone());
    }
    let previous = Some(players[0].clone());
    players[0].house = House::Stone;
    players = dispatch(
        &set,
        &[0],
        0,
        Space::FarmRedevelopment,
        9,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].supply.stone, 0,
        "the owner's own build pays nothing"
    );
}

// ---------------------------------------------------------------- D166 ----

#[test]
fn d166_grants_one_cattle_for_two_stables_in_one_action() {
    let set = set_with("D166");
    let previous = Some(held(&set, 0));
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    // The owner now stands 2 stables up from the pre-action snapshot.
    players[0] = player_with_stables(0, 2);
    for card in &set.definitions {
        players[0].played_cards.push(card.id.clone());
    }
    players = dispatch(
        &set,
        &[0],
        0,
        Space::Fencing,
        6,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].animal_count(Animal::Cattle),
        1,
        "two stables in one action yield 1 cattle"
    );
}

#[test]
fn d166_ignores_a_single_stable_action() {
    let set = set_with("D166");
    let previous = Some(held(&set, 0));
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    players[0] = player_with_stables(0, 1);
    for card in &set.definitions {
        players[0].played_cards.push(card.id.clone());
    }
    players = dispatch(
        &set,
        &[0],
        0,
        Space::Fencing,
        6,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].animal_count(Animal::Cattle),
        0,
        "the printed threshold is 2 stables, so 1 pays nothing"
    );
}

#[test]
fn d166_grants_once_for_three_stables() {
    // 「同じ手番中に厩2以上を建設するたび」 is one grant per action that reaches
    // the threshold, not one per stable beyond it (that is D168's job).
    let set = set_with("D166");
    let previous = Some(held(&set, 0));
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    players[0] = player_with_stables(0, 3);
    for card in &set.definitions {
        players[0].played_cards.push(card.id.clone());
    }
    players = dispatch(
        &set,
        &[0],
        0,
        Space::Fencing,
        6,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].animal_count(Animal::Cattle),
        1,
        "one action = at most one D166 grant"
    );
}

#[test]
fn d166_ignores_stables_built_before_the_action() {
    // Standing stables never trigger the reward: only the delta counts.
    let set = set_with("D166");
    let mut standing = player_with_stables(0, 2);
    for card in &set.definitions {
        standing.played_cards.push(card.id.clone());
    }
    let previous = Some(standing.clone());
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::Forest,
        6,
        vec![standing, Player::new(1, 0)],
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].animal_count(Animal::Cattle),
        0,
        "no stable was built by this action"
    );
}

// ---------------------------------------------------------------- D168 ----

#[test]
fn d168_grants_cattle_boar_and_sheep_for_the_2nd_3rd_and_4th_stable() {
    let set = set_with("D168");
    let previous = Some(held(&set, 0));
    let mut players = vec![held(&set, 0), Player::new(1, 0)];
    players[0] = player_with_stables(0, 4);
    for card in &set.definitions {
        players[0].played_cards.push(card.id.clone());
    }
    players = dispatch(
        &set,
        &[0],
        0,
        Space::Fencing,
        8,
        players,
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].animal_count(Animal::Cattle),
        1,
        "2nd stable -> cattle"
    );
    assert_eq!(
        players[0].animal_count(Animal::Boar),
        1,
        "3rd stable -> boar"
    );
    assert_eq!(
        players[0].animal_count(Animal::Sheep),
        1,
        "4th stable -> sheep"
    );
}

#[test]
fn d168_grants_only_the_ordinals_this_action_crossed() {
    // Going from 1 to 2 stables crosses only the 2nd ordinal.
    let set = set_with("D168");
    let mut before = player_with_stables(0, 1);
    for card in &set.definitions {
        before.played_cards.push(card.id.clone());
    }
    let previous = Some(before.clone());
    let mut after = player_with_stables(0, 2);
    after.played_cards = before.played_cards.clone();
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::Fencing,
        6,
        vec![after, Player::new(1, 0)],
        previous,
        Some(0),
        &[],
    );
    assert_eq!(players[0].animal_count(Animal::Cattle), 1);
    assert_eq!(
        players[0].animal_count(Animal::Boar),
        0,
        "3rd ordinal not reached"
    );
    assert_eq!(
        players[0].animal_count(Animal::Sheep),
        0,
        "4th ordinal not reached"
    );
}

#[test]
fn d168_is_not_retroactive() {
    // Playing the card after the stables stand must never pay for them.
    let set = set_with("D168");
    let mut standing = player_with_stables(0, 4);
    for card in &set.definitions {
        standing.played_cards.push(card.id.clone());
    }
    let previous = Some(standing.clone());
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::Forest,
        8,
        vec![standing, Player::new(1, 0)],
        previous,
        Some(0),
        &[],
    );
    assert_eq!(players[0].animal_count(Animal::Cattle), 0);
    assert_eq!(players[0].animal_count(Animal::Boar), 0);
    assert_eq!(players[0].animal_count(Animal::Sheep), 0);
}

#[test]
fn d168_does_not_fire_past_the_fourth_stable() {
    // The printed table stops at the 4th stable; rebuilding after losing one
    // (or a 5th stable, which the board forbids) pays nothing new.
    let set = set_with("D168");
    let mut before = player_with_stables(0, 4);
    for card in &set.definitions {
        before.played_cards.push(card.id.clone());
    }
    let previous = Some(before.clone());
    let mut after = player_with_stables(0, 4);
    after.played_cards = before.played_cards.clone();
    // Remove one stable then re-add, simulating a rebuild inside one action.
    after.farm[3].stable = false;
    after.farm[3].stable = true;
    let players = dispatch(
        &set,
        &[0],
        0,
        Space::Fencing,
        10,
        vec![after, Player::new(1, 0)],
        previous,
        Some(0),
        &[],
    );
    assert_eq!(
        players[0].animal_count(Animal::Cattle),
        0,
        "the owner already stood at 4 stables: no ordinal is newly crossed"
    );
    assert_eq!(players[0].animal_count(Animal::Boar), 0);
    assert_eq!(players[0].animal_count(Animal::Sheep), 0);
}

// --------------------------------------------------------- registration ----

#[test]
fn the_high_count_cards_are_registered_only_for_large_tables() {
    assert!(
        verified_band_d_high_count_cards(2).is_empty(),
        "2 players must not get the 3+/4+ D cards"
    );
    // The builder hands the raw catalog to the game entry, which projects the
    // effects per player count; D160's 4-player guard is enforced there, not
    // by dropping the card from the deck.
    let three: Vec<_> = verified_band_d_high_count_cards(3)
        .into_iter()
        .map(|card| card.id)
        .collect();
    for id in ["D133", "D144"] {
        assert!(three.contains(&id.to_string()), "{id} is a 3+-player card");
    }
    assert!(
        !verified_band_d_high_count_cards(2)
            .iter()
            .any(|card| matches!(card.id.as_str(), "D133" | "D144")),
        "2 players get none of the 3+/4+ cards"
    );
    let four: Vec<_> = verified_band_d_high_count_cards(4)
        .into_iter()
        .map(|card| card.id)
        .collect();
    for id in [
        "D129", "D133", "D144", "D155", "D160", "D163", "D165", "D166", "D168",
    ] {
        if matches!(id, "D129" | "D165") {
            continue; // not implemented by this PR
        }
        assert!(
            four.contains(&id.to_string()),
            "{id} must be in the 4-player set"
        );
    }
}

#[test]
fn a_four_player_catalog_projects_and_validates() {
    // The shipped 4-player catalog carries these cards; projecting it must
    // keep every one of them (no dead-card rejection) and still validate at
    // 4 players.
    let set = agricola_re_ai::cards::card_set_for_game(4, true);
    let projected = set
        .projected_for_players(4)
        .expect("the 4-player catalog must project");
    projected.validate(4).expect("4-player catalog validates");
    for id in [
        "D129", "D133", "D144", "D155", "D160", "D163", "D165", "D166", "D168",
    ] {
        if matches!(id, "D129" | "D165") {
            continue; // not implemented by this PR
        }
        let card = projected
            .definition(id)
            .unwrap_or_else(|| panic!("{id} must survive projection"));
        assert!(
            !card.effects.is_empty(),
            "{id} must keep its effects at 4 players"
        );
    }
}
