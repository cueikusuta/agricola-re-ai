//! E036 ハーブ園 (Herbal Garden) — engine-level verification tests.
//!
//! Spec: `data/bga-card-specs/E036.json` — Minor Improvement, cost 1 wood,
//! printed points 2, printed prerequisite `pasture_count >= 1` (「牧場1」),
//! passive `require_empty_pasture count 1` (ゲーム終了時まで、あなたの牧場の
//! うち少なくとも1つには、1頭も家畜を飼ってはならない). Test contract:
//! `data/bga-card-tests/E036.json` (`E036-normal`, `E036-violation`,
//! `E036-not-triggered`).
//!
//! E036 lives in `new_mechanism_card_definitions` and is NOT part of the
//! default registry pool (`LIVE_MECHANISM_CARD_IDS` in `src/registry.rs`), so
//! each fixture adds that single definition to the verified two-player preset
//! — the same arrangement as the E016/E033 scenario tests. Every board state
//! in the effect tests is reached through real worker actions (Forest,
//! Fencing, Meeting Place, Sheep Market) and real rounds; nothing is written
//! into a pasture, a supply or the active seat directly.

use agricola_re_ai::cards::{
    can_play, new_mechanism_card_definitions, play, verified_basic_card_set, CardDefinition,
    CardEffect, CardKind, CardRequirement, CardSet, PassiveRule,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, FreeAction};
use agricola_re_ai::model::{Animal, Config, Game, Pasture, Player, Space};
use agricola_re_ai::validation::check_replay;
use std::collections::BTreeSet;

const CARD: &str = "E036";

/// Two-cell pasture (capacity four, so a newborn always fits) at cells 13/14.
const PASTURE_A: [usize; 2] = [13, 14];
/// One-cell pasture at cell 12, adjacent to PASTURE_A (edge-connected board).
const PASTURE_B: [usize; 1] = [12];

fn e036_definition() -> CardDefinition {
    new_mechanism_card_definitions(2)
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("E036 must exist in new_mechanism_card_definitions(2)")
}

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut BTreeSet<String>,
    first: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = first {
        out.push(id.to_owned());
        used.insert(id.to_owned());
        if let Some(pos) = pool.iter().position(|c| c == id) {
            pool.remove(pos);
        }
    }
    let mut index = 0;
    while out.len() < 7 {
        assert!(index < pool.len(), "card pool ran out of cards");
        let id = pool[index].clone();
        index += 1;
        if used.contains(&id) {
            continue;
        }
        out.push(id.clone());
        used.insert(id);
    }
    *pool = pool[index..].to_vec();
    out
}

/// Two-player game whose seat 0 hand carries the real E036 definition.
fn game_with_e036_in_seat0_hand() -> Game {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            new_mechanism_card_definitions(2)
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut used = BTreeSet::new();
    let mut hands = Vec::new();
    for seat in 0..2 {
        let first_minor = if seat == 0 { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, None);
        let minor = take_seven(&mut minors, &mut used, first_minor);
        hands.push([occ, minor].concat());
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 36,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("game creation must succeed")
}

fn sheep_pile(g: &Game) -> u32 {
    g.public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .copied()
        .unwrap_or(0)
}

/// True when a worker placement by `seat` would complete the round (all
/// players out of workers), which would trigger a harvest inside the same
/// `apply` call.
fn ends_round(g: &Game, seat: usize) -> bool {
    g.public
        .workers_placed
        .iter()
        .zip(g.public.work_quota.iter())
        .enumerate()
        .all(|(i, (placed, quota))| {
            *placed as usize + usize::from(i == seat) >= *quota as usize
        })
}

/// Inert spaces the setup policy can park a worker on. None of them adds an
/// animal, a pasture or a card, so they never interact with E036.
fn idle_space(g: &Game) -> Option<Space> {
    let available = g.available_spaces();
    [
        Space::DayLaborer,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::ClayPit,
        Space::Fishing,
        Space::Forest,
    ]
    .into_iter()
    .find(|space| available.contains(space))
}

fn fence(cells: Vec<usize>) -> Action {
    Action {
        space: Space::Fencing,
        detail: Detail::Fence { pastures: vec![cells] },
    }
}

fn play_e036_action() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    }
}

