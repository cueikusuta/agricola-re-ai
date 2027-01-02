//! C049 ビール屋台 (Beer Stall): the Web canonical path for the printed
//! feeding exchange.
//!
//! Printed text (data/bga-card-base-ledger.csv row C049, card_text):
//! 「各収穫の食料供給フェイズで、柵で囲まれていない空の厩1つにつき、
//! 小麦1を食料5に交換できる。」
//!
//! Contract cases: `C049-empty-stable-wheat-for-food` (the exchange itself) and
//! `C049-legal-play` (the card is playable for its printed cost).
//!
//! The engine already settles `FeedingPlan::c049_buys` (src/harvest.rs,
//! `c049_unfenced_empty_stables`), but before this file the ordinary Web
//! feeding form had no control for it, so a human owner always submitted the
//! default decline. These cases drive the real Web session (`web::Session`,
//! the same object `/api/state`, `/api/play` and `/api/harvest` serve):
//!
//! * the offer (`feeding_hints.c049_buys_max`) appears only for the owner,
//!   only with an empty stable outside fences, and never above the grain on
//!   hand;
//! * the answer (`c049_buys` in the `/api/harvest` feeding payload) settles
//!   1 grain for 5 food per unit before the meal is paid;
//! * the breeding-phase preview equals the settled state, and a save →
//!   restore → logged-action replay reproduces it.
//!
//! Every precondition below is built by ordinary actions on a real two-player
//! deal (Forest / Meeting Place / Farm Expansion / Grain Seeds / Day Laborer /
//! Fencing / Sheep Market). Base spaces carry the table; the round cards used
//! (Fencing, Sheep Market) are stage-one cards, all revealed by round 4. No
//! supply, stable or card is injected directly into the farm, and no synthetic
//! test card is used. The occupied-stable table reads the Sheep Market
//! accumulation from the game and places the whole take legally (one sheep
//! into a stable, the rest discarded) instead of assuming a count. The
//! one-predicate case (`c049_counts_only_empty_stables_outside_fences`)
//! additionally exercises the shared counter itself on single farm cells.

use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::harvest::{c049_unfenced_empty_stables, FeedingPlan, SimpleHarvestDetails};
use agricola_re_ai::model::{Animal, Cell, Config, Game, Player, Space, Tile};
use agricola_re_ai::web::Session;
use serde_json::{json, Value};

const CARD: &str = "C049";
/// Two adults at the revised edition's 2 food each: the meal paid after the
/// C049 exchange in every scenario below.
const MEAL: u32 = 4;

/// Progress notes for CI triage. GitHub parses `::notice` lines from the test
/// output and keeps them as annotations, so a failing case reports how far it
/// got without changing any workflow file.
fn note(step: &str) {
    println!("::notice title=C049:: {step}");
}

fn config() -> Config {
    Config {
        players: 2,
        seed: 49,
        additional_action_space_enabled: false,
    }
}

/// A normal two-player deal from the default card pool with C049 dealt into
/// seat 0's hand and seat 0 as the starting player.
fn dealt_game() -> Game {
    let set = card_set_for_game(2, true);
    assert!(
        set.definition(CARD).is_some(),
        "C049 must come from the default 2-player pool"
    );
    let mut hands: Vec<Vec<String>> = vec![vec![CARD.to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(config(), set, hands, 0)
        .expect("a valid two-player deal with C049")
}

fn place(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    if game.public.active_player != seat {
        note(&format!("seat {seat} is not active before {space:?}"));
    }
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must be the active player before {space:?}"
    );
    if let Err(error) = game.apply(Action { space, detail }) {
        // The engine's own message is the useful part of a failed placement, so
        // it goes out as an annotation before the panic.
        note(&format!("seat {seat} on {space:?} failed: {error}"));
        panic!("seat {seat} on {space:?} failed: {error}");
    }
}

/// The five real-play tables this file needs. Every table ends at the start of
/// round 4's final placement (seat 0's second action), one action before the
/// round-4 harvest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Table {
    /// Two empty stables outside fences: the printed maximum of two units.
    TwoEmptyStables,
    /// No stable built at all.
    NoStables,
    /// One stable, later fenced into a one-cell pasture.
    FencedStable,
    /// C049 is never played, so the seat owns no card effect.
    NotOwned,
    /// Two empty stables but only one grain on hand.
    OneGrain,
    /// Two stables with a sheep taken from the Sheep Market into stable 1
    /// during round 4, leaving stable 2 as the only exchange unit.
    OccupiedStable,
}

