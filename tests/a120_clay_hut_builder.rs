//! A120 レンガ大工 (Clay Hut Builder): the after_renovation
//! `place_on_round_spaces` card — schedule 2 clay on each of the next 5 round
//! spaces when a renovation leaves the house non-wooden, and collect the clay
//! at those round starts. Spec: data/bga-card-specs/A120.json (which the
//! recorded human decision of 2026-11-30 makes the source of truth over the
//! planning card table's `gain_resource(clay, 1)` reading), test contracts
//! `A120-normal` / `A120-round` / `A120-not-triggered`.
//!
//! The engine models both halves with
//! `CardEffect::AfterRenovationPlaceOnRoundSpaces` (placement, fired from the
//! clay-construction After scan) and the shared
//! `CardEffect::StartRoundCollectOwnRoundSpace` (collection, fired from
//! `dispatch_start_round`), both backed by `Player::round_space_deliveries`.
//!
//! The dispatcher cases drive the production dispatchers directly (the same
//! call shape `engine` uses for a renovation and for a round start); the
//! end-to-end case plays the card and renovates through the engine's own
//! action path.

use agricola_re_ai::card_events::{dispatch_after_clay_construction, dispatch_start_round};
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_basic_card_set, CardDefinition, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Config, Game, Good, House, Player, RoundSpaceDelivery, RoundSpacePayload, Space,
};
use agricola_re_ai::pending::PendingDecision;
use std::collections::{BTreeMap, BTreeSet};

const SEED: u64 = 0;

/// The set carrying only A120 (definition lookup, no deck validation).
fn a120_set() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards()
            .into_iter()
            .filter(|card| card.id == "A120")
            .collect(),
    }
}

fn a120_definition() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A120")
        .expect("A120 must be registered in the A band")
}

#[test]
fn a120_is_registered_as_a_free_occupation_with_both_halves() {
    let card = a120_definition();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.effects.len(), 3);
    assert!(matches!(
        card.effects[0],
        agricola_re_ai::cards::CardEffect::AfterRenovationPlaceOnRoundSpaces {
            good: Good::Clay,
            amount: 2,
            rounds: 5
        }
    ));
    assert!(matches!(
        card.effects[2],
        agricola_re_ai::cards::CardEffect::StartRoundCollectOwnRoundSpace
    ));
}

/// Seat 0 owns A120; `previous` is the pre-action player state (the engine's
/// renovation snapshot) and `current` the post-action one.
fn dispatch_renovation(
    set: &CardSet,
    previous: &Player,
    current_house: House,
    round: u8,
    uses_game: &mut BTreeMap<String, u32>,
) -> Player {
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0] = previous.clone();
    players[0].house = current_house;
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let used = BTreeSet::new();
    let mut pending: Option<PendingDecision> = None;
    dispatch_after_clay_construction(
        set,
        0,
        previous,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &used,
        &mut budget,
        &mut uses,
        uses_game,
        &limits,
        &mut pending,
        false,
    )
    .expect("the renovation dispatch resolves");
    assert!(pending.is_none(), "A120 never needs a decision");
    players[0].clone()
}

fn player_with_a120(house: House) -> Player {
    let mut player = Player::new(0, 0);
    player.played_cards.push("A120".to_owned());
    player.house = house;
    player
}

fn scheduled_entries(player: &Player, card_id: &str) -> Vec<(u8, Good, u32)> {
    let mut entries: Vec<(u8, Good, u32)> = player
        .round_space_deliveries
        .iter()
        .flat_map(|(round, deliveries)| {
            deliveries
                .iter()
                .filter(|delivery| delivery.card_id == card_id)
                .map(move |delivery| {
                    let payload = &delivery.payload;
                    (
                        *round,
                        match payload {
                            RoundSpacePayload::Good { good, .. } => *good,
                            _ => Good::Clay,
                        },
                        match payload {
                            RoundSpacePayload::Good { amount, .. } => *amount,
                            _ => 0,
                        },
                    )
                })
        })
        .collect();
    entries.sort_unstable();
    entries
}

fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
    scheduled_entries(player, card_id)
        .into_iter()
        .map(|(round, _, _)| round)
        .collect()
}

fn entries_of(player: &Player, card_id: &str) -> Vec<RoundSpaceDelivery> {
    player
        .round_space_deliveries
        .values()
        .flatten()
        .filter(|entry| entry.card_id == card_id)
        .cloned()
        .collect()
}

/// Run a round start for seat 0 (seat 1 holds no cards).
fn start_round(set: &CardSet, player: &Player, round: u8) -> Player {
    let mut players = vec![player.clone(), Player::new(1, 0)];
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let used = BTreeSet::new();
    let mut pending: Option<PendingDecision> = None;
    dispatch_start_round(
        set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        round,
        &used,
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .expect("the round-start dispatch resolves");
    assert!(pending.is_none(), "the collection never needs a decision");
    players[0].clone()
}

/// `A120-normal`: a wooden house that becomes clay schedules 2 clay on each
/// of the five following round spaces.
#[test]
fn a120_normal_schedules_two_clay_on_each_of_the_next_five_rounds() {
    let set = a120_set();
    let previous = player_with_a120(House::Wood);
    let player = dispatch_renovation(&set, &previous, House::Clay, 5, &mut BTreeMap::new());
    assert_eq!(player.house, House::Clay);
    assert_eq!(
        scheduled_entries(&player, "A120"),
        vec![
            (6, Good::Clay, 2),
            (7, Good::Clay, 2),
            (8, Good::Clay, 2),
            (9, Good::Clay, 2),
            (10, Good::Clay, 2),
        ],
        "rounds 6..10 each carry one A120 delivery of 2 clay"
    );
}

/// `A120-round`: each scheduled round start hands the owner its 2 clay.
#[test]
fn a120_round_start_collects_the_placed_clay() {
    let set = a120_set();
    let mut player = player_with_a120(House::Clay);
    player.schedule_round_space_delivery(
        6,
        "A120",
        agricola_re_ai::model::RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 2,
        },
    );
    player.schedule_round_space_delivery(
        7,
        "A120",
        agricola_re_ai::model::RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 2,
        },
    );

    let player = start_round(&set, &player, 6);
    assert_eq!(player.supply.clay, 2, "round 6 collects its 2 clay");
    assert_eq!(scheduled_rounds(&player, "A120"), vec![7]);

    let player = start_round(&set, &player, 7);
    assert_eq!(player.supply.clay, 4, "round 7 collects its 2 clay");
    assert!(player.round_space_deliveries.is_empty());

    // A later round start pays nothing more.
    let player = start_round(&set, &player, 8);
    assert_eq!(player.supply.clay, 4);
}

/// `A120-not-triggered`: no material change is no renovation, so nothing is
/// scheduled (the printed "木の家以外に住んだら" needs a non-wood house AFTER
/// the event).
#[test]
fn a120_not_triggered_without_a_material_change() {
    let set = a120_set();
    // A wooden house that stays wooden: the clay-construction event fires for
    // room work, but this is not a renovation.
    let previous = player_with_a120(House::Wood);
    let player = dispatch_renovation(&set, &previous, House::Wood, 5, &mut BTreeMap::new());
    assert!(player.round_space_deliveries.is_empty());
}

/// A clay house that gains rooms is not a renovation either: the material is
/// unchanged, so the spec's non-wood condition is judged against an event
/// that never changes the house.
#[test]
fn a120_not_triggered_by_room_addition_in_a_clay_house() {
    let set = a120_set();
    let previous = player_with_a120(House::Clay);
    let player = dispatch_renovation(&set, &previous, House::Clay, 5, &mut BTreeMap::new());
    assert!(player.round_space_deliveries.is_empty());
}

