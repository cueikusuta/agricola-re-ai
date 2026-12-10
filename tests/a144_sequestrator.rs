//! Tests for A144 係争物取り扱い人 (Sequestrator) through the real engine paths.
//!
//! Card text (2016 Lookout / BGA wiki ledger):
//! 「このカードの上に葦3とレンガ4を置く。次に牧場3/畑タイル5を達成したプレイヤーは
//! カードに置いた葦3/レンガ4を得る。（さかのぼって適用しない）」
//! On play: place 3 reed and 4 clay on this card (a Multiset-mode card stack,
//! mechanism t_8ad80548). The NEXT player to reach 3 pastures / 5 field tiles
//! takes the placed reed 3 / clay 4 from the card. Not retroactive: a player
//! already at or above a threshold when the card was played never triggers it.
//!
//! Spec: data/bga-card-specs/A144.json
//! Contract cases: data/bga-card-tests/A144.json
//!   (A144-normal, A144-claim, A144-not-retroactive)
//!
//! Semantics notes for review:
//! - "次に...達成した" is a threshold CROSSING: the engine compares the
//!   actor's pasture/field counts against the pre-action snapshot, so a player
//!   who already had 3 pastures when the card was played gains nothing from a
//!   later pasture (「さかのぼって適用しない」).
//! - The reward is the ACHIEVING player's, taken from the card's own limited
//!   multiset: each reward exists once, so a second achievement grants nothing.

use agricola_re_ai::card_stack::{get_stack, CardStackToken};
use agricola_re_ai::cards::{
    verified_band_a_cards, verified_extra_simple_cards, verified_immediate_resource_cards,
    verified_minor_worker_cards, verified_passive_cards, verified_round_and_harvest_cards,
    verified_scoring_cards, verified_simple_occupations, verified_worker_bonus_cards,
    CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Pasture, RoundCard, Space, Tile};

fn a144_definition() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == "A144")
        .expect("A144 must be defined in verified_band_a_cards")
}

/// A144 plus effect-free fillers, so the dealt hands can cover a 3-player game
/// (7 occupations + 7 minor improvements per seat).
fn set_with_a144(players: usize) -> CardSet {
    // The built-in `verified_basic_card_set` pool is two-player only, so the
    // 3-player fixture composes the same verified pools directly (the built-in
    // set's own composition, minus its player-count gate).
    let mut definitions = Vec::new();
    definitions.extend(verified_scoring_cards(players));
    definitions.extend(verified_minor_worker_cards(players));
    definitions.extend(
        verified_immediate_resource_cards()
            .into_iter()
            .filter(|c| !c.id.starts_with('E') && !c.id.starts_with('D')),
    );
    definitions.extend(verified_worker_bonus_cards(players));
    definitions.extend(
        verified_round_and_harvest_cards()
            .into_iter()
            .filter(|c| c.id != "A145" && c.id != "A157"),
    );
    definitions.extend(verified_passive_cards());
    definitions.extend(verified_simple_occupations(players));
    definitions.extend(verified_extra_simple_cards());
    definitions.retain(|c| c.id != "A144");
    definitions.push(a144_definition());
    let needed = 7 * players;
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let have = definitions.iter().filter(|c| c.kind == kind).count();
        for index in have..needed {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("A144_FILLER_{}_{index}", kind as u8),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    let set = CardSet { definitions };
    set.validate(players)
        .expect("the composed set must validate for the player count");
    set
}

/// A 3-player game where seat 0 holds A144 in its opening hand (A144 is
/// ineligible at 2 players via `Prerequisite { MinimumPlayers(3) }`).
fn fixture() -> Game {
    let config = Config {
        players: 3,
        seed: 5,
        additional_action_space_enabled: false,
    };
    let set = set_with_a144(3);
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != "A144")
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    assert!(
        occupations.len() >= 20,
        "the set must deal 3x7 occupations around A144"
    );
    assert!(minors.len() >= 21, "the set must deal 3x7 minors");
    let mut hands: Vec<Vec<String>> = Vec::new();
    for seat in 0..3usize {
        let mut hand: Vec<String> = Vec::new();
        if seat == 0 {
            // A144 counts as seat 0's 7th occupation: the dealt hand shape is
            // exactly 7 occupations + 7 minors per seat.
            hand.push("A144".to_string());
            hand.extend(occupations[..6].iter().cloned());
        } else {
            // Seats 1 and 2 take seven occupation ids each; seat 0's first six
            // ids were reserved for its A144 hand above.
            let start = 6 + 7 * (seat - 1);
            hand.extend(occupations[start..start + 7].iter().cloned());
        }
        hand.extend(minors[seat * 7..seat * 7 + 7].iter().cloned());
        hands.push(hand);
    }
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("game setup with A144 in seat 0's hand");
    reveal_fencing(&mut game);
    game
}

