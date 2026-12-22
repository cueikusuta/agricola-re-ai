//! t_c25d2ed5 未来ラウンドスペース配置（トリガー連動型）章のテスト。
//!
//! Covers the six trigger-based `place_on_round_spaces` cards this chapter
//! implements:
//! - A043 堆肥 / A074 厩の木: own-turn stable build (1+ stables = ONE event)
//!   places food / wood on the next 3 round spaces.
//! - A046 蹄ナイフ: every owner use of the Sheep Market places food on the
//!   next 2 round spaces.
//! - C043 農舎: every major improvement build places food on the next 3.
//! - C045 シチュー: every Day Laborer use places food on the next 4.
//! - D147 罠づくり: every Day Laborer use places food / food / boar on the
//!   next 3 round spaces, in that order (the boar rides the new
//!   `RoundSpacePayload::Animal` payload).
//!
//! Every case drives the production dispatchers the engine's post-work chain
//! uses (`dispatch_after_worker_with_previous` with the pre-action snapshot
//! the build-path detection reads), plus end-to-end engine cases through
//! `Game::apply` for the stable-build, day-laborer and collection paths.
//! Stacking (repeat triggers accumulate on the same future round space) and
//! the round-14 boundary are pinned here too.

use agricola_re_ai::card_events::dispatch_after_worker_with_previous;
use agricola_re_ai::cards::{
    CardDefinition, CardEffect, CardKind, CardSet, CardState, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Animal, Config, Game, Good, Improvement, Player, RoundSpacePayload, Space,
};
use std::collections::{BTreeMap, BTreeSet};

const CHAPTER_MINORS: [&str; 5] = ["A043", "A046", "A074", "C043", "C045"];
const CHAPTER_OCCS: [&str; 1] = ["D147"];

fn chapter_cards() -> Vec<CardDefinition> {
    let mut cards = agricola_re_ai::cards::verified_band_a_cards();
    cards.extend(agricola_re_ai::cards::verified_band_c_cards());
    cards.extend(agricola_re_ai::cards::verified_band_d_cards());
    cards
        .into_iter()
        .filter(|card| {
            CHAPTER_MINORS.contains(&card.id.as_str()) || CHAPTER_OCCS.contains(&card.id.as_str())
        })
        .collect()
}

fn chapter_definition(id: &str) -> CardDefinition {
    chapter_cards()
        .into_iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must be registered in its band"))
}

/// The chapter cards plus enough filler to satisfy `CardSet::validate`'s
/// seven-cards-per-kind-per-player floor at two players.
fn chapter_set() -> CardSet {
    let mut definitions = chapter_cards();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("C25_FILLER_{kind:?}_{index}"),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet { definitions }
}

/// A two-player game whose first seat starts with the whole chapter in hand
/// (my minors first, D147 first among the occupations).
fn game_with_chapter(seed: u64) -> Game {
    let mut definitions = agricola_re_ai::cards::verified_basic_card_set(2)
        .expect("basic set")
        .definitions;
    definitions.extend(chapter_cards());
    let card_set = CardSet { definitions };
    let mut occupations = vec![CHAPTER_OCCS[0].to_owned()];
    occupations.extend(
        card_set
            .definitions
            .iter()
            .filter(|card| {
                card.kind == CardKind::Occupation && !CHAPTER_OCCS.contains(&card.id.as_str())
            })
            .map(|card| card.id.clone()),
    );
    let mut minors = CHAPTER_MINORS
        .iter()
        .map(|id| (*id).to_owned())
        .collect::<Vec<_>>();
    minors.extend(
        card_set
            .definitions
            .iter()
            .filter(|card| {
                card.kind == CardKind::MinorImprovement
                    && !CHAPTER_MINORS.contains(&card.id.as_str())
            })
            .map(|card| card.id.clone()),
    );
    occupations.truncate(14);
    minors.truncate(14);
    let mut hands = vec![occupations[..7].to_vec(), occupations[7..14].to_vec()];
    hands[0].extend(minors[..7].iter().cloned());
    hands[1].extend(minors[7..14].iter().cloned());
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    Game::with_cards_and_hands_with_start_player(config, card_set, hands, 0)
        .expect("the chapter game must build")
}