/// Clay -> stone does not make an already non-wood house eligible again.
#[test]
fn a120_does_not_schedule_on_the_clay_to_stone_renovation() {
    let set = a120_set();
    let previous = player_with_a120(House::Clay);
    let player = dispatch_renovation(&set, &previous, House::Stone, 5, &mut BTreeMap::new());
    assert!(scheduled_rounds(&player, "A120").is_empty());
}

/// Boundary: a round-12 renovation can only reach rounds 13 and 14; the game
/// ends there, so the later rounds are dropped rather than stored.
#[test]
fn a120_drops_rounds_past_the_last_one() {
    let set = a120_set();
    let previous = player_with_a120(House::Wood);
    let player = dispatch_renovation(&set, &previous, House::Clay, 12, &mut BTreeMap::new());
    assert_eq!(scheduled_rounds(&player, "A120"), vec![13, 14]);
}

/// Spec frequency once_per_game: the second renovation (clay -> stone) does
/// not schedule a new set of rounds.
#[test]
fn a120_schedules_only_once_per_game() {
    let set = a120_set();
    let mut uses_game = BTreeMap::new();
    let first = player_with_a120(House::Wood);
    let after_first = dispatch_renovation(&set, &first, House::Clay, 5, &mut uses_game);
    assert_eq!(scheduled_rounds(&after_first, "A120"), vec![6, 7, 8, 9, 10]);
    assert_eq!(
        uses_game.get("A120").copied(),
        Some(1),
        "once-per-game counter set"
    );

    // A second renovation in the same game (the same use ledger): no new
    // deliveries, the first set survives untouched.
    let second = dispatch_renovation(&set, &after_first, House::Stone, 6, &mut uses_game);
    assert_eq!(
        scheduled_entries(&second, "A120"),
        scheduled_entries(&after_first, "A120"),
        "the second renovation must not reschedule"
    );
}

/// Collection only takes THIS card's markers: another card's delivery on the
/// same round stays put, and the owner only gains A120's clay.
#[test]
fn a120_collection_leaves_other_cards_markers_alone() {
    let set = a120_set();
    let mut player = player_with_a120(House::Clay);
    player.supply.food = 0;
    player.schedule_round_space_delivery(
        6,
        "A120",
        agricola_re_ai::model::RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 2,
        },
    );
    player.schedule_round_space_delivery(
        6,
        "A044",
        agricola_re_ai::model::RoundSpacePayload::Good {
            good: Good::Food,
            amount: 1,
        },
    );

    let player = start_round(&set, &player, 6);
    assert_eq!(player.supply.clay, 2, "only A120's clay is collected");
    assert_eq!(player.supply.food, 0, "A044's food is not stolen");
    assert_eq!(
        entries_of(&player, "A044").len(),
        1,
        "A044's marker stays on the round space"
    );
    assert!(entries_of(&player, "A120").is_empty());
}

/// A player without the card never schedules anything.
#[test]
fn a120_requires_the_card_in_the_played_zone() {
    let set = a120_set();
    let mut previous = Player::new(0, 0);
    previous.house = House::Wood;
    let player = dispatch_renovation(&set, &previous, House::Clay, 5, &mut BTreeMap::new());
    assert!(player.round_space_deliveries.is_empty());
}

// ----- engine end-to-end ---------------------------------------------------

/// A two-player game whose first seat starts with A120 in hand (the card is
/// registered in the A band and kept out of the A/B preset).
fn game_with_a120(seed: u64) -> (Game, Vec<Vec<String>>) {
    let mut definitions = verified_basic_card_set(2).expect("basic set").definitions;
    definitions.push(a120_definition());
    let card_set = CardSet { definitions };
    let mut occupations = vec!["A120".to_owned()];
    occupations.extend(
        card_set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "A120")
            .map(|card| card.id.clone()),
    );
    let mut minors = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect::<Vec<_>>();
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
    let game = Game::with_cards_and_hands_with_start_player(config, card_set, hands.clone(), 0)
        .expect("the A120 game must build");
    (game, hands)
}