/// Seat 0's setup policy: gather wood, build the two-cell pasture A then the
/// one-cell pasture B, play E036 at the Meeting Place once a pasture exists
/// and one wood is on hand. Seat 1 only takes inert spaces.
fn next_setup_action(g: &Game) -> Option<Action> {
    let seat = g.public.active_player;
    let player = &g.public.players[seat];
    let available = g.available_spaces();
    if seat == 0 {
        let e036_in_hand = g.cards.hands[0].iter().any(|id| id == CARD);
        if e036_in_hand
            && !player.pastures.is_empty()
            && player.supply.wood >= 1
            && available.contains(&Space::MeetingPlace)
        {
            return Some(play_e036_action());
        }
        let has_a = player.pastures.iter().any(|p| p.cells == PASTURE_A);
        if !has_a && player.pastures.is_empty() {
            if player.supply.wood >= 6 && available.contains(&Space::Fencing) {
                return Some(fence(PASTURE_A.to_vec()));
            }
        } else if has_a && player.pastures.len() == 1
            && player.supply.wood >= 3 && available.contains(&Space::Fencing) {
                return Some(fence(PASTURE_B.to_vec()));
            }
        if player.supply.wood < 9 && available.contains(&Space::Forest) {
            return Some(Action {
                space: Space::Forest,
                detail: Detail::None,
            });
        }
    }
    idle_space(g).map(|space| Action {
        space,
        detail: Detail::None,
    })
}

fn drive(g: &mut Game, goal: impl Fn(&Game) -> bool, limit: usize) {
    for _ in 0..limit {
        if goal(g) {
            return;
        }
        let action = next_setup_action(g).expect("a legal setup action must exist");
        g.apply(action)
            .unwrap_or_else(|error| panic!("setup action rejected: {error}"));
    }
    panic!("setup did not reach the requested state within {limit} actions");
}

/// Real worker actions until E036 is in play and seat 0 owns both pastures.
fn setup_e036_with_two_pastures(g: &mut Game) {
    drive(
        g,
        |g| {
            let p = &g.public.players[0];
            p.played_cards.iter().any(|id| id == CARD)
                && p.must_have_empty_pasture == 1
                && p.pastures.len() == 2
        },
        240,
    );
    let p = &g.public.players[0];
    assert!(
        p.pastures.iter().any(|q| q.cells == PASTURE_A),
        "the two-cell pasture was built"
    );
    assert!(
        p.pastures.iter().any(|q| q.cells == PASTURE_B),
        "the one-cell pasture was built"
    );
    assert_eq!(
        p.pastures.iter().filter(|q| q.quantity == 0).count(),
        2,
        "both pastures start empty"
    );
}

/// Wait for a legal Sheep Market turn for seat 0 whose placement cannot end
/// the round, with at least `wanted` sheep on the pile.
fn wait_for_sheep_market(g: &mut Game, wanted: u32) {
    drive(
        g,
        |g| {
            g.public.active_player == 0
                && sheep_pile(g) >= wanted
                && g.available_spaces().contains(&Space::SheepMarket)
                && !ends_round(g, 0)
        },
        240,
    );
}

fn pasture_id(g: &Game, cells: &[usize]) -> u8 {
    g.public.players[0]
        .pastures
        .iter()
        .find(|pasture| pasture.cells.as_slice() == cells)
        .unwrap_or_else(|| panic!("pasture {cells:?} must exist"))
        .id
}

fn sheep_plan(animal: Animal, to_pastures: Vec<(u8, u32)>, discard: u32) -> AnimalPlan {
    AnimalPlan {
        animal,
        to_pastures,
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard,
        to_cards: vec![],
    }
}

fn market_action(plan: AnimalPlan) -> Action {
    Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(plan),
    }
}

// ---------------- definition and prerequisite ----------------

#[test]
fn e036_definition_carries_prerequisite_and_passive() {
    let card = e036_definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(
        card.cost,
        vec![(agricola_re_ai::model::Good::Wood, 1u32)],
        "E036 costs one wood"
    );
    assert_eq!(card.points, 2, "E036 is worth two points");
    assert_eq!(
        card.effects.len(),
        2,
        "E036 carries its printed prerequisite and its passive"
    );
    assert!(
        card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::PastureCount(1),
        }),
        "E036 requires one pasture on play"
    );
    assert!(card.effects.contains(&CardEffect::Passive {
        rule: PassiveRule::RequireEmptyPasture,
    }));
}

#[test]
fn e036_is_defined_outside_the_two_player_preset() {
    let preset = verified_basic_card_set(2).expect("2p basic preset");
    assert!(
        !preset.definitions.iter().any(|card| card.id == CARD),
        "E036 is not part of verified_basic_card_set(2)"
    );
}