/// Resolve the after-worker phase for `played` on `space`, with the
/// pre-action player snapshot the engine's post-work chain threads. Returns
/// the card owner's post-dispatch state.
fn resolve_worker(
    space: Space,
    played: &[&str],
    previous: Option<&Player>,
    round: u8,
    current: Player,
) -> Player {
    let set = chapter_set();
    let mut players = vec![current, Player::new(1, 0)];
    players[0].played_cards = played.iter().map(|s| (*s).to_owned()).collect();
    let mut cards = CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let used: BTreeSet<Space> = BTreeSet::new();
    let mut accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well_schedule = BTreeMap::new();
    dispatch_after_worker_with_previous(
        &set,
        0,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false,
        &mut well_schedule,
        previous.cloned().map(|mut before| {
            before.played_cards = played.iter().map(|s| (*s).to_owned()).collect();
            before
        }),
        None,
        None,
        1,
        vec![],
    )
    .expect("after-worker dispatch must succeed");
    assert!(pending.is_none(), "no decision is expected in this chapter");
    players.remove(0)
}

/// The deliveries `card_id` holds per round: (round, [(good, amount)...]).
fn deliveries_of(player: &Player, card_id: &str) -> Vec<(u8, Vec<(String, u32)>)> {
    let mut rounds: Vec<(u8, Vec<(String, u32)>)> = player
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == card_id))
        .map(|(round, entries)| {
            (
                *round,
                entries
                    .iter()
                    .filter(|entry| entry.card_id == card_id)
                    .map(|entry| match entry.payload {
                        RoundSpacePayload::Good { good, amount } => (format!("{good:?}"), amount),
                        RoundSpacePayload::Animal { animal, amount } => {
                            (format!("{animal:?}"), amount)
                        }
                        _ => ("<other>".to_owned(), 0),
                    })
                    .collect(),
            )
        })
        .collect();
    rounds.sort_by_key(|(round, _)| *round);
    rounds
}

fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
    deliveries_of(player, card_id)
        .into_iter()
        .map(|(round, _)| round)
        .collect()
}

fn count_entries(player: &Player, round: u8, card_id: &str) -> usize {
    player
        .round_space_deliveries
        .get(&round)
        .map(|entries| entries.iter().filter(|e| e.card_id == card_id).count())
        .unwrap_or(0)
}

/// A player standing on `stables` built stables on the given farm cells.
fn player_with_stables(stables: &[usize]) -> Player {
    let mut p = Player::new(0, 0);
    for &cell in stables {
        p.farm[cell].stable = true;
    }
    p
}

// ---------------------------------------------------------------------------
// Definitions
// ---------------------------------------------------------------------------