impl Table {
    fn owns_c049(self) -> bool {
        self != Table::NotOwned
    }
}

/// Builds the table with ordinary actions only. Round 3 hands the start-player
/// token to seat 1 so that seat 0 places last in round 4 and the harvest pause
/// belongs to the human session, exactly like a browser game.
fn before_the_fourth_harvest(table: Table) -> Game {
    let mut game = dealt_game();
    note(&format!("{table:?}: round 1"));
    // Round 1: one wood-paying play of C049 at the Meeting Place.
    place(&mut game, 0, Space::Forest, Detail::None);
    place(&mut game, 1, Space::ClayPit, Detail::None);
    place(
        &mut game,
        0,
        Space::MeetingPlace,
        if table.owns_c049() {
            Detail::PlayMinor {
                card_id: CARD.to_owned(),
            }
        } else {
            Detail::None
        },
    );
    place(&mut game, 1, Space::ReedBank, Detail::None);
    // C049-legal-play: the printed 1 wood cost comes out of the Forest's 3 wood.
    assert_eq!(
        game.public.players[0].supply.wood,
        if table.owns_c049() { 2 } else { 3 },
        "the card play pays the printed 1 wood"
    );
    note(&format!("{table:?}: round 2"));
    // Round 2: real stable construction at the Farm Expansion space.
    place(&mut game, 0, Space::Forest, Detail::None);
    place(&mut game, 1, Space::ClayPit, Detail::None);
    let (build_space, build) = match table {
        Table::TwoEmptyStables | Table::OneGrain | Table::OccupiedStable => (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![1, 2],
            },
        ),
        Table::FencedStable => (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![1],
            },
        ),
        // Base spaces only: a round card such as Fishing is not guaranteed to be
        // revealed by round 2, and the table must not depend on the deal.
        Table::NoStables | Table::NotOwned => (Space::DayLaborer, Detail::None),
    };
    place(&mut game, 0, build_space, build);
    place(&mut game, 1, Space::ReedBank, Detail::None);
    note(&format!("{table:?}: round 3"));
    // Round 3: grain and food for the harvest; seat 1 takes the start player.
    // The fenced table needs one more Forest to pay the four-wood fence.
    match table {
        Table::FencedStable => place(&mut game, 0, Space::Forest, Detail::None),
        _ => place(&mut game, 0, Space::GrainSeeds, Detail::None),
    }
    place(&mut game, 1, Space::MeetingPlace, Detail::None);
    match table {
        Table::FencedStable => place(&mut game, 0, Space::GrainSeeds, Detail::None),
        _ => place(&mut game, 0, Space::DayLaborer, Detail::None),
    }
    place(&mut game, 1, Space::ClayPit, Detail::None);
    note(&format!("{table:?}: round 4"));
    // Round 4 opens with seat 1.
    place(&mut game, 1, Space::Forest, Detail::None);
    match table {
        Table::FencedStable => place(
            &mut game,
            0,
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![1]],
            },
        ),
        Table::OneGrain => place(&mut game, 0, Space::ReedBank, Detail::None),
        Table::OccupiedStable => {
            // Stage-one round cards are all revealed by round 4, and the
            // Sheep Market accumulates one sheep per round since its reveal,
            // so the market certainly holds a sheep now. Take the whole
            // accumulation: one sheep into stable 1, the rest discarded.
            let accumulated = game
                .public
                .animal_accumulations
                .get(&Space::SheepMarket)
                .copied()
                .unwrap_or(0);
            note(&format!("OccupiedStable: sheep market holds {accumulated}"));
            assert!(accumulated >= 1, "the Sheep Market must hold a sheep by round 4");
            place(
                &mut game,
                0,
                Space::SheepMarket,
                Detail::Animals(AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![1],
                    pet: false,
                    cook: 0,
                    discard: accumulated - 1,
                    to_cards: vec![],
                }),
            );
        }
        _ => place(&mut game, 0, Space::GrainSeeds, Detail::None),
    }
    place(&mut game, 1, Space::ClayPit, Detail::None);
    note(&format!("{table:?}: round 4 placements done"));

    assert_eq!(game.public.round, 4, "the table stops in round 4");
    assert_eq!(
        game.public.active_player, 0,
        "seat 0 owns the round-4 final placement"
    );
    let owner = &game.public.players[0];
    assert_eq!(
        owner.played_cards.iter().any(|id| id == CARD),
        table.owns_c049(),
        "C049 reaches the played area only through the Meeting Place play"
    );
    let expected_grain = match table {
        Table::FencedStable | Table::OneGrain | Table::OccupiedStable => 1,
        _ => 2,
    };
    assert_eq!(
        owner.supply.grain, expected_grain,
        "the table's grain comes from Grain Seeds only"
    );
    if table == Table::OccupiedStable {
        assert_eq!(
            owner.farm[1].stable_animal,
            Some(Animal::Sheep),
            "the sheep really stands in stable 1"
        );
        assert_eq!(
            c049_unfenced_empty_stables(owner),
            1,
            "only the still-empty stable 2 remains an exchange unit"
        );
    }
    // The final Day Laborer (played through the session below) adds two food.
    note(&format!(
        "{table:?}: food {} before the last action",
        owner.supply.food
    ));
    if table == Table::FencedStable {
        // This table spends three actions on the four-wood fence, so it covers
        // the meal except for one food and takes one begging marker. The case
        // only asserts that the fenced stable is not an exchange unit, so the
        // shortfall is recorded rather than avoided.
        assert!(
            owner.supply.food + 2 >= MEAL - 1,
            "the fenced table begs at most one food"
        );
    } else {
        assert!(
            owner.supply.food + 2 >= MEAL,
            "the table can pay the coming meal"
        );
    }
    note(&format!("{table:?}: built"));
    game
}