/// Fencing is a ROUND card, not a base action space: it enters the board only
/// when its round card is revealed by `start_round`. The fixture advances the
/// round deck naturally (never hand-editing the revealed/deck invariant) until
/// the Fencing card is on the board, so the real Fencing action — and its
/// pre-action farm snapshot — is available.
fn reveal_fencing(game: &mut Game) {
    while !game.public.revealed.contains(&RoundCard::Fencing) {
        game.start_round()
            .expect("the round deck always reaches the Fencing card");
    }
}

/// Seat 0 plays A144 through the Lessons occupation action (no cost, no fee
/// for the first occupation).
fn play_a144(game: &mut Game) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A144".to_string(),
        },
    })
    .expect("A144 play through the Lessons route");
}

/// Close the current round for every seat with plain goods actions and return
/// once a NEW round has started with seat 0 active. A used space stays used
/// until the round turns, so each additional pasture needs its own round:
/// the plain actions never build stables, fences, or fields, so no seat's
/// pasture / field counts change and the achievement scan stays quiet.
fn next_round(game: &mut Game) {
    let before = game.public.round;
    let mut actions = 0;
    while game.public.round == before {
        assert!(actions < 16, "the round must close");
        actions += 1;
        plain_action(game);
    }
}

/// One plain goods action for the currently active seat, on the first board
/// space of the 3-player game that this round has not used yet (Copse belongs
/// to the 2-player extra set, so it is not on this board at all).
fn plain_action(game: &mut Game) {
    // Seat 0's own round-closing actions must never add reed or clay: those
    // two goods are the asserted rewards of the card under test.
    let owner = game.public.active_player == 0;
    let spaces: &[Space] = if owner {
        &[
            Space::Forest,
            Space::Fishing,
            Space::DayLaborer,
            Space::Grove,
        ]
    } else {
        &[
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::Grove,
            Space::Hollow,
        ]
    };
    let space = *spaces
        .iter()
        .find(|s| !game.public.used.contains(s))
        .expect("an unused plain space must remain on the board");
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("plain action must succeed");
}

/// Plain worker actions for the other seats until seat 0 is active again.
/// The spaces never build stables, fences, or fields, so no seat's pasture /
/// field counts change and the achievement scan stays quiet for them.
fn pass_others(game: &mut Game) {
    while game.public.active_player != 0 {
        plain_action(game);
    }
}

/// Seat 0 fences one single-cell pasture on `cell` (a real Fencing action).
fn fence_cell(game: &mut Game, cell: usize) {
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![cell]],
            clay_segments: 0,
        },
    })
    .expect("fencing action must succeed");
}

/// Seat 0 plows one field on `cell` (a real Farmland action; 1 food).
fn plow_cell(game: &mut Game, cell: usize) {
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell },
    })
    .expect("plow action must succeed");
}

fn a144_stack_len(game: &Game, player: usize) -> usize {
    get_stack(&game.public.card_stacks, player, "A144")
        .map(|stack| stack.len())
        .unwrap_or(0)
}

fn a144_count(game: &Game, player: usize, good: Good) -> u32 {
    get_stack(&game.public.card_stacks, player, "A144")
        .map(|stack| stack.count(&CardStackToken::Good(good)))
        .unwrap_or(0)
}

/// Contract case A144-normal: on play, the card holds 3 reed and 4 clay; the
/// play itself costs nothing and places nothing on the farm.
#[test]
fn a144_play_places_reed_and_clay_on_card() {
    let mut game = fixture();
    play_a144(&mut game);

    assert!(game.public.players[0]
        .played_cards
        .contains(&"A144".to_string()));
    assert_eq!(a144_count(&game, 0, Good::Reed), 3);
    assert_eq!(a144_count(&game, 0, Good::Clay), 4);
    assert_eq!(a144_stack_len(&game, 0), 7);
    // The card places goods ON ITSELF, never into supply or onto the farm.
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].pastures.len(), 0);
    assert_eq!(game.public.players[0].fields(), 0);
}

/// Contract case A144-claim: a player who reaches 3 pastures takes the 3 reed
/// from the card; the clay half stays for the field-tile achievement.
#[test]
fn a144_third_pasture_grants_reed_to_the_achieving_player() {
    let mut game = fixture();
    game.public.players[0].supply.wood = 30;
    // Seat 0 starts with 2 pastures (both below the printed threshold of 3).
    // One fencing action per round, so each pasture gets its own round.
    fence_cell(&mut game, 1);
    next_round(&mut game);
    fence_cell(&mut game, 2);
    pass_others(&mut game);
    assert_eq!(game.public.players[0].pastures.len(), 2);

    play_a144(&mut game);
    assert_eq!(
        a144_count(&game, 0, Good::Reed),
        3,
        "rewards pending on play"
    );

    pass_others(&mut game);
    // Third pasture: a crossing 2 -> 3, so the achieving player takes the reed.
    fence_cell(&mut game, 3);
    assert_eq!(game.public.players[0].pastures.len(), 3);
    assert_eq!(game.public.players[0].supply.reed, 3, "the reed was taken");
    assert_eq!(a144_count(&game, 0, Good::Reed), 0, "reed reward is gone");
    assert_eq!(a144_count(&game, 0, Good::Clay), 4, "clay reward remains");
    assert_eq!(a144_stack_len(&game, 0), 4);

    // A later pasture (3 -> 4) is not a crossing: no second grant.
    next_round(&mut game);
    fence_cell(&mut game, 4);
    assert_eq!(game.public.players[0].supply.reed, 3, "no second grant");
}