#[test]
fn chapter_definitions_match_the_specs() {
    let a043 = chapter_definition("A043");
    assert_eq!(a043.kind, CardKind::MinorImprovement);
    assert!(a043.cost.is_empty());
    assert_eq!(a043.points, 0);
    assert!(matches!(
        &a043.effects[..],
        [
            CardEffect::AfterStableBuildPlaceOnRoundSpaces {
                good: Good::Food,
                amount: 1,
                rounds: 3,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ]
    ));

    let a046 = chapter_definition("A046");
    assert_eq!(a046.cost, vec![(Good::Wood, 1)]);
    assert!(matches!(
        &a046.effects[..],
        [
            CardEffect::Prerequisite { .. },
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces,
                targets: agricola_re_ai::cards::RoundSpaceTargets::Offsets(offsets),
                ..
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ] if spaces == &[Space::SheepMarket] && offsets == &[1, 2]
    ));

    let a074 = chapter_definition("A074");
    assert_eq!(a074.cost, vec![(Good::Wood, 1)]);
    assert!(matches!(
        &a074.effects[..],
        [
            CardEffect::AfterStableBuildPlaceOnRoundSpaces {
                good: Good::Wood,
                amount: 1,
                rounds: 3,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ]
    ));

    let c043 = chapter_definition("C043");
    assert_eq!(c043.cost, vec![(Good::Clay, 1), (Good::Reed, 1)]);
    assert_eq!(c043.points, 1);
    assert!(matches!(
        &c043.effects[..],
        [
            CardEffect::AfterMajorImprovementPlaceOnRoundSpaces {
                good: Good::Food,
                amount: 1,
                rounds: 3,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ]
    ));

    let c045 = chapter_definition("C045");
    assert_eq!(c045.cost, vec![(Good::Clay, 1)]);
    assert!(matches!(
        &c045.effects[..],
        [
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces,
                targets: agricola_re_ai::cards::RoundSpaceTargets::Offsets(offsets),
                ..
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ] if spaces == &[Space::DayLaborer] && offsets == &[1, 2, 3, 4]
    ));

    let d147 = chapter_definition("D147");
    assert_eq!(d147.kind, CardKind::Occupation);
    assert!(d147.cost.is_empty());
    let CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { payloads, .. } = &d147.effects[0] else {
        panic!("D147 effect 0 must be the placement");
    };
    assert_eq!(payloads.len(), 3);
    assert!(matches!(
        payloads[0],
        RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        }
    ));
    assert!(matches!(
        payloads[2],
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1,
        }
    ));
    assert!(matches!(
        d147.effects[1],
        CardEffect::StartRoundCollectOwnRoundSpace
    ));
}

// ---------------------------------------------------------------------------
// A043 / A074: stable builds (1手番に厩1軒以上 — 複数建てても1回)
// ---------------------------------------------------------------------------

#[test]
fn a043_two_stables_in_one_action_place_food_once_per_round() {
    let previous = player_with_stables(&[]);
    let current = player_with_stables(&[1, 6]);
    let p = resolve_worker(Space::FarmExpansion, &["A043"], Some(&previous), 5, current);
    let delivered = deliveries_of(&p, "A043");
    assert_eq!(
        delivered,
        vec![
            (6, vec![("Food".to_owned(), 1)]),
            (7, vec![("Food".to_owned(), 1)]),
            (8, vec![("Food".to_owned(), 1)]),
        ],
        "building several stables in one action is still ONE placement event"
    );
}

#[test]
fn a074_places_wood_and_a043_stacks_on_the_same_rounds() {
    let previous = player_with_stables(&[]);
    let current = player_with_stables(&[1]);
    let p = resolve_worker(
        Space::FarmExpansion,
        &["A043", "A074"],
        Some(&previous),
        5,
        current,
    );
    assert_eq!(
        deliveries_of(&p, "A043"),
        vec![
            (6, vec![("Food".to_owned(), 1)]),
            (7, vec![("Food".to_owned(), 1)]),
            (8, vec![("Food".to_owned(), 1)]),
        ]
    );
    assert_eq!(
        deliveries_of(&p, "A074"),
        vec![
            (6, vec![("Wood".to_owned(), 1)]),
            (7, vec![("Wood".to_owned(), 1)]),
            (8, vec![("Wood".to_owned(), 1)]),
        ]
    );
    // The two cards' entries coexist on every shared round (per-card marker
    // separation; nothing consumes the other's payload).
    assert_eq!(count_entries(&p, 6, "A043"), 1);
    assert_eq!(count_entries(&p, 6, "A074"), 1);
}

#[test]
fn a043_repeat_builds_accumulate_on_the_same_future_round() {
    // First build in round 5 schedules rounds 6..8; a second build in round 7
    // (a later turn) adds another food on rounds 8..10, so round 8 carries two.
    let previous = player_with_stables(&[]);
    let current = player_with_stables(&[1]);
    let after_first = resolve_worker(Space::FarmExpansion, &["A043"], Some(&previous), 5, current);
    assert_eq!(count_entries(&after_first, 8, "A043"), 1);

    let previous2 = player_with_stables(&[]);
    let after_second = resolve_worker(
        Space::FarmExpansion,
        &["A043"],
        Some(&previous2),
        7,
        after_first.clone(),
    );
    assert_eq!(count_entries(&after_second, 8, "A043"), 2, "stacking");
    assert_eq!(count_entries(&after_second, 10, "A043"), 1);
    // The first build's round-7 entry survives untouched (its round has not
    // started in this dispatcher-level check).
    assert_eq!(count_entries(&after_second, 7, "A043"), 1);
}

#[test]
fn a043_rooms_only_and_no_snapshot_place_nothing() {
    // A build action that adds NO stable (rooms only) does not fire.
    let mut previous = player_with_stables(&[]);
    let mut current = player_with_stables(&[]);
    current.farm[1].tile = agricola_re_ai::model::Tile::Room;
    previous.farm[1].tile = agricola_re_ai::model::Tile::Empty;
    let p = resolve_worker(Space::FarmExpansion, &["A043"], Some(&previous), 5, current);
    assert!(
        deliveries_of(&p, "A043").is_empty(),
        "a rooms-only action is not a stable build"
    );

    // A dispatcher path without a pre-action snapshot fails closed.
    let p = resolve_worker(
        Space::FarmExpansion,
        &["A043"],
        None,
        5,
        player_with_stables(&[1]),
    );
    assert!(
        deliveries_of(&p, "A043").is_empty(),
        "missing snapshot must never schedule"
    );

    // An action with no build delta at all (identical before/after state)
    // never fires, whatever the space is.
    let same = player_with_stables(&[1]);
    let p = resolve_worker(Space::DayLaborer, &["A043"], Some(&same), 5, same.clone());
    assert!(deliveries_of(&p, "A043").is_empty());
}

#[test]
fn stable_builds_past_the_last_round_are_dropped() {
    // Round 13: only round 14 remains.
    let p = resolve_worker(
        Space::FarmExpansion,
        &["A043"],
        Some(&player_with_stables(&[])),
        13,
        player_with_stables(&[1]),
    );
    assert_eq!(
        deliveries_of(&p, "A043")
            .iter()
            .map(|(r, _)| *r)
            .collect::<Vec<_>>(),
        vec![14]
    );
    // Round 14: the last round — nothing left to schedule.
    let p = resolve_worker(
        Space::FarmExpansion,
        &["A043"],
        Some(&player_with_stables(&[])),
        14,
        player_with_stables(&[1]),
    );
    assert!(deliveries_of(&p, "A043").is_empty());
}

// ---------------------------------------------------------------------------
// A046: Sheep Market use (every use)
// ---------------------------------------------------------------------------

#[test]
fn a046_every_sheep_market_use_places_food_on_the_next_two_rounds() {
    let p = resolve_worker(Space::SheepMarket, &["A046"], None, 8, Player::new(0, 0));
    assert_eq!(
        deliveries_of(&p, "A046"),
        vec![
            (9, vec![("Food".to_owned(), 1)]),
            (10, vec![("Food".to_owned(), 1)]),
        ]
    );
    // A second use in round 9 (the space is cumulative; each use counts)
    // stacks one more food on round 10.
    let p = resolve_worker(Space::SheepMarket, &["A046"], None, 9, p);
    assert_eq!(count_entries(&p, 10, "A046"), 2, "repeat uses accumulate");
    assert_eq!(count_entries(&p, 11, "A046"), 1);

    // Other spaces never fire the card.
    let p = resolve_worker(Space::Forest, &["A046"], None, 8, Player::new(0, 0));
    assert!(deliveries_of(&p, "A046").is_empty());
}

// ---------------------------------------------------------------------------
// C043: major improvement builds
// ---------------------------------------------------------------------------

#[test]
fn c043_major_improvement_purchase_places_food_on_the_next_three_rounds() {
    let previous = Player::new(0, 0);
    let mut current = Player::new(0, 0);
    current.improvements.push(Improvement::Fireplace2);
    let first = resolve_worker(
        Space::MajorImprovement,
        &["C043"],
        Some(&previous),
        5,
        current,
    );
    assert_eq!(
        deliveries_of(&first, "C043"),
        vec![
            (6, vec![("Food".to_owned(), 1)]),
            (7, vec![("Food".to_owned(), 1)]),
            (8, vec![("Food".to_owned(), 1)]),
        ]
    );

    // An action that buys nothing (improvement count unchanged) does not fire.
    let p = resolve_worker(
        Space::MajorImprovement,
        &["C043"],
        Some(&previous),
        5,
        Player::new(0, 0),
    );
    assert!(deliveries_of(&p, "C043").is_empty());

    // A second major improvement stacks another food on the shared rounds:
    // the second purchase (round 6, Fireplace2 -> Fireplace3) is applied on
    // top of the first result, so rounds 7/8 carry two entries.
    let mut before_second = Player::new(0, 0);
    before_second.improvements.push(Improvement::Fireplace2);
    let mut second = first.clone();
    second.improvements.push(Improvement::Fireplace3);
    let p = resolve_worker(
        Space::MajorImprovement,
        &["C043"],
        Some(&before_second),
        6,
        second,
    );
    assert_eq!(count_entries(&p, 7, "C043"), 2, "second build stacks");
    assert_eq!(count_entries(&p, 8, "C043"), 2);
    assert_eq!(count_entries(&p, 9, "C043"), 1);
}

// ---------------------------------------------------------------------------
// C045 / D147: Day Laborer use (every use)
// ---------------------------------------------------------------------------

#[test]
fn c045_every_day_laborer_use_places_food_on_the_next_four_rounds() {
    let p = resolve_worker(Space::DayLaborer, &["C045"], None, 5, Player::new(0, 0));
    assert_eq!(
        deliveries_of(&p, "C045"),
        vec![
            (6, vec![("Food".to_owned(), 1)]),
            (7, vec![("Food".to_owned(), 1)]),
            (8, vec![("Food".to_owned(), 1)]),
            (9, vec![("Food".to_owned(), 1)]),
        ]
    );
    // Every use counts: a second use stacks.
    let p = resolve_worker(Space::DayLaborer, &["C045"], None, 6, p);
    assert_eq!(count_entries(&p, 8, "C045"), 2);

    // Other spaces never fire the card.
    let p = resolve_worker(Space::Fishing, &["C045"], None, 5, Player::new(0, 0));
    assert!(deliveries_of(&p, "C045").is_empty());
}

#[test]
fn d147_places_food_food_boar_in_order_on_the_next_three_rounds() {
    let p = resolve_worker(Space::DayLaborer, &["D147"], None, 5, Player::new(0, 0));
    let delivered = deliveries_of(&p, "D147");
    assert_eq!(
        delivered,
        vec![
            (6, vec![("Food".to_owned(), 1)]),
            (7, vec![("Food".to_owned(), 1)]),
            (8, vec![("Boar".to_owned(), 1)]),
        ],
        "food, food, boar — 順に"
    );
    // Every use counts: a second use stacks food on the shared round 7.
    let p = resolve_worker(Space::DayLaborer, &["D147"], None, 6, p);
    assert_eq!(count_entries(&p, 7, "D147"), 2);
}

// ---------------------------------------------------------------------------
// Engine end-to-end: real action path, real round-start collection
// ---------------------------------------------------------------------------

fn apply0(game: &mut Game, space: Space, detail: Detail) {
    let player = game.public.active_player;
    let round = game.public.round;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("round {round} player {player} {space:?} must be legal: {e}"));
}

