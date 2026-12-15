//! Private discard storage and ordinary MCTS; no rule grants a discard yet.
use agricola_re_ai::card_zones::{
    discard_from_hand, move_card, CardMoveCtx, CardZone, CardZoneError,
};
use agricola_re_ai::cards::{verified_basic_card_set, CardState};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::ismcts::{
    DeterminizationSampler, HiddenBeliefState, InformationSetKey, IsPuctSearch,
};
use agricola_re_ai::mcts::sample_game;
use agricola_re_ai::model::{Config, Game, Space};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use sha2::{Digest, Sha256};

fn game() -> Game {
    Game::with_cards(
        Config {
            seed: 21,
            ..Config::default()
        },
        verified_basic_card_set(2).unwrap(),
    )
    .unwrap()
}

fn zones(game: &mut Game) -> CardMoveCtx<'_> {
    CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    }
}

fn discard(game: &mut Game, player: usize, indices: &[usize]) -> Vec<String> {
    let ids: Vec<_> = indices
        .iter()
        .map(|&i| game.cards.hands[player][i].clone())
        .collect();
    let mut ctx = zones(game);
    for id in &ids {
        discard_from_hand(&mut ctx, player, id).unwrap();
    }
    ids
}

#[test]
fn discard_has_exactly_one_location_and_an_ordered_private_snapshot() {
    let mut game = game();
    // Exercise the same rule primitive a future card effect will use, not a
    // standalone Game action or a fictitious replay event.
    let ids = discard(&mut game, 1, &[1, 0]);
    assert_eq!(game.cards.discarded_for(1), ids);
    assert_eq!(game.public.players[1].hand_size, 12);
    assert!(game.public.players[1].has_discarded_from_hand);
    assert!(!game.public.players[0].has_discarded_from_hand);
    game.validate().unwrap();

    let value = serde_json::to_string(&game.cards).unwrap();
    let restored: CardState = serde_json::from_str(&value).unwrap();
    assert_eq!(restored, game.cards);
    assert_eq!(restored.discarded_for(1), ids);
    assert!(restored
        .validate_initial_distribution(&game.card_set, &game.public.players)
        .is_err());
    let mut duplicate = restored;
    duplicate.undealt.push(ids[0].clone());
    assert!(duplicate
        .validate_location_invariant(&game.card_set, &game.public.players)
        .is_err());
}

#[test]
fn wrong_owner_return_to_pool_and_c035_protection_do_not_change_the_farm() {
    let mut game = game();
    let other = game.cards.hands[1][0].clone();
    let before = game.state_hash();
    assert!(move_card(
        &mut zones(&mut game),
        &other,
        CardZone::Hand { player: 1 },
        CardZone::Discard { player: 0 },
    )
    .is_err());
    assert_eq!(game.state_hash(), before);

    let id = discard(&mut game, 1, &[0]).pop().unwrap();
    let before = game.state_hash();
    assert!(move_card(
        &mut zones(&mut game),
        &id,
        CardZone::Discard { player: 1 },
        CardZone::Undealt,
    )
    .is_err());
    assert_eq!(game.state_hash(), before);

    // The existing C035 rule flag must be enforced before moving the card
    // or recording history. Wiring that flag to a card is a separate change.
    game.public.players[0].prohibit_hand_discard = true;
    let before = (game.cards.clone(), game.public.players.clone());
    let own = game.cards.hands[0][0].clone();
    assert!(matches!(
        discard_from_hand(&mut zones(&mut game), 0, &own),
        Err(CardZoneError::PrerequisiteFailed(_))
    ));
    assert_eq!((game.cards.clone(), game.public.players.clone()), before);
    game.validate().unwrap();
}