fn apply0(game: &mut Game, space: Space, detail: Detail) {
    let player = game.public.active_player;
    let round = game.public.round;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("round {round} player {player} {space:?} must be legal: {e}"));
}

fn none() -> Detail {
    Detail::None
}

fn fillers(game: &mut Game, spaces: [Space; 4]) {
    for space in spaces {
        apply0(game, space, none());
    }
}

/// Close a round that already has one worker placed: the three remaining
/// workers go to the given spaces in engine turn order.
fn close_round(game: &mut Game, spaces: [Space; 3]) {
    for space in spaces {
        apply0(game, space, none());
    }
}

fn engine_scheduled_rounds(game: &Game, card_id: &str) -> Vec<u8> {
    let mut rounds: Vec<u8> = game.public.players[0]
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == card_id))
        .map(|(round, _)| *round)
        .collect();
    rounds.sort_unstable();
    rounds
}

/// Full engine path, every change through a legal action: seat 0 plays A120
/// on the Lessons space in round 1, gathers the renovation materials, and
/// renovates wood -> clay on the House Redevelopment space (seed 0 reveals it
/// in round 11). A120 schedules rounds 12/13/14 (rounds 15+ are past the last
/// one), and each of those round starts hands the owner 2 clay. The whole
/// play survives a save/load and replays identically.
#[test]
fn a120_engine_renovation_collects_clay_over_five_round_starts() {
    let (mut game, hands) = game_with_a120(SEED);
    assert_eq!(game.public.round, 1);

    // Round 1: seat 0 plays A120 (no printed cost) on the Lessons space.
    // The remaining workers close the round with accumulations.
    apply0(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A120".to_owned(),
        },
    );
    assert_eq!(game.public.players[0].played_cards, &["A120"]);
    apply0(&mut game, Space::Forest, none());
    apply0(&mut game, Space::ClayPit, none());
    apply0(&mut game, Space::ReedBank, none());
    assert_eq!(game.public.round, 2, "round 1 closed");

    // Rounds 2 and 3: seat 0's two actions each round are the clay and reed
    // spaces, so the wood -> clay payment (2 clay, 1 reed) is affordable long
    // before the House Redevelopment round arrives.
    fillers(
        &mut game,
        [
            Space::Forest,
            Space::ReedBank,
            Space::GrainSeeds,
            Space::ClayPit,
        ],
    );
    assert_eq!(game.public.round, 3);
    fillers(
        &mut game,
        [
            Space::ClayPit,
            Space::GrainSeeds,
            Space::ReedBank,
            Space::Forest,
        ],
    );
    assert_eq!(game.public.round, 4);
    let stock = game.public.players[0].supply.clone();
    assert!(
        stock.clay >= 2 && stock.reed >= 1,
        "materials for the renovation: {stock:?}"
    );
    assert!(game.public.players[0].round_space_deliveries.is_empty());

    // Rounds 4..10: close each round with the filler set until the House
    // Redevelopment space is on the board (seed 0: round 11).
    for round in 4..=10 {
        assert_eq!(game.public.round, round, "round {round} must be open");
        fillers(
            &mut game,
            [
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::GrainSeeds,
            ],
        );
        assert!(
            game.public.players[0].round_space_deliveries.is_empty(),
            "nothing schedules before the renovation"
        );
    }
    assert_eq!(game.public.round, 11, "House Redevelopment is revealed");
    assert!(
        game.legal_spaces().contains(&Space::HouseRedevelopment),
        "the House Redevelopment space must be usable this round"
    );

    // Round 11: seat 0 renovates wood -> clay (2 clay + 1 reed). A120 fires
    // from the post-action clay-construction scan and schedules the five
    // following rounds, of which 12/13/14 exist.
    let clay_before = game.public.players[0].supply.clay;
    let reed_before = game.public.players[0].supply.reed;
    apply0(
        &mut game,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    let player = &game.public.players[0];
    assert_eq!(player.house, House::Clay);
    assert_eq!(player.supply.clay, clay_before - 2, "2 clay paid");
    assert_eq!(player.supply.reed, reed_before - 1, "1 reed paid");
    assert_eq!(
        engine_scheduled_rounds(&game, "A120"),
        vec![12, 13, 14],
        "rounds 12..14 carry 2 clay each; 15/16 are past the last round"
    );
    // Close round 11 with the three remaining workers; seat 0's own second
    // action is the wood space, so its clay stock is exactly the payment and
    // the collection.
    close_round(&mut game, [Space::ClayPit, Space::Forest, Space::ReedBank]);

    // Round 12 opens and collects the first 2 clay. The surviving schedule
    // and the clay survive a save/load with both hashes intact.
    assert_eq!(game.public.round, 12);
    let clay_after_12 = game.public.players[0].supply.clay;
    assert_eq!(
        clay_after_12,
        clay_before - 2 + 2,
        "round 12 collected 2 clay"
    );
    assert_eq!(engine_scheduled_rounds(&game, "A120"), vec![13, 14]);
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.public.players[0].supply.clay, clay_after_12);
    assert_eq!(engine_scheduled_rounds(&loaded, "A120"), vec![13, 14]);
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.integrity_hash(), game.integrity_hash());
    game.validate().expect("the state stays valid");

    // Round 13 collects the second 2 clay, round 14 the third.
    fillers(
        &mut game,
        [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ],
    );
    assert_eq!(game.public.round, 13);
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_after_12 + 2,
        "round 13 collected 2 clay"
    );
    fillers(
        &mut game,
        [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ],
    );
    assert_eq!(game.public.round, 14);
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_after_12 + 4,
        "round 14 collected 2 clay"
    );
    assert!(game.public.players[0].round_space_deliveries.is_empty());

    // Replay from the event log reconstructs the same state: the renovation
    // fires the schedule once and no collection is doubled.
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("replay");
    assert_eq!(replay.public, game.public);
    assert_eq!(replay.integrity_hash(), game.integrity_hash());
}

