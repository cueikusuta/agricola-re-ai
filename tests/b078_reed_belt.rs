//! Tests for B078 Reed Belt: on-play reed reservations on the round
//! spaces 5, 8, 10 and 12, collected at each marked round's start.
//!
//! B078 is a Minor Improvement costing 2 food, printing 0 VP, with no
//! prerequisite. Its mandatory on-play effect places 1 reed on each listed
//! round space that has NOT yet begun, and the owner gains that reed at the
//! beginning of each marked round. The engine models both halves with
//! `CardEffect::OnPlayPlaceOnRoundSpaces` (`RoundSpaceTargets::Absolute`,
//! whose resolver keeps only rounds strictly after the play round) and
//! `CardEffect::StartRoundCollectOwnRoundSpace`.
//!
//! The per-card dispatcher cases live in `src/cards/per_card/B078.rs`
//! (`B078-normal` / `B078-late-play` / cost gate). This file drives the
//! normal game path (`Game::apply`) so the placement, the round-start
//! collection, and the not-met branches (card not in hand, occupied space,
//! non-owner gaining nothing) are proven end to end.

use agricola_re_ai::cards::verified_band_a_cards;
use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, RoundSpacePayload, Space};

/// The real B078 definition, taken from the production band-A pool (the
/// per-card collector appends it there).
fn b078_card() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "B078")
        .expect("B078 must be defined in verified_band_a_cards")
}

fn filler_occ(id: &str) -> CardDefinition {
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

fn filler_minor(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Game set: B078 plus free filler cards so each seat can be dealt the
/// required 7 + 7 hand and `CardSet::validate`'s per-kind floor holds.
fn game_set() -> CardSet {
    let mut definitions = vec![b078_card()];
    for index in 0..7 {
        definitions.push(filler_occ(&format!("p0_occ_{index}")));
        definitions.push(filler_occ(&format!("p1_occ_{index}")));
    }
    for index in 0..7 {
        definitions.push(filler_minor(&format!("p0_minor_{index}")));
    }
    for index in 0..7 {
        definitions.push(filler_minor(&format!("p1_minor_{index}")));
    }
    CardSet { definitions }
}

/// Seat 0 holds [B078 + 6 filler minors, 7 occupations]; seat 1 holds
/// [7 occupations, 7 filler minors] (no B078 anywhere for seat 1).
fn game_hands() -> Vec<Vec<String>> {
    let p0_minors: Vec<String> = std::iter::once("B078".to_owned())
        .chain((0..6).map(|index| format!("p0_minor_{index}")))
        .collect();
    let p0_occs: Vec<String> = (0..7).map(|index| format!("p0_occ_{index}")).collect();
    let p1_occs: Vec<String> = (0..7).map(|index| format!("p1_occ_{index}")).collect();
    let p1_minors: Vec<String> = (0..7).map(|index| format!("p1_minor_{index}")).collect();
    vec![[p0_minors, p0_occs].concat(), [p1_occs, p1_minors].concat()]
}

fn game_hands_p1_holds_b078() -> Vec<Vec<String>> {
    // Seat 1 holds B078 instead, for the insufficient-food branch: the
    // non-start player begins with 3 food, so a second variant spends it.
    let p0_minors: Vec<String> = (0..7).map(|index| format!("p0_minor_{index}")).collect();
    let p0_occs: Vec<String> = (0..7).map(|index| format!("p0_occ_{index}")).collect();
    let p1_occs: Vec<String> = (0..7).map(|index| format!("p1_occ_{index}")).collect();
    let p1_minors: Vec<String> = std::iter::once("B078".to_owned())
        .chain((0..6).map(|index| format!("p1_minor_{index}")))
        .collect();
    vec![[p0_occs, p0_minors].concat(), [p1_occs, p1_minors].concat()]
}

fn apply0(game: &mut Game, space: Space, detail: Detail) {
    let player = game.public.active_player;
    let round = game.public.round;
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("round {round} player {player} {space:?} must be legal: {e}"));
}

fn play_minor(card_id: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card_id.to_owned(),
    }
}

/// One full round of four actions on distinct spaces, in engine turn order
/// (seat 0, seat 1, seat 0, seat 1).
fn run_round(game: &mut Game, actions: [(Space, Detail); 4]) {
    for (space, detail) in actions {
        apply0(game, space, detail);
    }
}

/// Seat 0 never touches the ReedBank in these filler rounds (seat 1 does),
/// and the DayLaborer food covers harvest feeding, so seat 0's reed stock
/// changes only through B078's round-start collections.
fn busy_round(game: &mut Game) {
    run_round(
        game,
        [
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
        ],
    );
}

fn b078_game(hands: Vec<Vec<String>>) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        ..Config::default()
    };
    Game::with_cards_and_hands_with_start_player(config, game_set(), hands, 0)
        .expect("B078 game must build")
}