/// Contract case A144-not-retroactive: a player who already has 4 pastures
/// when the card is played never triggers the reed reward, even when a later
/// action adds another pasture.
#[test]
fn a144_not_retroactive_when_already_at_threshold() {
    let mut game = fixture();
    game.public.players[0].supply.wood = 30;
    // Seat 0 already exceeds the pasture threshold before A144 is played.
    // One fencing action per round, so each pasture gets its own round.
    fence_cell(&mut game, 1);
    next_round(&mut game);
    fence_cell(&mut game, 2);
    next_round(&mut game);
    fence_cell(&mut game, 3);
    pass_others(&mut game);
    assert_eq!(game.public.players[0].pastures.len(), 3);

    play_a144(&mut game);
    assert_eq!(a144_stack_len(&game, 0), 7, "both rewards pending");

    pass_others(&mut game);
    // A further pasture (3 -> 4) is no crossing: 「さかのぼって適用しない」.
    fence_cell(&mut game, 4);
    assert_eq!(
        game.public.players[0].supply.reed, 0,
        "no retroactive grant"
    );
    assert_eq!(a144_count(&game, 0, Good::Reed), 3);
    assert_eq!(a144_stack_len(&game, 0), 7);
}

/// The field-tile half: a player who reaches 5 field tiles takes the 4 clay.
/// The four standing fields are written directly (this test targets the
/// threshold crossing, not plow legality); the fifth comes from a real
/// Farmland action so the pre-action snapshot can observe the crossing.
#[test]
fn a144_fifth_field_tile_grants_clay() {
    let mut game = fixture();
    for cell in [1usize, 2, 3, 4] {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    game.public.players[0].supply.food = 5;
    assert_eq!(game.public.players[0].fields(), 4);

    play_a144(&mut game);

    pass_others(&mut game);
    // Fifth field tile: a crossing 4 -> 5, so the player takes the clay.
    plow_cell(&mut game, 9);
    assert_eq!(game.public.players[0].fields(), 5);
    assert_eq!(game.public.players[0].supply.clay, 4, "the clay was taken");
    assert_eq!(a144_count(&game, 0, Good::Clay), 0, "clay reward is gone");
    assert_eq!(a144_count(&game, 0, Good::Reed), 3, "reed reward remains");
    assert_eq!(a144_stack_len(&game, 0), 3);
}

/// Another player's achievement pays that player, not the card's owner: the
/// reward travels with the achieving actor.
#[test]
fn a144_another_players_achievement_pays_that_player() {
    let mut game = fixture();
    play_a144(&mut game);

    // Seat 1 stands at 2 pastures (below the threshold) with fenced cells, so
    // its next real Fencing action is a legal crossing 2 -> 3.
    game.public.players[1].supply.wood = 30;
    for (index, cell) in [6usize, 7].iter().enumerate() {
        game.public.players[1].pastures.push(Pasture {
            id: index as u8,
            cells: vec![*cell],
            animal: None,
            quantity: 0,
        });
        game.public.players[1].farm[*cell].tile = Tile::Pasture { id: index as u8 };
    }
    // The hand-built pastures must carry their own fence segments, or the
    // engine's farm-invariant check rejects every later action of seat 1
    // ("pasture boundaries and placed fences disagree").
    for cell in [6usize, 7] {
        game.public.players[1]
            .fences
            .extend(agricola_re_ai::model::pasture_border(&[cell]));
    }

    pass_others(&mut game); // seat 0 active again
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("seat 0's plain action must succeed");
    // Seat 1's crossing fence: the third pasture of seat 1's farm.
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![8]],
            clay_segments: 0,
        },
    })
    .expect("seat 1's crossing fence must succeed");

    assert_eq!(game.public.players[1].pastures.len(), 3);
    assert_eq!(
        game.public.players[1].supply.reed, 3,
        "the achieving player takes the reed"
    );
    assert_eq!(
        game.public.players[0].supply.reed, 0,
        "the card's owner gains nothing"
    );
    assert_eq!(a144_count(&game, 0, Good::Reed), 0, "reed reward is gone");
}
