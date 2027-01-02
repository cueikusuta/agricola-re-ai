//! C035 ランタンの家 (Lantern House) — normal-pool regression contract.
//!
//! Printed rules (ledger card_text / data/bga-card-specs/C035.json):
//! - minor improvement, cost 1 wood, printed points 7;
//! - prerequisite: no occupations played;
//! - cannot be played if unplayed cards were already discarded from hand;
//! - while in play, the owner cannot discard unplayed cards from hand;
//! - at end scoring: -1 point per card left in the owner's hand.

use agricola_re_ai::card_zones::{discard_from_hand, CardMoveCtx, CardZoneError};
use agricola_re_ai::cards::{
    can_play, card_set_for_game, CardEffect, CardKind, CardRequirement, PassiveRule, ScoreBonusRule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::evaluation::EvaluationPolicy;
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::policy::{play_to_end, SimpleDetails};
use agricola_re_ai::score::standings_for_game;

const CARD: &str = "C035";

/// Build a normal `card_set_for_game` fixture with C035 in seat 0's hand.
fn game_with_c035(players: usize, seed: u64) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![Vec::new(); players];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone());
        for (seat, hand) in hands.iter_mut().enumerate() {
            if seat == 0 && kind == CardKind::MinorImprovement {
                hand.push(CARD.to_owned());
            }
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(source.by_ref().take(7 - reserved));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("normal C035 fixture")
}

fn play_c035() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    }
}

#[test]
fn c035_is_defined_in_the_normal_pool_with_all_printed_rules() {
    let registry = agricola_re_ai::registry::build_default_registry().expect("registry");
    let card = registry
        .get_by_external(CARD)
        .expect("C035 must be registered");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 7);
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::MaximumOccupations(0),
    }));
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::NoHandDiscard,
    }));
    assert!(card.effects.contains(&CardEffect::Passive {
        rule: PassiveRule::ProhibitHandDiscard,
    }));
    assert!(card.effects.contains(&CardEffect::EndGameBonus {
        rule: ScoreBonusRule::MinusPerHandCard,
    }));
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition(CARD).is_some(),
            "C035 must enter the normal {players}-player deal pool"
        );
    }
}

#[test]
fn c035_enforces_wood_cost_no_occupations_and_no_prior_discard() {
    // No wood: refused, state unchanged.
    let mut game = game_with_c035(2, 35);
    let before = game.save_json().unwrap();
    let err = game.apply(play_c035()).unwrap_err();
    assert!(err.contains("prerequisites are unmet"), "{err}");
    assert_eq!(game.save_json().unwrap(), before);

    // One wood, no occupations, no discard: plays and pays 1 wood.
    game.public.players[0].supply.wood = 1;
    game.apply(play_c035()).expect("legal C035 play");
    assert_eq!(game.public.players[0].supply.wood, 0, "1 wood printed cost");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(game.public.players[0].card_points, 7);
    assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(game.public.players[0].prohibit_hand_discard);
    game.validate().unwrap();

    // Any occupation in play refuses C035 even with wood available.
    let mut occupied = game_with_c035(2, 35);
    let occupation = occupied
        .card_set
        .definitions
        .iter()
        .find(|card| card.kind == CardKind::Occupation)
        .expect("an occupation definition")
        .clone();
    let card = occupied.card_set.definition(CARD).unwrap().clone();
    occupied.public.players[0].supply.wood = 1;
    occupied.public.players[0]
        .played_cards
        .push(occupation.id.clone());
    occupied.public.players[0].card_points += occupation.points;
    assert!(!can_play(
        &occupied.card_set,
        &card,
        &occupied.public.players[0],
        1,
        0
    ));
    let err = occupied.apply(play_c035()).unwrap_err();
    assert!(err.contains("prerequisites are unmet"), "{err}");

    // A prior hand discard refuses C035 even with wood available.
    let mut discarded = game_with_c035(2, 35);
    discarded.public.players[0].supply.wood = 1;
    discarded.public.players[0].has_discarded_from_hand = true;
    assert!(!can_play(
        &discarded.card_set,
        &card,
        &discarded.public.players[0],
        1,
        0
    ));
    let before = discarded.save_json().unwrap();
    let err = discarded.apply(play_c035()).unwrap_err();
    assert!(err.contains("prerequisites are unmet"), "{err}");
    assert_eq!(discarded.save_json().unwrap(), before);
}

#[test]
fn c035_blocks_hand_discard_and_scores_minus_one_per_remaining_hand_card() {
    let mut game = game_with_c035(2, 35);
    game.public.players[0].supply.wood = 1;
    game.apply(play_c035()).expect("play C035");

    // Passive installed through the canonical play path.
    assert!(game.public.players[0].prohibit_hand_discard);
    let own = game.cards.hands[0][0].clone();
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    assert!(matches!(
        discard_from_hand(&mut ctx, 0, &own),
        Err(CardZoneError::PrerequisiteFailed(_))
    ));

    // Printed 7 stays in `cards`; -1 per remaining hand card in `card_bonus`.
    let hand_len = game.cards.hands[0].len();
    assert_eq!(hand_len, 13);
    let standings = standings_for_game(&game).expect("standings");
    let owner = &standings.scores[0];
    assert_eq!(owner.categories["cards"], 7);
    assert_eq!(owner.categories["card_bonus"], -(hand_len as i32));
    let other = &standings.scores[1];
    assert_eq!(other.categories["card_bonus"], 0, "owner-scoped penalty");

    // Save -> load -> replay keeps the same state and standings.
    let saved = game.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(standings_for_game(&restored).unwrap(), standings);
    let replay = Game::replay_with_cards(
        game.config.clone(),
        (*game.card_set).clone(),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(standings_for_game(&replay).unwrap(), standings);

    // Finish the normal game; final standings survive save/load and replay.
    play_to_end(&mut game, &EvaluationPolicy, &SimpleDetails).expect("play to end");
    assert!(game.public.finished);
    let final_standings = standings_for_game(&game).unwrap();
    let final_saved = game.save_json().unwrap();
    let final_restored = Game::load_json(&final_saved).unwrap();
    assert_eq!(
        standings_for_game(&final_restored).unwrap(),
        final_standings
    );
    let final_replay = Game::replay_with_cards(
        game.config.clone(),
        (*game.card_set).clone(),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(final_replay.state_hash(), game.state_hash());
    assert_eq!(standings_for_game(&final_replay).unwrap(), final_standings);
}
