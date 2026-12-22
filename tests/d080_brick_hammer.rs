//! D080 レンガハンマー (Brick Hammer), Issue #2189.
//!
//! Printed cost: 1 wood OR 1 food, recorded as a `PlayCost` choice (there is no
//! separate base cost). Effect: every time the OWNER plays a minor improvement
//! or builds a major improvement whose PRINTED cost contains at least 2 clay,
//! the owner gains 1 stone afterwards. Contract:
//! `data/bga-card-tests/D080.json`.
//!
//! The judgment is printed-cost only (Issue #2583), never what was paid
//! (Issue #2584): a choice-cost minor whose clay branch is 2 counts even when
//! the wood branch is paid, and a major counts at its printed cost.

use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PlayCostAtom, PlayCostExpr,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Space};

/// Minor improvement with a fixed printed cost and no effect of its own.
fn plain_minor(id: &str, cost: Vec<(Good, u32)>) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::MinorImprovement,
        cost,
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Minor improvement whose printed cost is a choice of `wood` or `clay`: the
/// same shape as A064's 「木材1とレンガ4、または石材2」.
fn choice_minor(id: &str, wood: u32, clay: u32) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PlayCost {
            expr: PlayCostExpr::OneOf {
                options: vec![
                    PlayCostExpr::Item {
                        item: PlayCostAtom::Good {
                            good: Good::Wood,
                            amount: wood,
                        },
                    },
                    PlayCostExpr::Item {
                        item: PlayCostAtom::Good {
                            good: Good::Clay,
                            amount: clay,
                        },
                    },
                ],
            },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Two-clay minor in seat 0's hand, two-clay minor in seat 1's hand (the
/// opponent-build case needs one copy per seat).
const CLAY_TWO: &str = "T080_CLAY_TWO";
const CLAY_ONE: &str = "T080_CLAY_ONE";
const CLAY_TWO_OTHER: &str = "T080_CLAY_TWO_OTHER";
const WOOD_OR_CLAY_TWO: &str = "T080_WOOD_OR_CLAY_TWO";

/// Two-player game whose hands are the D080 probe cards plus filler pool
/// cards. D080 itself is exercised through `Game::apply` in
/// `d080_play_cost_is_one_wood_or_one_food`; the effect tests place it in the
/// played area directly so the trigger does not depend on a second work-phase
/// round.
fn fixture() -> Game {
    let mut deck: CardSet = card_set_for_game(2, true);
    assert!(
        deck.definition("D080").is_some(),
        "D080 is missing from the two-player deal pool"
    );
    deck.definitions
        .push(plain_minor(CLAY_TWO, vec![(Good::Clay, 2)]));
    deck.definitions
        .push(plain_minor(CLAY_ONE, vec![(Good::Clay, 1)]));
    deck.definitions
        .push(plain_minor(CLAY_TWO_OTHER, vec![(Good::Clay, 2)]));
    deck.definitions.push(choice_minor(WOOD_OR_CLAY_TWO, 2, 2));

    let reserved = [CLAY_TWO, CLAY_ONE, WOOD_OR_CLAY_TWO];
    let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
    hands[0].push("D080".to_string());
    for id in reserved {
        hands[0].push(id.to_string());
    }
    hands[1].push(CLAY_TWO_OTHER.to_string());

    let mut pool = deck
        .definitions
        .iter()
        .filter(|card| {
            card.id != "D080" && !reserved.contains(&card.id.as_str()) && card.id != CLAY_TWO_OTHER
        })
        .map(|card| card.id.clone());
    while hands[0].len() < 7 {
        hands[0].push(pool.next().expect("enough pool cards for seat 0"));
    }
    while hands[1].len() < 7 {
        hands[1].push(pool.next().expect("enough pool cards for seat 1"));
    }

    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            ..Config::default()
        },
        deck,
        hands,
        0,
    )
    .expect("two-player D080 fixture")
}

/// D080 already in the owner's played area (the trigger card), with the probe
/// cards still in hand.
fn fixture_with_d080_in_play() -> Game {
    let mut game = fixture();
    game.public.players[0].played_cards.push("D080".into());
    game
}

fn play(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| {
            panic!(
                "r{} p{} {space:?}: {error}",
                game.public.round, game.public.active_player
            )
        });
}

fn filler(game: &mut Game) {
    let legal = game.legal_spaces();
    let space = [
        Space::Fishing,
        Space::DayLaborer,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Grove,
        Space::Copse,
        Space::Hollow,
        Space::TravelingPlayers,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("a passive filler space is always legal");
    play(game, space, Detail::None);
}

/// Pass the turn to `seat`, using passive filler spaces meanwhile.
fn turn_to(game: &mut Game, seat: usize) {
    let mut guard = 0;
    while game.public.active_player != seat {
        filler(game);
        guard += 1;
        assert!(guard < 20, "seat {seat} never got the turn");
    }
}

/// Advance until the Major Improvement space is legal for the active player.
fn wait_for_major_improvement(game: &mut Game) {
    let mut guard = 0;
    while !game.legal_spaces().contains(&Space::MajorImprovement) {
        filler(game);
        guard += 1;
        assert!(guard < 60, "Major Improvement never became legal");
    }
    turn_to(game, 0);
}

fn minor(card: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card.into(),
    }
}