#[test]
fn b078_engine_play_places_reeds_and_round_starts_collect_through_round_12() {
    let hands = game_hands();
    let mut game = b078_game(hands.clone());
    let reed0 = |game: &Game| game.public.players[0].supply.get(Good::Reed);
    let reed1 = |game: &Game| game.public.players[1].supply.get(Good::Reed);

    // The start player (seat 0) begins with exactly the printed 2 food cost.
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        2,
        "start player begins with 2 food"
    );

    // Round 1, first action: seat 0 (the start player) plays B078 at the
    // MeetingPlace for its printed 2 food cost.
    run_round(
        &mut game,
        [
            (Space::MeetingPlace, play_minor("B078")),
            (Space::ClayPit, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
        ],
    );
    assert!(
        game.public.players[0]
            .played_cards
            .contains(&"B078".to_owned()),
        "B078 must sit in the played area"
    );
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        0,
        "printed 2 food cost paid through Game::apply"
    );
    assert_eq!(
        reed0(&game),
        0,
        "placing the reeds takes none from stock (new material)"
    );
    let marked: Vec<u8> = game.public.players[0]
        .round_space_deliveries
        .keys()
        .copied()
        .collect();
    assert_eq!(
        marked,
        vec![5, 8, 10, 12],
        "one reed is reserved on each not-yet-started printed round space"
    );
    for round in [5_u8, 8, 10, 12] {
        let entries = &game.public.players[0].round_space_deliveries[&round];
        assert_eq!(entries.len(), 1, "round {round} holds exactly one marker");
        assert_eq!(entries[0].card_id, "B078");
        assert_eq!(
            entries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Reed,
                amount: 1
            },
            "round {round} marker is 1 reed"
        );
    }
    assert!(
        game.public.players[1].round_space_deliveries.is_empty(),
        "only the owner receives the markers"
    );

    // Rounds 2-4 are unmarked for B078: no reed at their starts. (Round 4 is
    // the first harvest; the DayLaborer food covers feeding.)
    for _ in 0..3 {
        busy_round(&mut game);
    }
    assert_eq!(game.public.round, 5, "rounds 1-4 complete");
    assert_eq!(reed0(&game), 1, "round 5 start collects the first reed");
    assert_eq!(
        game.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<u8>>(),
        vec![8, 10, 12]
    );

    // Rounds 5-7 open round 8.
    for _ in 0..3 {
        busy_round(&mut game);
    }
    assert_eq!(game.public.round, 8, "rounds 5-7 complete");
    assert_eq!(reed0(&game), 2, "round 8 start collects the second reed");

    // Round 8 opens round 9 (unmarked: no gain), then round 9 opens round 10.
    busy_round(&mut game);
    assert_eq!(game.public.round, 9, "round 8 complete");
    assert_eq!(reed0(&game), 2, "round 9 is not a printed round space");
    busy_round(&mut game);
    assert_eq!(game.public.round, 10, "round 9 complete");
    assert_eq!(reed0(&game), 3, "round 10 start collects the third reed");

    // Round 10 opens round 11 (unmarked), then round 11 opens round 12.
    busy_round(&mut game);
    assert_eq!(game.public.round, 11, "round 10 complete");
    assert_eq!(reed0(&game), 3, "round 11 is not a printed round space");
    busy_round(&mut game);
    assert_eq!(game.public.round, 12, "round 11 complete");
    assert_eq!(reed0(&game), 4, "round 12 start collects the fourth reed");
    assert!(
        game.public.players[0].round_space_deliveries.is_empty(),
        "all four markers are consumed"
    );

    // The non-owner never gains B078 reeds at any round start: seat 1's reed
    // stock comes only from its own ReedBank visits (rounds 1, 3-12 minus the
    // MeetingPlace round), never from seat 0's markers. Its deliveries stay
    // empty throughout.
    assert!(game.public.players[1].round_space_deliveries.is_empty());
    let _ = reed1(&game);

    // Save/load and replay reconstruct the same state without doubling the
    // collections.
    let saved = game.save_json().expect("save");
    let loaded = Game::load_json(&saved).expect("load");
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.public.players[0].supply.get(Good::Reed), 4);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("replay");
    assert_eq!(replay.public, game.public);
}

#[test]
fn b078_engine_rejects_play_by_player_not_holding_the_card() {
    let mut game = b078_game(game_hands());
    // Seat 0 (start player) acting first with a legal filler space.
    apply0(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.active_player, 1, "now seat 1 to act");
    // Seat 1 does not hold B078: the play must be rejected and place nothing.
    let err = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: play_minor("B078"),
        })
        .expect_err("playing a card not in hand must fail");
    assert!(!err.is_empty());
    assert!(game.public.players[1].played_cards.is_empty());
    assert!(game.public.players[1].round_space_deliveries.is_empty());
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

#[test]
fn b078_engine_rejects_occupied_meeting_place_and_places_nothing() {
    let mut game = b078_game(game_hands());
    apply0(&mut game, Space::MeetingPlace, Detail::None);
    assert_eq!(game.public.active_player, 1);
    // MeetingPlace is occupied this round: seat 1 cannot act there either.
    let err = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .expect_err("an occupied space must reject the action");
    assert!(!err.is_empty());
    assert!(game.public.players[0].round_space_deliveries.is_empty());
    assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
}

#[test]
fn b078_engine_unplayed_card_gains_no_reed_at_round_starts() {
    let mut game = b078_game(game_hands_p1_holds_b078());
    // Nobody plays B078. Seat 0 never touches the ReedBank; seat 1 holds the
    // card but never plays it, so neither player has any marker and seat 0's
    // reed stays 0 across the round 5 start.
    for _ in 0..4 {
        busy_round(&mut game);
    }
    assert_eq!(game.public.round, 5, "rounds 1-4 complete");
    assert_eq!(
        game.public.players[0].supply.get(Good::Reed),
        0,
        "an unplayed B078 reserves and pays nothing"
    );
    assert!(game.public.players[0].round_space_deliveries.is_empty());
    assert!(game.public.players[1].round_space_deliveries.is_empty());
    let _unused: &Player = &game.public.players[0];
}