/// Close the open round: the remaining workers (in engine turn order) take
/// the given spaces.
fn close_round(game: &mut Game, spaces: &[Space]) {
    for &space in spaces {
        apply0(game, space, Detail::None);
    }
}

#[test]
fn a043_a074_engine_build_places_once_and_collects_at_round_starts() {
    let mut game = game_with_chapter(0);
    assert_eq!(game.public.round, 1);

    // Round 1: seat 0 plays A043 (no cost) on the MeetingPlace; the remaining
    // three workers (s1, s0, s1) fill the round.
    apply0(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A043".to_owned(),
        },
    );
    close_round(
        &mut game,
        &[Space::DayLaborer, Space::ClayPit, Space::Forest],
    );
    assert_eq!(game.public.round, 2);
    assert!(deliveries_of(&game.public.players[0], "A043").is_empty());

    // Round 2: seat 0 plays A074 (1 wood), seat 1 fills, then seat 0 builds
    // TWO stables on FarmExpansion (4 wood) — one build event for both cards.
    let start_food = game.public.players[0].supply.food;
    game.public.players[0].supply.wood = 5;
    apply0(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A074".to_owned(),
        },
    );
    close_round(&mut game, &[Space::ReedBank]);
    apply0(
        &mut game,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![],
            stables: vec![1, 6],
        },
    );
    close_round(&mut game, &[Space::DayLaborer]);

    // Round 3 started: each card collected exactly once, and building two
    // stables was still ONE placement event (1 food + 1 wood).
    let p = &game.public.players[0];
    assert_eq!(
        p.supply.food,
        start_food + 1,
        "A043 collected 1 food at round 3"
    );
    assert_eq!(
        p.supply.wood, 1,
        "5 - 1 (A074 cost) - 4 (stables) + 1 (A074 collected)"
    );
    assert_eq!(count_entries(p, 4, "A043"), 1, "round 4 delivery remains");
    assert_eq!(count_entries(p, 4, "A074"), 1);
    assert_eq!(count_entries(p, 5, "A043"), 1);
    assert_eq!(count_entries(p, 5, "A074"), 1);
    assert_eq!(
        count_entries(p, 3, "A043"),
        0,
        "the round-start collection consumed the round 3 entries"
    );

    // Round 3 fills (s0, s1, s0, s1) — round 4 opens and collects again. The
    // first three fillers grant no wood and no food to seat 0, so the exact
    // round-boundary delta is measurable across the last filler.
    apply0(&mut game, Space::DayLaborer, Detail::None);
    apply0(&mut game, Space::ClayPit, Detail::None);
    apply0(&mut game, Space::ReedBank, Detail::None);
    let (food3, wood3) = {
        let p = &game.public.players[0];
        (p.supply.food, p.supply.wood)
    };
    apply0(&mut game, Space::GrainSeeds, Detail::None);
    let p = &game.public.players[0];
    assert_eq!(p.supply.food, food3 + 1, "A043 collected at round 4");
    assert_eq!(p.supply.wood, wood3 + 1, "A074 collected at round 4");
    assert_eq!(count_entries(p, 5, "A043"), 1, "round 5 remains");
    assert_eq!(count_entries(p, 5, "A074"), 1);
}