#[test]
fn a120_engine_late_play_schedules_from_the_current_round_and_replays() {
    let (mut game, _) = game_with_a120(SEED);
    for _ in 1..11 {
        fillers(
            &mut game,
            [
                Space::ClayPit,
                Space::Forest,
                Space::ReedBank,
                Space::GrainSeeds,
            ],
        );
    }
    apply0(
        &mut game,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(game.public.players[0].house, House::Clay);
    assert!(engine_scheduled_rounds(&game, "A120").is_empty());
    apply0(&mut game, Space::Forest, Detail::None);
    let clay = game.public.players[0].supply.clay;
    apply0(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A120".into(),
        },
    );
    assert_eq!(game.public.players[0].supply.clay, clay);
    assert_eq!(engine_scheduled_rounds(&game, "A120"), vec![12, 13, 14]);
    assert!(game.public.players[1].round_space_deliveries.is_empty());
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
    apply0(&mut game, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 12);
    assert_eq!(game.public.players[0].supply.clay, clay + 2);
    assert_eq!(engine_scheduled_rounds(&game, "A120"), vec![13, 14]);
}

#[test]
fn a120_on_play_checks_house_and_only_creates_future_slots() {
    let set = a120_set();
    for (house, round, expected) in [
        (House::Wood, 5, vec![]),
        (House::Clay, 5, vec![6, 7, 8, 9, 10]),
        (House::Stone, 12, vec![13, 14]),
        (House::Stone, 14, vec![]),
    ] {
        let mut players = vec![player_with_a120(house), Player::new(1, 0)];
        agricola_re_ai::card_events::dispatch_play(
            &set,
            0,
            "A120",
            0,
            &mut Default::default(),
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            round,
            &BTreeSet::new(),
            &mut 64,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut None,
            false,
        )
        .unwrap();
        assert_eq!(scheduled_rounds(&players[0], "A120"), expected);
        assert!(players[1].round_space_deliveries.is_empty());
    }
}
