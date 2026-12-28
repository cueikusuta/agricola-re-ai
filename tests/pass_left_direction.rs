//! Issue #2226: a printed "pass to the left neighbour's hand" card must
//! reach the clockwise next seat — the player whose turn is next —
//! through every live pass mechanism, in 3- and 4-player games.
//!
//! Two mechanisms move a card into the left neighbour's hand:
//!
//! 1. The post-play destination of the played card itself, reached through
//!    both definition encodings: the declarative
//!    `post_play: LeftNeighborHand` field (B007) and the legacy
//!    `CardEffect::PostPlayPassLeft` marker (B004). Both land in
//!    `card_zones::handle_post_play_destination`.
//! 2. B003 Moonshine's drawn occupation, which is passed hand-to-hand by
//!    `card_events::on_play` when the owner does not pay the 2-food fee.
//!
//! The synthetic both-encodings coverage already lives in
//! `tests/ch02_b_onplay_simple.rs`
//! (`pass_left_both_encodings_preserve_scores_in_three_and_four_player_games`);
//! these tests repeat the check with the real printed B003/B004/B007
//! definitions through `Game::apply`, for every owning seat including the
//! wraparound seat, and compare against plain `(owner + 1) % players`
//! arithmetic rather than any transfer helper.

use agricola_re_ai::cards::{
    verified_b_onplay_simple_cards, verified_band_b_cards, CardDefinition, CardKind, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn dummy_def(id: &str, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn real_band_b_def(card_id: &str) -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == card_id)
        .unwrap_or_else(|| panic!("{card_id} must be defined in verified_band_b_cards"))
}

/// A valid game in which `owner` (the start/active player) holds the real
/// `traveler` definition plus dummy filler cards, mirroring the fixture
/// shape of the ch02 pass-left regression.
fn game_with_traveler(players: usize, owner: usize, traveler: CardDefinition) -> Game {
    let card_id = traveler.id.clone();
    let mut definitions = vec![traveler];
    let mut hands = vec![vec![]; players];
    for (seat, hand) in hands.iter_mut().enumerate() {
        if seat == owner {
            hand.push(card_id.clone());
        }
        for n in 0..(7 - usize::from(seat == owner)) {
            let id = format!("pass_left_minor_{seat}_{n}");
            definitions.push(dummy_def(&id, CardKind::MinorImprovement));
            hand.push(id);
        }
        for n in 0..7 {
            let id = format!("pass_left_occupation_{seat}_{n}");
            definitions.push(dummy_def(&id, CardKind::Occupation));
            hand.push(id);
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            ..Config::default()
        },
        CardSet { definitions },
        hands,
        owner,
    )
    .unwrap_or_else(|e| panic!("{card_id} fixture game must build: {e}"))
}

fn play_minor(game: &mut Game, card_id: &str) {
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_owned(),
        },
    })
    .unwrap_or_else(|e| panic!("playing {card_id} via MeetingPlace must succeed: {e}"));
    assert!(!game.has_pending(), "playing {card_id} opens no decision");
}

fn assert_only_seat_holds(game: &Game, card_id: &str, expected_seat: usize) {
    for seat in 0..game.public.players.len() {
        let count = game.cards.hands[seat]
            .iter()
            .filter(|id| id.as_str() == card_id)
            .count();
        assert_eq!(
            count,
            usize::from(seat == expected_seat),
            "{card_id} must be in seat {expected_seat}'s hand only (seen at seat {seat})"
        );
        assert!(
            !game.public.players[seat]
                .played_cards
                .iter()
                .any(|id| id == card_id),
            "{card_id} must not stay in any played area (seat {seat})"
        );
    }
}