#[test]
fn c045_engine_day_laborer_places_food_for_the_next_four_rounds() {
    let mut game = game_with_chapter(0);
    // Round 1: seat 0 plays C045 (1 clay) on the MeetingPlace.
    game.public.players[0].supply.clay = 1;
    apply0(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "C045".to_owned(),
        },
    );
    close_round(
        &mut game,
        &[Space::DayLaborer, Space::ClayPit, Space::Forest],
    );
    assert_eq!(game.public.round, 2);
    assert!(
        deliveries_of(&game.public.players[0], "C045").is_empty(),
        "playing the card alone does not place"
    );

    // Round 2: seat 0 uses Day Laborer (the base space is reusable every
    // round) — C045 schedules food on rounds 3..6.
    apply0(&mut game, Space::DayLaborer, Detail::None);
    let p = &game.public.players[0];
    assert_eq!(scheduled_rounds(p, "C045"), vec![3, 4, 5, 6]);
}

#[test]
fn d147_engine_day_laborer_boar_lands_on_the_farm_at_round_start() {
    let mut game = game_with_chapter(0);
    // Round 1: seat 0 plays D147 (occupation, no cost) on the Lessons space.
    apply0(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D147".to_owned(),
        },
    );
    close_round(
        &mut game,
        &[Space::DayLaborer, Space::ClayPit, Space::Forest],
    );
    assert_eq!(game.public.round, 2);
    assert!(deliveries_of(&game.public.players[0], "D147").is_empty());

    // Round 2: seat 0 uses Day Laborer -> food on 3/4, boar on 5.
    apply0(&mut game, Space::DayLaborer, Detail::None);
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "D147"),
        vec![3, 4, 5]
    );
    close_round(&mut game, &[Space::Forest, Space::Fishing, Space::ClayPit]);

    // Round 3 started: the first food was collected; the boar waits on the
    // round 5 space.
    let p = &game.public.players[0];
    assert_eq!(p.pet, None, "only the round 5 boar is pending");
    assert_eq!(count_entries(p, 4, "D147"), 1);
    assert_eq!(count_entries(p, 5, "D147"), 1);

    // Rounds 3 and 4 fill (round 4 is a harvest round — the engine's feeding
    // pays from the stocked food).
    close_round(
        &mut game,
        &[
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
            Space::GrainSeeds,
        ],
    );
    assert_eq!(game.public.round, 4);
    close_round(
        &mut game,
        &[
            Space::Forest,
            Space::Fishing,
            Space::ClayPit,
            Space::GrainSeeds,
        ],
    );

    // Round 5 started: the boar lands via the auto plan (no pasture and no
    // empty stable -> the pet slot keeps exactly one).
    let p = &game.public.players[0];
    assert_eq!(p.pet, Some(Animal::Boar), "the round-start boar was placed");
    assert_eq!(
        count_entries(p, 5, "D147"),
        0,
        "the collection consumed the boar delivery"
    );
    assert!(
        p.round_space_deliveries.is_empty(),
        "the whole schedule is consumed"
    );
}
