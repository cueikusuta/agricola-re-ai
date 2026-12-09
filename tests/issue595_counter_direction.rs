//! Regression tests for the Issue #595 review round 1 (PR #876) fixes:
//!
//! - P1: B021 干し草小屋 takes 1 food OFF the card per grain storage (the
//!   card empties after 4 storages and then grants the once-per-game
//!   "family growth without room"), instead of stacking food on the card.
//! - P2: E056 ローマ土器 resolves "last in this round's turn order" against
//!   the round's rotating start player, not the highest sheet.
//! - P2: D118 唐変木 takes 1 wood after ANY occupation play, including its
//!   own play ("自分含む").
//! - P2: C148 泥だらけの入居者 card-stored boars count in the boar scoring
//!   category.

use agricola_re_ai::card_events::{
    dispatch_play, dispatch_start_round, fire_card_counter_manual_site,
};
use agricola_re_ai::cards::{
    verified_band_b_cards, verified_band_d_cards, verified_band_e_cards, CardCounterWhen,
    CardDefinition, CardKind, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::model::{Animal, Good, Pasture, Player};
use agricola_re_ai::score::score;
use std::collections::{BTreeMap, BTreeSet};

fn card_from(set_cards: Vec<CardDefinition>, id: &str) -> CardDefinition {
    set_cards
        .into_iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must be defined in the verified band cards"))
}

fn on_card(player: &Player, card_id: &str, good: Good) -> u32 {
    player
        .card_goods_on_card
        .get(card_id)
        .and_then(|m| m.get(&good))
        .copied()
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// P1: B021 direction (grain storage consumes the card food)
// ---------------------------------------------------------------------------

#[test]
fn b021_grain_storage_takes_card_food_and_grants_family_once() {
    let set = CardSet {
        definitions: vec![card_from(verified_band_b_cards(), "B021")],
    };
    let mut player = Player::new(0, 0);
    player.played_cards.push("B021".to_owned());
    // The card holds the 4 food placed at play; the owner has none.
    player
        .card_goods_on_card
        .entry("B021".to_owned())
        .or_default()
        .insert(Good::Food, 4);
    let start_family = player.family;

    // Four grain storages (harvest field phases, batch semantics: one
    // storage per harvest even when 2 grain arrive together) each take
    // exactly 1 food OFF the card into the owner's supply. The once-per-game
    // grant ledger is shared across the whole game.
    let mut card_uses_game = BTreeMap::new();
    for storage in 1..=4u32 {
        player.supply.gain(Good::Grain, 1); // grain entered the stores
        fire_card_counter_manual_site(
            &set,
            std::slice::from_mut(&mut player),
            CardCounterWhen::GrainStored,
            1,
            &mut card_uses_game,
        )
        .expect("manual site must not fail");
        assert_eq!(
            on_card(&player, "B021", Good::Food),
            4 - storage,
            "storage {storage}: the card must lose 1 food per grain storage"
        );
        assert_eq!(
            player.supply.get(Good::Food),
            storage,
            "storage {storage}: the taken card food goes to the owner"
        );
    }

    // The card is now empty: the once-per-game "family growth without
    // room" grant fired exactly once.
    assert_eq!(
        player.family,
        start_family + 1,
        "empty card grants family growth without room exactly once"
    );
    assert_eq!(card_uses_game.get("B021:family_grant"), Some(&1));

    // Boundary: a further grain storage with an empty card neither takes
    // nor re-grants.
    player.supply.gain(Good::Grain, 1);
    fire_card_counter_manual_site(
        &set,
        std::slice::from_mut(&mut player),
        CardCounterWhen::GrainStored,
        1,
        &mut card_uses_game,
    )
    .expect("manual site must not fail");
    assert_eq!(player.supply.get(Good::Food), 4);
    assert_eq!(player.family, start_family + 1);
}

#[test]
fn b021_empty_grant_is_once_per_game_across_paths() {
    let set = CardSet {
        definitions: vec![card_from(verified_band_b_cards(), "B021")],
    };
    let mut player = Player::new(0, 0);
    player.played_cards.push("B021".to_owned());
    player
        .card_goods_on_card
        .entry("B021".to_owned())
        .or_default()
        .insert(Good::Food, 0); // already empty
    let start_family = player.family;

    let mut card_uses_game = BTreeMap::new();
    fire_card_counter_manual_site(
        &set,
        std::slice::from_mut(&mut player),
        CardCounterWhen::GrainStored,
        1,
        &mut card_uses_game,
    )
    .expect("manual site must not fail");
    assert_eq!(player.family, start_family + 1);
    assert_eq!(
        card_uses_game.get("B021:family_grant"),
        Some(&1),
        "the once-per-game flag lives in card_uses_game and is shared with the dispatch paths"
    );
}

// ---------------------------------------------------------------------------
// P2: E056 last-in-round follows the rotating start player
// ---------------------------------------------------------------------------

fn e056_players(owner: usize) -> Vec<Player> {
    let mut players: Vec<Player> = (0..3).map(|id| Player::new(id, 0)).collect();
    // The owner seat holds E056 with 1 card food from the on-play placement.
    players[owner].played_cards.push("E056".to_owned());
    players[owner]
        .card_goods_on_card
        .entry("E056".to_owned())
        .or_default()
        .insert(Good::Food, 1);
    players
}

#[allow(clippy::too_many_arguments)]
fn run_start_round(owner: usize, start_player: usize) -> Vec<Player> {
    let set = CardSet {
        definitions: vec![card_from(verified_band_e_cards(), "E056")],
    };
    let mut players = e056_players(owner);
    let mut cards = CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        5,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &[],
        start_player,
    )
    .expect("round start dispatch must not fail");
    assert!(pending.is_none());
    players
}

#[test]
fn e056_last_player_follows_rotating_start_player() {
    // 3 players, round start player = seat 1: the round order is 1, 2, 0,
    // so seat 0 (the E056 owner) is last and takes the card food.
    // (Under the pre-fix "highest sheet" check this take never happened.)
    let players = run_start_round(0, 1);
    assert_eq!(on_card(&players[0], "E056", Good::Food), 0);
    assert_eq!(players[0].supply.get(Good::Food), 1);
    // Seats 1 and 2 are not last and do not own the card: nothing moves.
    assert_eq!(players[1].supply.get(Good::Food), 0);
    assert_eq!(players[2].supply.get(Good::Food), 0);
}

#[test]
fn e056_owner_first_in_round_does_not_take() {
    // 3 players, round start player = seat 0, owner = seat 0: the round
    // order is 0, 1, 2, so the owner is FIRST and must not take.
    let players = run_start_round(0, 0);
    assert_eq!(on_card(&players[0], "E056", Good::Food), 1);
    assert_eq!(players[0].supply.get(Good::Food), 0);
}

#[test]
fn e056_owner_on_start_player_seat_is_not_last() {
    // 3 players, round start player = seat 2, owner = seat 2: the round
    // order is 2, 0, 1, so the owner (the highest sheet!) is FIRST and must
    // not take. (Under the pre-fix "player + 1 == player count" check this
    // wrongly fired for the highest sheet.)
    let players = run_start_round(2, 2);
    assert_eq!(on_card(&players[2], "E056", Good::Food), 1);
    assert_eq!(players[2].supply.get(Good::Food), 0);
}

// ---------------------------------------------------------------------------
// P2: D118 fires on occupation plays, including its own
// ---------------------------------------------------------------------------

fn occ_def(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Dispatch `new_card_id` for seat 0 through the production dispatcher (the
/// caller-side zone move matches `cards.rs::play`: the new card is already
/// last in `played_cards`).
fn dispatch_occupation(set: &CardSet, player: &mut Player, new_card_id: &str) {
    let mut cards = CardState {
        hands: vec![vec![new_card_id.to_owned()], vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0), Player::new(2, 0)];
    players[0].played_cards.push(new_card_id.to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        new_card_id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap_or_else(|error| panic!("dispatch_play {new_card_id}: {error}"));
    assert!(pending.is_none());
    *player = players[0].clone();
}

#[test]
fn d118_own_play_stacks_six_then_takes_one() {
    let set = CardSet {
        definitions: vec![card_from(verified_band_d_cards(), "D118"), occ_def("occ1")],
    };
    let mut player = Player::new(0, 0); // no wood in stock
    dispatch_occupation(&set, &mut player, "D118");
    // On play stacks 6 wood from the supply; the card's own play is itself a
    // card played from hand, so 1 wood comes right back off the card.
    assert_eq!(
        on_card(&player, "D118", Good::Wood),
        5,
        "D118's own play must fire its own take (自分含む)"
    );
    assert_eq!(player.supply.get(Good::Wood), 1);
}

#[test]
fn d118_later_occupation_play_takes_one() {
    let set = CardSet {
        definitions: vec![card_from(verified_band_d_cards(), "D118"), occ_def("occ1")],
    };
    let mut player = Player::new(0, 0);
    player.played_cards.push("D118".to_owned());
    player
        .card_goods_on_card
        .entry("D118".to_owned())
        .or_default()
        .insert(Good::Wood, 5);
    dispatch_occupation(&set, &mut player, "occ1");
    assert_eq!(
        on_card(&player, "D118", Good::Wood),
        4,
        "a later occupation play must take 1 wood from D118"
    );
    assert_eq!(player.supply.get(Good::Wood), 1);
}

// ---------------------------------------------------------------------------
// P2: C148 card-stored boars count in the boar scoring category
// ---------------------------------------------------------------------------

#[test]
fn c148_card_boars_count_in_boar_scoring() {
    let mut player = Player::new(0, 0);
    player.played_cards.push("C148".to_owned());
    player
        .card_animals_on_card
        .entry("C148".to_owned())
        .or_default()
        .insert(Animal::Boar, 2);
    let categories = score(&player).categories;
    assert_eq!(
        categories["boar"], 1,
        "2 boars on the card must count in the boar category (threshold 1 -> +1)"
    );

    // Without card boars the category is unchanged (0 boars -> -1).
    let bare = Player::new(1, 0);
    assert_eq!(score(&bare).categories["boar"], -1);

    // Farm boars and card boars add up: 3 total reach the second threshold.
    let mut mixed = Player::new(2, 0);
    mixed.pastures.push(Pasture {
        id: 0,
        cells: vec![12],
        animal: Some(Animal::Boar),
        quantity: 3,
    });
    mixed
        .card_animals_on_card
        .entry("C148".to_owned())
        .or_default()
        .insert(Animal::Boar, 1);
    assert_eq!(score(&mixed).categories["boar"], 2);
}
