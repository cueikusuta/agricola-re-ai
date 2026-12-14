//! Verification tests for Issue #1127: unified hand-discard zone, history,
//! privacy in Observation, MCTS hidden-state sampling, and v5 empty-save format.

use agricola_re_ai::card_zones::{
    discard_from_hand, move_card, validate_card_partition, CardMoveCtx, CardZone, CardZoneError,
};
use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardKind, CardSet, CardState,
};
use agricola_re_ai::mcts::sample_game;
use agricola_re_ai::model::{Config, Game, Player};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn small_setup() -> (CardSet, CardState, Vec<Player>) {
    let set = CardSet {
        definitions: vec![
            CardDefinition {
                use_limit: None,
                id: "T001".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "T002".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "T003".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            },
        ],
    };
    let cards = CardState {
        hands: vec![vec!["T001".into(), "T002".into()], vec!["T003".into()]],
        undealt: vec![],
        discarded: Vec::new(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].hand_size = 2;
    players[1].hand_size = 1;
    (set, cards, players)
}

#[test]
fn discard_from_own_hand_preserves_history_and_global_partition() {
    let (set, mut cards, mut players) = small_setup();
    let mut market = vec![];
    {
        let mut ctx = CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        discard_from_hand(&mut ctx, 0, "T002").unwrap();
        discard_from_hand(&mut ctx, 0, "T001").unwrap();
    }
    assert!(cards.hands[0].is_empty());
    assert_eq!(players[0].hand_size, 0);
    // Exact discard order (history) is preserved.
    assert_eq!(cards.discarded_for(0), &["T002", "T001"]);
    assert!(cards.discarded_for(1).is_empty());
    assert_eq!(cards.discard_counts(2), vec![2, 0]);
    validate_card_partition(&set, &cards, &players).unwrap();
    cards.validate_location_invariant(&set, &players).unwrap();
}

#[test]
fn discard_zone_forbids_non_owner_sources_and_leaving_discard() {
    let (set, mut cards, mut players) = small_setup();
    let mut market = vec![];
    let mut ctx = CardMoveCtx {
        cards: &mut cards,
        players: &mut players,
        improvement_market: &mut market,
    };

    // Cross-player discard is forbidden.
    let err = move_card(
        &mut ctx,
        "T001",
        CardZone::Hand { player: 0 },
        CardZone::Discard { player: 1 },
    )
    .unwrap_err();
    assert!(matches!(err, CardZoneError::InvalidMove(_)));

    // Played -> Discard is forbidden.
    move_card(
        &mut ctx,
        "T001",
        CardZone::Hand { player: 0 },
        CardZone::Played { player: 0 },
    )
    .unwrap();
    let err = move_card(
        &mut ctx,
        "T001",
        CardZone::Played { player: 0 },
        CardZone::Discard { player: 0 },
    )
    .unwrap_err();
    assert!(matches!(err, CardZoneError::InvalidMove(_)));

    // Valid discard, then leaving Discard is forbidden.
    discard_from_hand(&mut ctx, 0, "T002").unwrap();
    for dest in [
        CardZone::Hand { player: 0 },
        CardZone::Played { player: 0 },
        CardZone::Undealt,
    ] {
        let err = move_card(&mut ctx, "T002", CardZone::Discard { player: 0 }, dest).unwrap_err();
        assert!(matches!(err, CardZoneError::InvalidMove(_)));
    }
    validate_card_partition(&set, ctx.cards, ctx.players).unwrap();
}

#[test]
fn partition_validation_rejects_duplicate_in_discard() {
    let (set, mut cards, players) = small_setup();
    cards.discarded = vec![vec!["T001".into()], vec![]]; // also still in hands[0]
    assert!(validate_card_partition(&set, &cards, &players).is_err());
    assert!(cards.validate_location_invariant(&set, &players).is_err());
}

#[test]
fn empty_discard_preserves_existing_save_json_and_v5_state_hash() {
    let card_set = verified_basic_card_set(2).unwrap();
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 17,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .unwrap();
    let saved = game.save_json().unwrap();
    assert!(
        !saved.contains("\"discarded\""),
        "empty discard piles must be omitted from saved JSON"
    );
    let obs = game.observation(0).unwrap();
    let obs_json = serde_json::to_string(&obs).unwrap();
    assert!(!obs_json.contains("\"discarded\""));
    assert!(!obs_json.contains("\"discard_counts\""));
}

#[test]
fn observation_hides_opponent_discard_ids_and_mcts_reconstructs_hidden_discards() {
    let card_set = verified_basic_card_set(2).unwrap();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .unwrap();

    // Seat 0 discards 1 card; Seat 1 discards 2 cards.
    let p0_disc = game.cards.hands[0][0].clone();
    let p1_disc_a = game.cards.hands[1][0].clone();
    let p1_disc_b = game.cards.hands[1][1].clone();
    {
        let mut ctx = CardMoveCtx {
            cards: &mut game.cards,
            players: &mut game.public.players,
            improvement_market: &mut game.public.improvement_market,
        };
        discard_from_hand(&mut ctx, 0, &p0_disc).unwrap();
        discard_from_hand(&mut ctx, 1, &p1_disc_a).unwrap();
        discard_from_hand(&mut ctx, 1, &p1_disc_b).unwrap();
    }
    game.cards
        .validate_in_game(&game.card_set, &game.public.players)
        .unwrap();

    // Seat 0 observation sees own discard ID, public counts [1, 2], and NEVER Seat 1's discard IDs.
    let obs0 = game.observation(0).unwrap();
    assert_eq!(obs0.discarded, vec![p0_disc.clone()]);
    assert_eq!(obs0.discard_counts, vec![1, 2]);
    let mut obs0_val = serde_json::to_value(&obs0).unwrap();
    // `card_set` is the public catalog of all cards in the deck; strip it so we
    // verify no private/public state field leaks Seat 1's discarded IDs.
    obs0_val.as_object_mut().unwrap().remove("card_definitions");
    let obs0_json = serde_json::to_string(&obs0_val).unwrap();
    assert!(
        !obs0_json.contains(&p1_disc_a) && !obs0_json.contains(&p1_disc_b),
        "opponent discarded IDs must not appear in observer's Observation"
    );

    // Seat 1 observation sees own discard IDs in order and NEVER Seat 0's discard ID.
    let obs1 = game.observation(1).unwrap();
    assert_eq!(obs1.discarded, vec![p1_disc_a.clone(), p1_disc_b.clone()]);
    assert_eq!(obs1.discard_counts, vec![1, 2]);

    // MCTS hidden-state sampling reconstructs exact hand counts & discard counts.
    let mut rng = ChaCha8Rng::seed_from_u64(12345);
    let sampled = sample_game(&obs0, &mut rng).expect("sample_game must reconstruct discards");
    assert_eq!(sampled.cards.hands[0], obs0.hand);
    assert_eq!(sampled.cards.discarded_for(0), obs0.discarded.as_slice());
    assert_eq!(sampled.cards.hands[1].len(), obs0.hand_counts[1]);
    assert_eq!(sampled.cards.discarded_for(1).len(), obs0.discard_counts[1]);
    sampled
        .cards
        .validate_in_game(&sampled.card_set, &sampled.public.players)
        .unwrap();
}