/// Wraps the table in the real Web session through its own save format.
fn web_session_for(game: &Game) -> Session {
    let save = json!({
        "format": "agricola-web-save",
        "schema_version": 1,
        "game": serde_json::from_str::<Value>(&game.save_json().expect("save"))
            .expect("save JSON"),
    });
    let mut session = Session::new(config()).expect("web session");
    session.import_save(&save).expect("restore the table");
    session
}

/// Plays the human's last round-4 placement through the Web session, which
/// opens the same harvest pause the browser reaches after its own action.
fn feeding_session(table: Table) -> Session {
    let game = before_the_fourth_harvest(table);
    let mut session = web_session_for(&game);
    session
        .play(&json!({"space": Space::DayLaborer, "detail": Detail::None}))
        .expect("the last round-4 placement is accepted");
    note(&format!("{table:?}: feeding pause"));
    session
}

fn feeding_cap(view: &Value) -> u64 {
    view["feeding_hints"]["c049_buys_max"]
        .as_u64()
        .unwrap_or(0)
}

/// Answers the feeding pause with `buys` C049 conversions and finishes the
/// harvest, returning the settled game and the breeding-phase preview that the
/// browser shows before the breeding answer.
fn settle(session: &Session, buys: u32) -> (Game, Value) {
    let mut branch = session.clone();
    let plan = FeedingPlan {
        c049_buys: buys,
        ..Default::default()
    };
    branch
        .harvest(&json!({ "feeding": plan }))
        .expect("the feeding answer is accepted");
    let breeding = branch.view();
    note(&format!("buys {buys}: feeding accepted"));
    assert_eq!(
        breeding["harvest"]["phase"], "breeding",
        "the feeding answer moves the harvest to the breeding phase"
    );
    let preview = breeding["harvest"]["preview"]["players"][0].clone();
    // A family of two with no extra room births nothing, so the printed-phase
    // breeding answer is the empty plan; the C049 exchange must already be
    // settled by the time this preview exists.
    branch
        .harvest(&json!({ "breeding": { "births": [] } }))
        .expect("the breeding answer is accepted");
    let settled = Game::load_json(&branch.export_save().expect("save")["game"].to_string())
        .expect("reload the settled game");
    note(&format!("buys {buys}: settled"));
    assert_eq!(settled.public.round, 5, "the round-4 harvest finished");
    (settled, preview)
}