#[test]
fn only_the_discarding_seat_can_observe_which_cards_and_in_what_order() {
    let mut a = game();
    let mut b = game();
    let mut c = game();
    let ids = discard(&mut a, 1, &[0, 1]);
    discard(&mut b, 1, &[1, 0]);
    discard(&mut c, 1, &[2, 3]);
    let owner = a.observation(1).unwrap();
    let other = a.observation(0).unwrap();
    assert_eq!(owner.own_discarded, ids);
    assert_ne!(owner, b.observation(1).unwrap());
    assert_ne!(a.state_hash(), b.state_hash());
    assert_eq!(owner.discard_counts, [0, 2]);
    assert_eq!(other.discard_counts, [0, 2]);
    assert!(other.own_discarded.is_empty());
    assert_eq!(other, b.observation(0).unwrap());
    assert_eq!(other, c.observation(0).unwrap());
    let other_key = InformationSetKey::from_observation(&other);
    assert_eq!(
        other_key,
        InformationSetKey::from_observation(&b.observation(0).unwrap())
    );
    assert_eq!(
        other_key,
        InformationSetKey::from_observation(&c.observation(0).unwrap())
    );
    // Isolate the aggregate input from the other public-state fields.
    let mut altered_counts = other.clone();
    altered_counts.discard_counts[1] = 1;
    assert_ne!(
        other_key,
        InformationSetKey::from_observation(&altered_counts)
    );
    let mut rng = ChaCha8Rng::seed_from_u64(21);
    let mut fast_key = |obs| {
        IsPuctSearch::default()
            .search_from_observation(obs, &[Space::Forest], &[], &mut rng, None)
            .unwrap()
            .diagnostics
            .info_set_digest
    };
    let reordered = b.observation(1).unwrap();
    assert_eq!(owner.hand, reordered.hand);
    assert_ne!(fast_key(&owner), fast_key(&reordered));
    let value = serde_json::to_value(other).unwrap();
    assert!(value.get("own_discarded").is_none());
    assert!(value.get("discarded").is_none());
}

#[test]
fn mcts_reconstructs_both_views_without_recycling_known_discards() {
    let mut game = game();
    let ids = discard(&mut game, 1, &[0, 7]);
    for viewer in [0, 1] {
        let obs = game.observation(viewer).unwrap();
        for seed in 0..8 {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let sampled = sample_game(&obs, &mut rng).expect("valid observation with discards");
            assert_eq!(sampled.observation(viewer).unwrap(), obs);
            sampled
                .cards
                .validate_location_invariant(&sampled.card_set, &sampled.public.players)
                .unwrap();
            let simulated_discards = sampled.cards.discarded_for(1);
            assert_eq!(simulated_discards.len(), 2);
            if viewer == 1 {
                assert_eq!(simulated_discards, ids);
            }
            for id in simulated_discards {
                assert!(!sampled.cards.undealt.contains(id));
                assert!(sampled.cards.hands.iter().all(|hand| !hand.contains(id)));
            }
        }
    }
    let obs = game.observation(1).unwrap();
    let belief = HiddenBeliefState::from_observation(&obs).unwrap();
    let sampler = DeterminizationSampler {
        verify_observation_consistency: false,
        ..DeterminizationSampler::new()
    };
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    assert!(sampler.sample_world(&obs, &belief, &mut rng).is_err());
}

#[test]
fn legacy_v5_and_normal_saved_games_do_not_add_empty_discard_fields() {
    let fixture = include_str!("fixtures/v5/cards_2p_seed7_r3.json");
    assert!(Game::load_json(fixture).is_ok());
    let mut game = game();
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let save = game.save_json().unwrap();
    let restored = Game::load_json(&save).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
    let saved: serde_json::Value = serde_json::from_str(&save).unwrap();
    assert!(saved["cards"].get("discarded").is_none());
    let observation = serde_json::to_value(game.observation(0).unwrap()).unwrap();
    assert!(observation.get("own_discarded").is_none());
    assert!(observation.get("discard_counts").is_none());
}

#[test]
fn no_discard_information_set_key_is_byte_for_byte_compatible() {
    let mut observation = game().observation(0).unwrap();
    let mut own_hand = observation.hand.clone();
    own_hand.sort();
    let legacy_material = serde_json::to_vec(&(
        observation.player_id,
        &observation.public,
        &own_hand,
        &observation.hand_counts,
        &[] as &[()],
    ))
    .unwrap();
    let legacy_digest = format!("{:x}", Sha256::digest(legacy_material));
    assert_eq!(
        InformationSetKey::from_observation(&observation).digest,
        legacy_digest
    );
    observation.discard_counts = vec![0, 0];
    assert_eq!(
        InformationSetKey::from_observation(&observation).digest,
        legacy_digest
    );
}
