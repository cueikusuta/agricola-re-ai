//! A096 受注生産職人 (Task Artisan) scenario tests for the gaps left by
//! `tests/ch07_round_start_phase_cards.rs` (`tests/` is a protected path in
//! this change).
//!
//! The ch07 suite pins the definition (occupation, empty cost, 0 points, the
//! `OnPlayGain` + `StartRoundGainIfStoneSpaceRevealed` shape) and drives the
//! preparation-phase stone-space reveal through the real `Game::start_round`
//! for an owner whose card entered the played area without the play chain.
//! What it never exercises is the printed on-play half through the real
//! Lessons play chain, the Lessons occupation fee boundary, the owner-only
//! scope of both triggers against the round's start player, and the timing
//! interplay (a quarry revealed while the card is still in hand grants
//! nothing; playing inside a quarry round grants exactly the on-play wood,
//! not a second wood for the already-revealed space).
//!
//! Printed authority: `data/bga-card-base-ledger.csv` (A096: 「このカードを
//! 出したときと、準備フェイズに新たに石材の累積スペースが登場するたびに、
//! 木材1と「小さい進歩」アクションを得る。」) and
//! `data/bga-card-specs/A096.json`.

use crate::cards::{card_set_for_game, CardKind};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, RoundCard, Space};

/// A 2-player game whose registry-backed set contains A096 (the card joins
/// the default pool through `verified_round_start_phase_cards`).
fn game_2p(seed: u64) -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("A096 scenario game setup")
}

/// Seat 0 holds A096 in hand: the single copy is relocated out of wherever
/// the deal put it, so every card keeps exactly one home.
fn game_with_a096_in_hand(seed: u64) -> Game {
    let mut game = game_2p(seed);
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "A096");
    }
    game.cards.undealt.retain(|id| id != "A096");
    // Keep the wood-only scenarios independent of random playable minors.
    for id in std::mem::take(&mut game.cards.hands[0]) {
        let kind = game.card_set.definition(&id).unwrap().kind;
        if kind == CardKind::Occupation {
            game.cards.hands[0].push(id);
        } else {
            game.cards.undealt.push(id);
        }
    }
    game.cards.hands[0].push("A096".to_string());
    game
}

/// Play A096 from seat 0's hand through the real Lessons placement chain:
/// fee validation, hand -> played zone move, then the play dispatch that
/// fires `OnPlayGain { Wood, 1 }`.
fn play_a096(game: &mut Game) {
    game.public.active_player = 0;
    game.apply_with_decisions(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A096".to_string(),
        },
    })
    .expect("A096 has no play cost and must be playable at Lessons");
}

/// A096-on-play: the printed 「このカードを出したとき」 half grants the player
/// who played the card exactly 1 wood through the real Lessons chain. The
/// card carries no play cost and the first occupation at Lessons charges no
/// fee, so the play succeeds from an empty purse; the opponent gains nothing
/// and no decision is raised.
#[test]
fn a096_on_play_grants_the_player_one_wood_with_no_cost_and_no_fee() {
    let mut game = game_with_a096_in_hand(42);
    game.public.players[0].supply.food = 0;
    let opponent_wood = game.public.players[1].supply.wood;

    play_a096(&mut game);

    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "the on-play effect grants exactly 1 wood"
    );
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "an empty card cost plus the free first occupation charges no food"
    );
    assert_eq!(
        game.public.players[1].supply.wood, opponent_wood,
        "only the player who played A096 gains wood"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A096"),
        "A096 enters the played area"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == "A096"),
        "A096 leaves the hand"
    );
    assert!(game.pending.is_none(), "A096 raises no decision");
    game.validate().expect("the played game must stay valid");
}

/// A096-on-play with the Lessons fee: the second occupation at Lessons
/// charges 1 food. The fee is independent of the printed effect — the wood
/// lands even though the purse is emptied by the charge.
#[test]
fn a096_on_play_grants_wood_even_when_the_lessons_fee_is_paid() {
    let mut game = game_with_a096_in_hand(7);
    // Mirror a completed first occupation play (zone move only, no effects):
    // the fee counts occupations already in the played area.
    let first_occupation = game.cards.hands[0]
        .iter()
        .filter(|id| id.as_str() != "A096")
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .cloned()
        .expect("seat 0 holds a second occupation for the fee boundary");
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != &first_occupation);
    }
    game.cards.undealt.retain(|id| id != &first_occupation);
    game.public.players[0]
        .played_cards
        .push(first_occupation.clone());
    game.public.players[0].supply.food = 1;

    play_a096(&mut game);

    assert_eq!(
        game.public.players[0].supply.food, 0,
        "the second occupation pays the 1-food Lessons fee"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "the on-play wood lands independently of the fee"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == &first_occupation),
        "the fee source stays in the played area"
    );
    game.validate().expect("the played game must stay valid");
}

