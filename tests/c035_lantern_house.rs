//! C035 ランタンの家 (Lantern House) — controlled-game regression contract.
//!
//! Printed rules (ledger card_text / data/bga-card-specs/C035.json):
//! - minor improvement, cost 1 wood, printed points 7;
//! - prerequisite: no occupations played;
//! - cannot be played if unplayed cards were already discarded from hand;
//! - while in play, the owner cannot discard unplayed cards from hand;
//! - at end scoring: -1 point per card left in the owner's hand.
//!
//! C035 lives in `new_mechanism_card_definitions` and is intentionally held
//! out of the shared deal pool (`LIVE_MECHANISM_CARD_IDS`) pending the
//! separate multi-card pool-admission step described in
//! `docs/vocab-design/end-scoring-context.md`. Each fixture uses the real
//! C035 definition with the verified two-player preset.

use agricola_re_ai::card_zones::{discard_from_hand, CardMoveCtx, CardZoneError};
use agricola_re_ai::cards::{
    can_play, new_mechanism_card_definitions, verified_basic_card_set, CardDefinition, CardEffect,
    CardKind, CardRequirement, PassiveRule, ScoreBonusRule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::evaluation::EvaluationPolicy;
use agricola_re_ai::model::{Config, Game, Good, Space};
use agricola_re_ai::policy::{play_to_end, SimpleDetails};
use agricola_re_ai::score::standings_for_game;

const CARD: &str = "C035";

fn c035_definition(players: usize) -> CardDefinition {
    new_mechanism_card_definitions(players)
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("C035 must be defined in new_mechanism_card_definitions")
}

/// Two-player fixture whose seat 0 hand carries the real C035 definition.
fn game_with_c035(seed: u64) -> (Game, Vec<Vec<String>>) {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    set.definitions.push(c035_definition(2));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = set
            .definitions
            .iter()
            .filter(|card| card.id != CARD && card.kind == kind)
            .map(|card| card.id.clone());
        for (seat, hand) in hands.iter_mut().enumerate() {
            if seat == 0 && kind == CardKind::MinorImprovement {
                hand.push(CARD.to_owned());
            }
            let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(source.by_ref().take(7 - reserved));
        }
    }
    let game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        set,
        hands.clone(),
        0,
    )
    .expect("controlled C035 fixture");
    (game, hands)
}

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_c035() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    }
}

/// Legal organic opening: seat 0 takes Forest (3 wood), seat 1 takes Reed Bank,
/// then seat 0 plays C035 with Meeting Place. No setup edits, so the event log
/// replays from the initial deal.
fn play_forest_and_c035(game: &mut Game) {
    game.apply(plain(Space::Forest)).expect("seat 0 Forest");
    game.apply(plain(Space::ReedBank))
        .expect("seat 1 Reed Bank");
    assert_eq!(game.public.active_player, 0);
    game.apply(play_c035()).expect("legal C035 play");
}

fn replay_controlled(game: &Game, hands: &[Vec<String>]) -> Game {
    Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        Some(hands.to_vec()),
        Some(0),
        &game.log.events,
    )
    .expect("organic replay of controlled deal")
}

#[test]
fn c035_is_defined_with_all_printed_rules_for_every_player_count() {
    for players in 2..=4 {
        let card = c035_definition(players);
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
    }
}

#[test]
fn c035_enforces_wood_cost_no_occupations_and_no_prior_discard() {
    // No wood: refused by cost, state unchanged.
    let (mut game, _) = game_with_c035(35);
    let before = game.save_json().unwrap();
    let err = game.apply(play_c035()).unwrap_err();
    assert!(err.contains("insufficient goods"), "{err}");
    assert_eq!(game.save_json().unwrap(), before);

    // Legal organic play: Forest gives 3 wood; C035 pays exactly 1 wood.
    let (mut game, _) = game_with_c035(35);
    play_forest_and_c035(&mut game);
    assert_eq!(
        game.public.players[0].supply.wood, 2,
        "3 - 1 wood printed cost"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert_eq!(game.public.players[0].card_points, 7);
    assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(game.public.players[0].prohibit_hand_discard);
    game.validate().unwrap();

    // Any occupation in play refuses C035 even with wood available.
    let (mut occupied, _) = game_with_c035(35);
    let occupation = occupied
        .card_set
        .definitions
        .iter()
        .find(|card| card.kind == CardKind::Occupation)
        .expect("an occupation definition")
        .clone();
    let card = c035_definition(2);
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
    let (mut discarded, _) = game_with_c035(35);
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
    let (mut game, hands) = game_with_c035(35);
    play_forest_and_c035(&mut game);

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
    let replay = replay_controlled(&game, &hands);
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.log.events, game.log.events);
    assert_eq!(standings_for_game(&replay).unwrap(), standings);

    // Finish the game; final standings survive save/load and replay.
    play_to_end(&mut game, &EvaluationPolicy, &SimpleDetails).expect("play to end");
    assert!(game.public.finished);
    let final_standings = standings_for_game(&game).unwrap();
    let final_saved = game.save_json().unwrap();
    let final_restored = Game::load_json(&final_saved).unwrap();
    assert_eq!(
        standings_for_game(&final_restored).unwrap(),
        final_standings
    );
    let final_replay = replay_controlled(&game, &hands);
    assert_eq!(final_replay.state_hash(), game.state_hash());
    assert_eq!(final_replay.log.events, game.log.events);
    assert_eq!(standings_for_game(&final_replay).unwrap(), final_standings);
}