/// C049-empty-stable-wheat-for-food: two empty stables outside fences convert
/// two grain into ten food. The breeding preview the browser shows equals the
/// settled supply, and declining leaves both goods alone.
#[test]
fn c049_web_accepts_two_conversions_and_previews_the_settlement() {
    note("test c049_web_accepts_two_conversions_and_previews_the_settlement");
    let session = feeding_session(Table::TwoEmptyStables);
    let feeding = session.view();
    assert_eq!(feeding["harvest"]["phase"], "feeding");
    assert_eq!(
        feeding_cap(&feeding),
        2,
        "two empty unfenced stables are offered as the ceiling"
    );
    let offered = &feeding["harvest"]["preview"]["players"][0]["supply"];
    let offered_grain = offered["grain"].as_u64().expect("grain");
    let offered_food = offered["food"].as_u64().expect("food");

    let (declined, declined_preview) = settle(&session, 0);
    let (accepted, accepted_preview) = settle(&session, 2);

    let declined_owner = &declined.public.players[0].supply;
    let accepted_owner = &accepted.public.players[0].supply;
    assert_eq!(
        declined_owner.grain, offered_grain as u32,
        "declining keeps every grain"
    );
    assert_eq!(
        declined_owner.food,
        offered_food as u32 - MEAL,
        "declining pays only the meal"
    );
    assert_eq!(
        accepted_owner.grain,
        offered_grain as u32 - 2,
        "two grain pay for the two stables"
    );
    assert_eq!(
        accepted_owner.food,
        offered_food as u32 + 10 - MEAL,
        "ten food are gained and the meal is still paid"
    );
    // The preview shown in the breeding phase is the settled state.
    assert_eq!(
        declined_preview["supply"],
        json!(declined_owner),
        "the declined preview matches its settlement"
    );
    assert_eq!(
        accepted_preview["supply"],
        json!(accepted_owner),
        "the accepted preview matches its settlement"
    );
    assert_eq!(
        accepted.public.players[1].supply,
        declined.public.players[1].supply,
        "the other seat is untouched by the exchange"
    );
}

/// One unit of the printed exchange at a time: a partial request converts only
/// what it asked for.
#[test]
fn c049_web_converts_a_single_unit_when_asked_for_one() {
    note("test c049_web_converts_a_single_unit_when_asked_for_one");
    let session = feeding_session(Table::TwoEmptyStables);
    let offered = session.view()["harvest"]["preview"]["players"][0]["supply"].clone();
    let offered_grain = offered["grain"].as_u64().expect("grain") as u32;
    let offered_food = offered["food"].as_u64().expect("food") as u32;

    let (settled, preview) = settle(&session, 1);
    let owner = &settled.public.players[0].supply;
    assert_eq!(owner.grain, offered_grain - 1, "one grain is paid");
    assert_eq!(
        owner.food,
        offered_food + 5 - MEAL,
        "five food are gained for the single unit"
    );
    assert_eq!(preview["supply"], json!(owner));
}

/// A request above the grain on hand resolves to the affordable units and
/// never mints food, so the offered ceiling already stops at the grain.
#[test]
fn c049_web_clamps_at_the_grain_on_hand() {
    note("test c049_web_clamps_at_the_grain_on_hand");
    let session = feeding_session(Table::OneGrain);
    let feeding = session.view();
    assert_eq!(
        feeding_cap(&feeding),
        1,
        "one grain caps the offer even with two empty stables"
    );
    let offered = &feeding["harvest"]["preview"]["players"][0]["supply"];
    let offered_food = offered["food"].as_u64().expect("food") as u32;

    let (settled, preview) = settle(&session, 2);
    let owner = &settled.public.players[0].supply;
    assert_eq!(owner.grain, 0, "only the one available grain is spent");
    assert_eq!(
        owner.food,
        offered_food + 5 - MEAL,
        "only one unit of five food is granted"
    );
    assert_eq!(preview["supply"], json!(owner));
}

/// No stable at all: the offer is absent and a request settles nothing.
#[test]
fn c049_web_offers_nothing_without_a_stable() {
    note("test c049_web_offers_nothing_without_a_stable");
    let session = feeding_session(Table::NoStables);
    assert_eq!(
        session.view()["feeding_hints"]["c049_buys_max"],
        Value::Null,
        "the form offers no control without an empty unfenced stable"
    );
    let offered = session.view()["harvest"]["preview"]["players"][0]["supply"].clone();
    let offered_grain = offered["grain"].as_u64().expect("grain") as u32;
    let offered_food = offered["food"].as_u64().expect("food") as u32;

    let (settled, preview) = settle(&session, 2);
    let owner = &settled.public.players[0].supply;
    assert_eq!(owner.grain, offered_grain, "no grain is spent");
    assert_eq!(owner.food, offered_food - MEAL, "no food is gained");
    assert_eq!(preview["supply"], json!(owner));
}