/// A096 timing and scope across the round boundary: a quarry revealed while
/// A096 still sits in hand grants nothing; playing inside that quarry round
/// grants exactly the on-play wood (the already-revealed space does not
/// re-grant); a fence round grants nothing; a later quarry grants 1 more to
/// the owner, who is deliberately NOT the round's start player. The opponent
/// never gains.
#[test]
fn a096_grants_only_after_play_and_only_to_the_owner_across_quarry_rounds() {
    let mut game = game_with_a096_in_hand(42);
    // Owner (seat 0) differs from the round's start player (seat 1): both
    // grants must follow the card owner, not the start player.
    game.public.start_player = 1;
    let opponent_wood = game.public.players[1].supply.wood;

    // Arrange rounds 2-4 from the end of the deck (pop order) by swapping
    // existing round cards, so revealed + deck stays a valid 14-card permutation.
    if let Some(rev_pos) = game
        .public
        .revealed
        .iter()
        .position(|&c| c == RoundCard::Fencing)
    {
        let swap_idx = game
            .hidden_round_deck
            .iter()
            .position(|&c| {
                !matches!(
                    c,
                    RoundCard::WesternQuarry | RoundCard::EasternQuarry | RoundCard::Fencing
                )
            })
            .expect("hidden deck has another non-quarry card");
        std::mem::swap(
            &mut game.public.revealed[rev_pos],
            &mut game.hidden_round_deck[swap_idx],
        );
    }
    let last = game.hidden_round_deck.len() - 1;
    for (offset, card) in [
        (0, RoundCard::WesternQuarry), // round 2
        (1, RoundCard::Fencing),       // round 3
        (2, RoundCard::EasternQuarry), // round 4
    ] {
        let pos = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == card)
            .expect("round card must exist in hidden_round_deck");
        game.hidden_round_deck.swap(last - offset, pos);
    }

    // Timing before the play: round 2 reveals a quarry, but A096 is still in
    // hand — the preparation-phase trigger passes with no owner.
    game.start_round().expect("advance to round 2");
    assert_eq!(
        game.public.revealed.last().copied(),
        Some(RoundCard::WesternQuarry),
        "round 2 reveals the Western Quarry"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "a quarry before the card is played grants nothing"
    );

    // Play inside the quarry round: exactly the on-play wood — the
    // already-revealed quarry must not grant a second time.
    play_a096(&mut game);
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "playing in a quarry round grants only the on-play wood"
    );

    // A non-stone reveal after the play grants nothing.
    game.start_round().expect("advance to round 3");
    assert_eq!(
        game.public.revealed.last().copied(),
        Some(RoundCard::Fencing),
        "round 3 reveals Fencing"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "a fence round grants no wood"
    );

    // Timing after the play: the next newly revealed quarry grants 1 more.
    game.start_round().expect("advance to round 4");
    assert_eq!(
        game.public.revealed.last().copied(),
        Some(RoundCard::EasternQuarry),
        "round 4 reveals the Eastern Quarry"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 2,
        "a quarry after the play grants exactly 1 more wood"
    );
    assert_eq!(
        game.public.players[1].supply.wood, opponent_wood,
        "the non-owner never gains, even as the start player"
    );
    assert!(game.pending.is_none(), "A096 raises no decision");
    game.validate()
        .expect("the game must stay valid across rounds");
}

#[test]
fn a096_minor_action_pays_and_resumes_on_play_and_quarry_reveal() {
    use crate::pending::PendingResolution;

    for on_play in [true, false] {
        let mut game = game_with_a096_in_hand(42);
        if !on_play {
            play_a096(&mut game);
            assert!(game.pending.is_none());
            game.public.start_player = 1;
            let deck = &mut game.hidden_round_deck;
            let pos = deck
                .iter()
                .position(|c| *c == RoundCard::WesternQuarry)
                .unwrap();
            let last = deck.len() - 1;
            deck.swap(pos, last);
        }
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "A005");
        }
        game.cards.undealt.retain(|id| id != "A005");
        game.cards.hands[0].push("A005".into());
        game.public.players[0].supply.food = 1;
        let wood = game.public.players[0].supply.wood;
        if on_play {
            play_a096(&mut game);
        } else {
            game.start_round().unwrap();
        }
        assert_eq!(game.pending.as_ref().unwrap().player, 0);
        assert_eq!(game.public.players[0].supply.wood, wood + 1);
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: "A005".into(),
            }),
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert_eq!(owner.supply.wood, wood + 1);
        assert!(owner.played_cards.iter().any(|id| id == "A005"));
        assert!(game.pending.is_none());
        game.validate().unwrap();
    }
}