#[test]
fn e036_play_is_rejected_without_a_pasture() {
    let set = CardSet {
        definitions: vec![e036_definition()],
    };
    let card = e036_definition();
    let mut player = Player::new(0, 0);
    player.supply.wood = 5;
    assert!(
        !can_play(&set, &card, &player, 1, 0),
        "E036 is rejected with zero pastures"
    );
    let mut hand = vec![CARD.to_owned()];
    assert!(
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err(),
        "E036 cannot be paid for without a pasture"
    );
    assert!(!player.played_cards.iter().any(|id| id == CARD));
    assert_eq!(player.must_have_empty_pasture, 0);
    assert_eq!(player.supply.wood, 5, "a rejected play costs nothing");

    let mut with_pasture = Player::new(0, 0);
    with_pasture.supply.wood = 5;
    with_pasture.pastures.push(Pasture {
        id: 0,
        cells: vec![2],
        animal: None,
        quantity: 0,
    });
    assert!(
        can_play(&set, &card, &with_pasture, 1, 0),
        "E036 is playable with one pasture"
    );
    let mut hand2 = vec![CARD.to_owned()];
    play(
        &set,
        &mut hand2,
        &mut with_pasture,
        CARD,
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("E036 plays with one pasture");
    assert!(with_pasture.played_cards.iter().any(|id| id == CARD));
    assert_eq!(with_pasture.must_have_empty_pasture, 1);
    assert_eq!(with_pasture.supply.wood, 4);
}

#[test]
fn e036_not_triggered_engine_play_is_rejected_with_zero_pastures() {
    let mut g = game_with_e036_in_seat0_hand();
    g.public.players[0].supply.wood = 5;
    let before_played = g.public.players[0].played_cards.clone();
    let before_save = g.save_json().expect("save");

    let err = g
        .apply(play_e036_action())
        .expect_err("E036 must be rejected with zero pastures");
    assert!(
        err.contains("prerequisite") || err.contains("cannot pay"),
        "rejection must come from the prerequisite gate, got: {err}"
    );
    assert_eq!(g.public.players[0].played_cards, before_played);
    assert_eq!(g.public.players[0].must_have_empty_pasture, 0);
    assert_eq!(g.public.players[0].supply.wood, 5);
    assert!(g.cards.hands[0].iter().any(|id| id == CARD));
    assert_eq!(
        g.public.active_player, 0,
        "a rejected play must not consume the turn"
    );
    assert_eq!(g.save_json().expect("save"), before_save);
    g.validate().expect("rejected play leaves a valid state");
}

// ---------------- effect: one pasture must stay empty ----------------

#[test]
fn e036_normal_play_keeps_one_pasture_empty_and_rejects_filling_the_last_one() {
    let mut g = game_with_e036_in_seat0_hand();
    setup_e036_with_two_pastures(&mut g);
    let a = pasture_id(&g, &PASTURE_A);
    let b = pasture_id(&g, &PASTURE_B);

    // First sheep enters the two-cell pasture; the one-cell pasture stays empty.
    wait_for_sheep_market(&mut g, 1);
    let pile = sheep_pile(&g);
    g.apply(market_action(sheep_plan(
        Animal::Sheep,
        vec![(a, 1)],
        pile - 1,
    )))
    .expect("the first sheep enters a pasture");
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(
        g.public.players[0]
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count(),
        1,
        "exactly one pasture stays empty"
    );
    g.validate()
        .expect("state with one empty pasture is valid");

    // Next legal Sheep Market turn with at least two sheep on the pile.
    wait_for_sheep_market(&mut g, 2);
    let pile = sheep_pile(&g);
    assert!(pile >= 2);

    // Illegal input: split the sheep so the last empty pasture gets animals.
    let before_save = g.save_json().expect("save");
    let err = g
        .apply(market_action(sheep_plan(
            Animal::Sheep,
            vec![(a, 1), (b, 1)],
            pile - 2,
        )))
        .expect_err("filling the last empty pasture must be rejected");
    assert!(
        err.contains("farm invariants") || err.contains("herbal garden"),
        "rejection must come from the empty-pasture rule, got: {err}"
    );
    assert_eq!(
        g.save_json().expect("save"),
        before_save,
        "the rejected placement must be atomic"
    );
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(
        g.public.players[0]
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count(),
        1
    );
    assert_eq!(
        sheep_pile(&g),
        pile,
        "the rejected placement must leave the market pile untouched"
    );
    g.validate()
        .expect("the rejected placement leaves a valid state");

    // Legal input: keep every sheep in the occupied pasture, discard the rest.
    g.apply(market_action(sheep_plan(
        Animal::Sheep,
        vec![(a, 1)],
        pile - 1,
    )))
    .expect("the legal placement keeps the empty pasture");
    let owner = &g.public.players[0];
    assert_eq!(owner.animal_count(Animal::Sheep), 2);
    assert_eq!(owner.animal_count(Animal::Boar), 0);
    assert_eq!(owner.animal_count(Animal::Cattle), 0);
    assert_eq!(
        owner
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count(),
        1,
        "the other pasture stays empty"
    );
    assert_eq!(owner.pastures.iter().map(|p| p.quantity).sum::<u32>(), 2);
    // Other seat is untouched by the owner's card and its invariant.
    assert_eq!(g.public.players[1].animal_count(Animal::Sheep), 0);
    assert_eq!(g.public.players[1].must_have_empty_pasture, 0);
    assert!(g.public.players[1].pastures.is_empty());
    g.validate()
        .expect("state after the legal placement is valid");
    check_replay(&g).expect("recorded log replays to the same state");

    let saved = g.save_json().expect("save");
    let restored = Game::load_json(&saved).expect("load");
    assert_eq!(restored.state_hash(), g.state_hash());
    assert_eq!(restored.integrity_hash(), g.integrity_hash());
    assert!(restored.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(restored.public.players[0].must_have_empty_pasture, 1);
    assert_eq!(
        restored.public.players[0]
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count(),
        1
    );
}

#[test]
fn e036_rearrangement_into_the_last_empty_pasture_is_rejected() {
    let mut g = game_with_e036_in_seat0_hand();
    setup_e036_with_two_pastures(&mut g);
    let a = pasture_id(&g, &PASTURE_A);
    let b = pasture_id(&g, &PASTURE_B);

    // Two sheep fit in the two-cell pasture, leaving the one-cell pasture empty.
    wait_for_sheep_market(&mut g, 2);
    let pile = sheep_pile(&g);
    g.apply(market_action(sheep_plan(
        Animal::Sheep,
        vec![(a, 2)],
        pile - 2,
    )))
    .expect("two sheep fit in the two-cell pasture");
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2);
    g.validate()
        .expect("state with two sheep and one empty pasture is valid");

    // Illegal rearrangement: split the pair so BOTH pastures end up stocked
    // (one sheep stays in A, one moves into the empty pasture B). With E036
    // in play no pasture may be filled while another is occupied, so this
    // must be rejected as a whole. (Vacating A completely, as a single-sheep
    // move does, is legal: one pasture is still empty.)
    let before_save = g.save_json().expect("save");
    let before_pastures = g.public.players[0].pastures.clone();
    let err = g
        .apply_free(
            0,
            FreeAction::RearrangeAnimals {
                pasture: vec![(a, Some(Animal::Sheep), 1), (b, Some(Animal::Sheep), 1)],
                stables: vec![],
                stable_extras: vec![],
                pet: None,
                cards: vec![],
            },
        )
        .expect_err("stocking the last empty pasture must be rejected");
    assert!(
        err.contains("farm invariants") || err.contains("herbal garden"),
        "rejection must come from the empty-pasture rule, got: {err}"
    );
    assert_eq!(
        g.save_json().expect("save"),
        before_save,
        "the rejected rearrangement must be atomic"
    );
    assert_eq!(g.public.players[0].pastures, before_pastures);
    assert_eq!(
        g.public.players[0]
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count(),
        1
    );
    g.validate()
        .expect("the rejected rearrangement leaves a valid state");

    // The same animals may move legally as long as the empty pasture stays empty:
    // one sheep moves into the house, the other stays in the two-cell pasture.
    g.apply_free(
        0,
        FreeAction::RearrangeAnimals {
            pasture: vec![(a, Some(Animal::Sheep), 1), (b, None, 0)],
            stables: vec![],
            stable_extras: vec![],
            pet: Some(Animal::Sheep),
            cards: vec![],
        },
    )
    .expect("a rearrangement that keeps the empty pasture is legal");
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2);
    assert_eq!(g.public.players[0].pet, Some(Animal::Sheep));
    assert_eq!(
        g.public.players[0]
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count(),
        1
    );
    g.validate()
        .expect("state after the legal rearrangement is valid");
    check_replay(&g).expect("recorded log replays to the same state");
}