/// Printed negative: a stable enclosed by fences is not 「柵で囲まれていない」.
#[test]
fn c049_web_excludes_a_fenced_stable() {
    note("test c049_web_excludes_a_fenced_stable");
    let session = feeding_session(Table::FencedStable);
    assert_eq!(
        session.view()["feeding_hints"]["c049_buys_max"],
        Value::Null,
        "the fenced stable is not an exchange unit"
    );
    let offered_grain = session.view()["harvest"]["preview"]["players"][0]["supply"]["grain"]
        .as_u64()
        .expect("grain") as u32;

    let (settled, _) = settle(&session, 1);
    let owner = &settled.public.players[0].supply;
    assert_eq!(
        owner.grain, offered_grain,
        "a fenced stable converts nothing"
    );
}

/// Printed negative, in real play: a stable holding an animal (taken from
/// the Sheep Market during round 4) is not 「空の厩」, so only the other
/// empty stable converts, and a two-unit request still converts just one.
#[test]
fn c049_web_excludes_an_occupied_stable_in_real_play() {
    note("test c049_web_excludes_an_occupied_stable_in_real_play");
    let session = feeding_session(Table::OccupiedStable);
    assert_eq!(
        feeding_cap(&session.view()),
        1,
        "one occupied stable leaves one exchange unit"
    );
    let offered = session.view()["harvest"]["preview"]["players"][0]["supply"].clone();
    let offered_grain = offered["grain"].as_u64().expect("grain") as u32;
    let offered_food = offered["food"].as_u64().expect("food") as u32;
    assert_eq!(offered_grain, 1, "the table holds the one Grain Seeds grain");

    let (settled, preview) = settle(&session, 1);
    let owner = &settled.public.players[0].supply;
    assert_eq!(owner.grain, offered_grain - 1, "the one grain is spent");
    assert_eq!(
        owner.food,
        offered_food + 5 - MEAL,
        "five food are gained for the empty stable only"
    );
    assert_eq!(preview["supply"], json!(owner));
    assert_eq!(
        settled.public.players[0].farm[1].stable_animal,
        Some(Animal::Sheep),
        "the sheep is untouched by the exchange"
    );

    let (over_asked, _) = settle(&session, 2);
    assert_eq!(
        over_asked.public.players[0].supply.grain, 0,
        "asking for both stables converts only the empty one"
    );
    assert_eq!(
        over_asked.public.players[0].supply.food,
        offered_food + 5 - MEAL,
        "no second five food is minted for the occupied stable"
    );
}

/// The default harvest detail policy (behind `Game::apply`,
/// `apply_with_decisions` and the simulator loop) takes the printed
/// conversion for a CPU/simulator owner instead of declining every harvest,
/// and settles nothing for a seat that does not own the card.
#[test]
fn c049_default_harvest_policy_converts_for_the_owner_only() {
    note("test c049_default_harvest_policy_converts_for_the_owner_only");
    let final_placement = Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    };

    let mut owned = before_the_fourth_harvest(Table::TwoEmptyStables);
    let before_food = owned.public.players[0].supply.food;
    owned
        .apply_with_harvest_policy(final_placement.clone(), &SimpleHarvestDetails)
        .expect("the final placement resolves with the default policy");
    assert_eq!(owned.public.round, 5, "the round-4 harvest finished");
    let owner = &owned.public.players[0].supply;
    assert_eq!(owner.grain, 0, "both grain convert under the default policy");
    assert_eq!(
        owner.food,
        before_food + 2 + 10 - MEAL,
        "Day Laborer food, two conversions, and the meal"
    );

    let mut unowned = before_the_fourth_harvest(Table::NotOwned);
    let before_food = unowned.public.players[0].supply.food;
    let before_grain = unowned.public.players[0].supply.grain;
    unowned
        .apply_with_harvest_policy(final_placement, &SimpleHarvestDetails)
        .expect("the final placement resolves with the default policy");
    assert_eq!(unowned.public.round, 5, "the round-4 harvest finished");
    let owner = &unowned.public.players[0].supply;
    assert_eq!(owner.grain, before_grain, "no card, no conversion");
    assert_eq!(
        owner.food,
        before_food + 2 - MEAL,
        "only the Day Laborer food and the meal move"
    );
}