#[test]
fn d080_play_cost_is_one_wood_or_one_food() {
    // Wood branch: 1 wood is charged.
    let mut g = fixture();
    g.public.players[0].supply.wood = 1;
    g.public.players[0].supply.food = 0;
    let stone_before = g.public.players[0].supply.stone;
    play(&mut g, Space::MeetingPlace, minor("D080"));
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert!(g.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D080"));
    // Playing D080 is itself an improvement play, but its printed cost is wood
    // or food, never clay, so it never feeds its own stone gain.
    assert_eq!(g.public.players[0].supply.stone, stone_before);

    // Food branch: with no wood, the second printed option pays 1 food.
    let mut g = fixture();
    g.public.players[0].supply.wood = 0;
    g.public.players[0].supply.food = 2;
    play(&mut g, Space::MeetingPlace, minor("D080"));
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.food, 1);

    // Neither branch affordable: the play is rejected and nothing changes.
    let mut g = fixture();
    g.public.players[0].supply.wood = 0;
    g.public.players[0].supply.food = 0;
    let before = g.save_json().expect("serialize");
    let result = g.apply(Action {
        space: Space::MeetingPlace,
        detail: minor("D080"),
    });
    assert!(
        result.is_err(),
        "an unpayable choice cost must reject the play"
    );
    assert_eq!(g.save_json().expect("serialize"), before);
}

#[test]
fn d080_minor_with_two_printed_clay_grants_one_stone() {
    let mut g = fixture_with_d080_in_play();
    g.public.players[0].supply.clay = 2;
    let stone_before = g.public.players[0].supply.stone;
    play(&mut g, Space::MeetingPlace, minor(CLAY_TWO));
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.stone, stone_before + 1);

    // The game still round-trips with the granted stone.
    let bytes = g.save_json().expect("serialize");
    assert_eq!(
        Game::load_json(&bytes)
            .expect("load")
            .save_json()
            .expect("serialize"),
        bytes
    );
}

#[test]
fn d080_minor_with_one_printed_clay_grants_nothing() {
    let mut g = fixture_with_d080_in_play();
    g.public.players[0].supply.clay = 1;
    let stone_before = g.public.players[0].supply.stone;
    play(&mut g, Space::MeetingPlace, minor(CLAY_ONE));
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.stone, stone_before);
}

#[test]
fn d080_choice_cost_minor_counts_its_printed_clay_branch() {
    let mut g = fixture_with_d080_in_play();
    // Pay the WOOD branch: the printed clay branch (2 clay) still counts.
    g.public.players[0].supply.wood = 2;
    g.public.players[0].supply.clay = 0;
    let stone_before = g.public.players[0].supply.stone;
    play(&mut g, Space::MeetingPlace, minor(WOOD_OR_CLAY_TWO));
    assert_eq!(g.public.players[0].supply.wood, 0);
    assert_eq!(g.public.players[0].supply.stone, stone_before + 1);
}

#[test]
fn d080_major_improvement_uses_its_printed_clay() {
    // Fireplace (printed 2 clay) grants the stone ...
    let mut g = fixture_with_d080_in_play();
    wait_for_major_improvement(&mut g);
    g.public.players[0].supply.clay = 2;
    let stone_before = g.public.players[0].supply.stone;
    play(
        &mut g,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    assert!(g.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(g.public.players[0].supply.stone, stone_before + 1);

    // ... while Stone Oven (printed 1 clay, 3 stone) does not.
    let mut g = fixture_with_d080_in_play();
    wait_for_major_improvement(&mut g);
    g.public.players[0].supply.clay = 1;
    g.public.players[0].supply.stone = 3;
    play(
        &mut g,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::StoneOven,
            instant_bake: 0,
        },
    );
    assert!(g.public.players[0]
        .improvements
        .contains(&Improvement::StoneOven));
    assert_eq!(g.public.players[0].supply.stone, 0);
}

#[test]
fn d080_opponent_improvements_never_trigger_the_owner_gain() {
    let mut g = fixture_with_d080_in_play();
    turn_to(&mut g, 1);
    g.public.players[1].supply.clay = 2;
    let owner_stone = g.public.players[0].supply.stone;
    let other_stone = g.public.players[1].supply.stone;
    play(&mut g, Space::MeetingPlace, minor(CLAY_TWO_OTHER));
    assert_eq!(g.public.players[1].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.stone, owner_stone);
    assert_eq!(g.public.players[1].supply.stone, other_stone);
}