/// Canonical save-path round-trip for the B003 fixture, whose direct
/// `supply.set(Good::Food, 0)` edit after construction is not part of the
/// recorded events, so organic replay from the deal-time initial state
/// cannot reconstruct it (`replay prestate hash mismatch` on load). This
/// follows the established hand-rigged-fixture precedent (E023/E130):
/// assert `save_json` + deserialize preserves both hashes instead.
fn assert_canonical_save_round_trips(game: &Game) {
    game.validate().expect("pass-left state must stay valid");
    let saved = game.save_json().expect("save");
    let restored: Game = serde_json::from_str(&saved).expect("deserialize the save");
    assert_eq!(
        restored.state_hash(),
        game.state_hash(),
        "save/reload preserves state hash"
    );
    assert_eq!(
        restored.integrity_hash(),
        game.integrity_hash(),
        "save/reload preserves integrity hash"
    );
}

fn assert_save_round_trips(game: &Game) {
    game.validate().expect("pass-left state must stay valid");
    let save = game.save_json().expect("state must serialize");
    assert_eq!(
        Game::load_json(&save)
            .expect("save must reload")
            .save_json()
            .expect("reloaded state must serialize"),
        save,
        "pass-left state must round-trip through save/load"
    );
}

/// Mechanism 1, both encodings: B004 (legacy `PostPlayPassLeft` effect)
/// and B007 (declarative `post_play: LeftNeighborHand`) pass themselves
/// to the clockwise next seat.
#[test]
fn pass_to_left_real_cards_reach_clockwise_next_seat_in_3_and_4_player_games() {
    for players in 3..=4 {
        for owner in 0..players {
            let left = (owner + 1) % players;
            for card_id in ["B004", "B007"] {
                let mut game = game_with_traveler(players, owner, real_band_b_def(card_id));
                assert_eq!(game.public.active_player, owner);
                let food_before = game.public.players[owner].supply.get(Good::Food);
                let wood_before = game.public.players[owner].supply.get(Good::Wood);

                play_minor(&mut game, card_id);

                // The printed on-play gains still resolve for the owner:
                // B007 gains 2 food (no bottom-row majors in the fixture);
                // B004 gains wood only per own person on an accumulation
                // space, and the MeetingPlace placement is not one.
                let owner_player = &game.public.players[owner];
                match card_id {
                    "B007" => assert_eq!(
                        owner_player.supply.get(Good::Food),
                        food_before + 2,
                        "B007 printed food gain"
                    ),
                    "B004" => assert_eq!(
                        owner_player.supply.get(Good::Wood),
                        wood_before,
                        "B004 gains no wood without a person on an accumulation space"
                    ),
                    _ => unreachable!(),
                }
                assert_only_seat_holds(&game, card_id, left);
                assert_save_round_trips(&game);
            }
        }
    }
}

/// Mechanism 2: B003 draws the ID-sorted-first occupation from the hand
/// and, when the owner cannot pay the 2-food fee, passes that drawn
/// occupation to the left neighbour; B003 itself then passes left through
/// the post-play destination as well.
#[test]
fn pass_to_left_b003_drawn_occupation_reaches_clockwise_next_seat() {
    let b003 = verified_b_onplay_simple_cards()
        .into_iter()
        .find(|card| card.id == "B003")
        .expect("B003 must be defined in verified_b_onplay_simple_cards");
    for players in 2..=4 {
        for owner in 0..players {
            let left = (owner + 1) % players;
            let mut game = game_with_traveler(players, owner, b003.clone());
            game.public.players[owner].supply.set(Good::Food, 0);
            // Deterministic draw (see handle_moonshine): the ID-sorted
            // first occupation in the owner's hand.
            let drawn = format!("pass_left_occupation_{owner}_0");

            play_minor(&mut game, "B003");

            assert_eq!(
                game.public.players[owner].supply.get(Good::Food),
                0,
                "the pass branch never pays the fee"
            );
            assert_only_seat_holds(&game, "B003", left);
            assert_only_seat_holds(&game, &drawn, left);
            assert_canonical_save_round_trips(&game);
        }
    }
}