/// Printed negative: a stable that holds an animal is not 「空の厩」. The
/// farm cell is built by the same counter the feeding executor and the Web
/// hint share; the real-play tables above cover the fenced and no-stable
/// exclusions through ordinary actions.
#[test]
fn c049_counts_only_empty_stables_outside_fences() {
    note("test c049_counts_only_empty_stables_outside_fences");
    let mut player = Player::new(0, 0);
    player.farm[1].stable = true;
    assert_eq!(
        c049_unfenced_empty_stables(&player),
        1,
        "a built stable on an empty cell counts"
    );
    player.farm[1].stable_animal = Some(Animal::Sheep);
    assert_eq!(
        c049_unfenced_empty_stables(&player),
        0,
        "a stable holding an animal is not empty"
    );
    player.farm[1] = Cell {
        tile: Tile::Pasture { id: 0 },
        stable: true,
        ..Default::default()
    };
    assert_eq!(
        c049_unfenced_empty_stables(&player),
        0,
        "a stable inside a fenced pasture is not outside fences"
    );
    player.farm[1].tile = Tile::Empty;
    player.farm[1].stable_animal = None;
    player.farm[2] = Cell {
        tile: Tile::Field {
            crop: None,
            remaining: 0,
        },
        stable: true,
        ..Default::default()
    };
    player.farm[1].stable = false;
    assert_eq!(
        c049_unfenced_empty_stables(&player),
        0,
        "a field cell is not a stable plot"
    );
}

/// Without the card the exchange never fires, even with empty stables and
/// grain on hand.
#[test]
fn c049_web_settles_nothing_without_ownership() {
    note("test c049_web_settles_nothing_without_ownership");
    let session = feeding_session(Table::NotOwned);
    assert_eq!(
        session.view()["feeding_hints"]["c049_buys_max"],
        Value::Null,
        "the form offers no control without the card"
    );
    let offered_grain = session.view()["harvest"]["preview"]["players"][0]["supply"]["grain"]
        .as_u64()
        .expect("grain") as u32;

    let (settled, _) = settle(&session, 2);
    let owner = &settled.public.players[0].supply;
    assert_eq!(
        owner.grain, offered_grain,
        "grain stays without the printed effect"
    );
}

/// Save → restore → logged-action replay reproduces the settled exchange.
#[test]
fn c049_web_save_restore_and_replay_reproduce_the_exchange() {
    note("test c049_web_save_restore_and_replay_reproduce_the_exchange");
    let session = feeding_session(Table::TwoEmptyStables);
    let (direct, _) = settle(&session, 2);

    // The same table restored from its own export save before the final
    // placement reaches the same offer and settles the same game.
    let game = before_the_fourth_harvest(Table::TwoEmptyStables);
    let saved = web_session_for(&game).export_save().expect("save the table");
    let mut restored = Session::new(config()).expect("web session");
    restored.import_save(&saved).expect("restore the table");
    assert_eq!(
        restored.view()["public"],
        web_session_for(&game).view()["public"],
        "a restored table shows the same public position"
    );
    restored
        .play(&json!({"space": Space::DayLaborer, "detail": Detail::None}))
        .expect("the last round-4 placement is accepted after restore");
    assert_eq!(
        restored.view()["feeding_hints"]["c049_buys_max"], 2,
        "the restored table still offers both conversions"
    );
    let (replayed, _) = settle(&restored, 2);
    assert_eq!(
        replayed.state_hash(),
        direct.state_hash(),
        "restore + replay equals the direct game"
    );

    // The settled game survives its engine save and its logged-action replay.
    let reloaded = Game::load_json(&direct.save_json().expect("save")).expect("reload");
    assert_eq!(reloaded.state_hash(), direct.state_hash());
    assert_eq!(
        reloaded.public.players[0].supply,
        direct.public.players[0].supply
    );
    let log_replay = Game::replay_with_setup_and_start_player(
        reloaded.config.clone(),
        (*reloaded.card_set).clone(),
        reloaded.log.initial_hands.clone(),
        reloaded.log.initial_start_player_override,
        &reloaded.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(
        log_replay.state_hash(),
        direct.state_hash(),
        "the logged actions reproduce the settled exchange"
    );
}
