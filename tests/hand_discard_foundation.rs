//! Private discard storage and sampled worlds. The card effects that discard
//! have their own tests (`tests/b146_illusionist.rs`).
use agricola_re_ai::card_zones::{
    discard_from_hand, move_card, CardMoveCtx, CardZone, CardZoneError,
};
use agricola_re_ai::cards::{
    card_set_for_game, verified_basic_card_set, CardEffect, CardKind, CardSet, CardState,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::ismcts::{
    DeterminizationSampler, HiddenBeliefState, InformationSetKey, IsPuctSearch,
};
use agricola_re_ai::mcts::sample_game;
use agricola_re_ai::model::{Config, Game, Good, Space};
use rand::{RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

fn game() -> Game {
    game_with_set(verified_basic_card_set(2).unwrap())
}

fn game_with_set(set: CardSet) -> Game {
    Game::with_cards(
        Config {
            seed: 21,
            ..Config::default()
        },
        set,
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
    // Exercise the same rule primitive card effects use, not a standalone
    // Game action or a fictitious replay event.
    let ids = discard(&mut game, 1, &[1, 0]);
    assert_eq!(game.cards.discarded_for(1), ids);
    assert_eq!(game.cards.hands[1].len(), 12);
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

fn fixture_game(players: usize, spare_per_kind: usize) -> Game {
    let mut set = if players == 2 {
        verified_basic_card_set(2).unwrap()
    } else {
        card_set_for_game(players, true)
    };
    let expected = 7 * players + spare_per_kind;
    let mut remaining = [expected, expected];
    set.definitions.retain(|card| {
        let kind = usize::from(card.kind == CardKind::MinorImprovement);
        if remaining[kind] == 0 {
            return false;
        }
        remaining[kind] -= 1;
        true
    });
    assert_eq!(remaining, [0, 0]);
    Game::with_cards(
        Config {
            players,
            seed: 21,
            ..Config::default()
        },
        set,
    )
    .unwrap()
}

#[test]
fn ismcts_nonempty_discards_match_every_view_without_recycling() {
    for players in 2..=4 {
        for spare in [0, 3] {
            let mut original = fixture_game(players, spare);
            for seat in 0..players {
                if players == 4 && seat == 3 {
                    discard(&mut original, seat, &(0..14).rev().collect::<Vec<_>>());
                } else {
                    discard(&mut original, seat, &[7, 1, 0][..=seat % 3]);
                }
            }
            original.validate().unwrap();
            for observer in 0..players {
                let obs = original.observation(observer).unwrap();
                let belief = HiddenBeliefState::from_observation(&obs).unwrap();
                for card in &obs.own_discarded {
                    assert!(!belief.is_card_unknown(card));
                }
                for verify in [false, true] {
                    let sampler = DeterminizationSampler {
                        verify_observation_consistency: verify,
                        ..DeterminizationSampler::new()
                    };
                    for seed in 0..4 {
                        let mut rng = ChaCha8Rng::seed_from_u64(seed);
                        let world = sampler.sample_world(&obs, &belief, &mut rng).unwrap();
                        assert_eq!(world.game.observation(observer).unwrap(), obs);
                        assert_eq!(
                            world.info_set_digest,
                            InformationSetKey::from_observation(&obs).digest
                        );
                        assert_eq!(world.game.cards.discarded_for(observer), obs.own_discarded);
                        world.game.validate().unwrap();
                        assert_eq!(world.game.cards.undealt.len(), spare * 2);
                    }
                }
            }
        }
    }
}

#[test]
fn ismcts_uses_the_observation_not_other_seats_real_discard_order_or_ids() {
    let mut a = fixture_game(3, 3);
    let mut b = a.clone();
    let mut c = a.clone();
    discard(&mut a, 1, &[0, 7]);
    discard(&mut b, 1, &[7, 0]);
    discard(&mut c, 1, &[2, 8]);
    assert_ne!(a.state_hash(), b.state_hash());
    assert_ne!(a.state_hash(), c.state_hash());

    let sampler = DeterminizationSampler::new();
    let sample = |game: &Game, seat, seed| {
        let obs = game.observation(seat).unwrap();
        let belief = HiddenBeliefState::from_observation(&obs).unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        sampler.sample_world(&obs, &belief, &mut rng).unwrap()
    };
    for observer in [0, 2] {
        for seed in 0..4 {
            let aa = sample(&a, observer, seed);
            for actual in [&b, &c] {
                let bb = sample(actual, observer, seed);
                assert_eq!(aa.info_set_digest, bb.info_set_digest);
                assert_eq!(aa.game.state_hash(), bb.game.state_hash());
                assert_eq!(aa.game.cards, bb.game.cards);
            }
        }
    }
    assert_ne!(
        sample(&a, 1, 0).info_set_digest,
        sample(&b, 1, 0).info_set_digest
    );
}

#[test]
fn ismcts_allocates_joint_slots_and_rejects_impossible_observations_even_without_verify() {
    let mut original = fixture_game(3, 0);
    discard(&mut original, 0, &[0]);
    discard(&mut original, 1, &[0, 1]);
    discard(&mut original, 2, &[0, 1]);
    let obs = original.observation(0).unwrap();
    let mut belief = HiddenBeliefState::from_observation(&obs).unwrap();
    let candidate_ids: Vec<_> = belief
        .unknown_occupations
        .iter()
        .chain(&belief.unknown_minors)
        .cloned()
        .collect();
    let remaining: BTreeSet<_> = candidate_ids[..12].iter().cloned().collect();
    for id in &candidate_ids[12..] {
        belief.exclude_card_from_seat(2, id);
    }
    let sampler = DeterminizationSampler {
        verify_observation_consistency: false,
        ..DeterminizationSampler::new()
    };
    let mut rng = ChaCha8Rng::seed_from_u64(1);
    for _ in 0..8 {
        let world = sampler.sample_world(&obs, &belief, &mut rng).unwrap();
        let seat2: BTreeSet<_> = world.game.cards.hands[2].iter().cloned().collect();
        assert_eq!(seat2, remaining);
        assert!(world
            .game
            .cards
            .discarded_for(2)
            .iter()
            .all(|id| !remaining.contains(id)));
        assert_eq!(world.game.observation(0).unwrap(), obs);
    }
    // Each seat still has 12 individually eligible hand cards, but they
    // cannot both fill their hands from the same 12 distinct IDs.
    for id in &candidate_ids[12..] {
        belief.exclude_card_from_seat(1, id);
    }
    assert!(sampler.sample_world(&obs, &belief, &mut rng).is_err());

    let mut malformed = obs.clone();
    malformed.discard_counts.pop();
    assert!(HiddenBeliefState::from_observation(&malformed).is_err());
    assert!(sampler.sample_world(&malformed, &belief, &mut rng).is_err());
    let mut duplicate = obs.clone();
    duplicate.own_discarded[0] = obs.hand[0].clone();
    assert!(HiddenBeliefState::from_observation(&duplicate).is_err());
    // Even a separately supplied belief with the same malformed viewer count
    // cannot disable basic observation validation.
    let mut wrong_hand = obs.clone();
    wrong_hand.hand_counts[0] += 1;
    let mut invalid_belief = HiddenBeliefState::from_observation(&obs).unwrap();
    invalid_belief
        .hand_counts
        .clone_from(&wrong_hand.hand_counts);
    assert!(sampler
        .sample_world(&wrong_hand, &invalid_belief, &mut rng)
        .is_err());

    let cardless = Game::new(Config::default());
    let mut no_cards = cardless.observation(0).unwrap();
    let mut invalid_belief = HiddenBeliefState::from_observation(&no_cards).unwrap();
    no_cards.public.players[1].has_discarded_from_hand = true;
    no_cards.discard_counts = vec![0, 1];
    invalid_belief
        .discard_counts
        .clone_from(&no_cards.discard_counts);
    assert!(HiddenBeliefState::from_observation(&no_cards).is_err());
    assert!(sampler
        .sample_world(&no_cards, &invalid_belief, &mut rng)
        .is_err());

    let mut oversized = obs.clone();
    oversized.discard_counts[2] = usize::MAX;
    let bare = HiddenBeliefState::from_observation(&oversized).unwrap();
    assert!(sampler.sample_world(&oversized, &bare, &mut rng).is_err());
}

#[test]
fn ismcts_hand_exclusions_allow_the_only_possible_discard_cards() {
    let mut original = fixture_game(2, 0);
    let true_discards = discard(&mut original, 1, &[7, 0]);
    let obs = original.observation(0).unwrap();
    let mut belief = HiddenBeliefState::from_observation(&obs).unwrap();
    let only_discard: BTreeSet<_> = belief
        .unknown_occupations
        .iter()
        .chain(&belief.unknown_minors)
        .filter(|id| !true_discards.contains(id))
        .take(2)
        .cloned()
        .collect();
    assert_eq!(only_discard.len(), 2);
    for id in &only_discard {
        belief.exclude_card_from_seat(1, id);
    }
    for verify in [false, true] {
        let sampler = DeterminizationSampler {
            verify_observation_consistency: verify,
            ..DeterminizationSampler::new()
        };
        let mut rng = ChaCha8Rng::seed_from_u64(20);
        let world = sampler.sample_world(&obs, &belief, &mut rng).unwrap();
        let simulated: BTreeSet<_> = world.game.cards.discarded_for(1).iter().cloned().collect();
        assert_eq!(simulated, only_discard);
        assert!(world.game.cards.hands[1]
            .iter()
            .all(|id| !only_discard.contains(id)));
        assert_eq!(world.game.observation(0).unwrap(), obs);
        world.game.validate().unwrap();
    }
}

#[test]
fn ismcts_empty_discard_preserves_fixed_worlds_and_rng_position() {
    // Keep this sampler fixture's exact historical pool and ordering. This
    // test pins empty-discard and RNG behavior, not current 2p eligibility.
    // C141 was next to A050 in that pool before #2161 excluded it.
    let mut replay_set = verified_basic_card_set(2).unwrap();
    let c141 = agricola_re_ai::cards::verified_round_and_harvest_cards()
        .into_iter()
        .find(|card| card.id == "C141")
        .expect("historical C141 definition");
    let next = replay_set
        .definitions
        .iter()
        .position(|card| card.id == "A050")
        .expect("historical C141 position");
    replay_set.definitions.insert(next, c141);
    let current = game_with_set(replay_set);
    // The sampler goldens also include the card-definition hash. Restore the
    // historical A042/A077/A121 effects for the reference side only.
    let mut legacy_set = current.card_set.card_set().clone();
    let hut = legacy_set
        .definitions
        .iter_mut()
        .find(|c| c.id == "A042")
        .unwrap();
    for space in [Space::Copse, Space::Grove] {
        hut.effects.push(CardEffect::AfterWorkerGain {
            space,
            good: Good::Food,
            amount: 1,
        });
    }
    let hod = legacy_set
        .definitions
        .iter_mut()
        .find(|c| c.id == "A077")
        .unwrap();
    hod.effects
        .retain(|e| !matches!(e, CardEffect::AfterAnyWorkerPigMarketGain { .. }));
    // A121 レンガの刻印打ち also fired on 追加授業 (ExtraLessons) when the
    // goldens were captured; #2728 removed that gain. Re-insert it at its
    // historical position (between the Lessons and Clay Pit gains) so the
    // legacy A121 serialization byte-matches the pre-change definition.
    let bricks = legacy_set
        .definitions
        .iter_mut()
        .find(|c| c.id == "A121")
        .unwrap();
    let clay_pit = bricks
        .effects
        .iter()
        .position(|effect| {
            matches!(
                effect,
                CardEffect::AfterWorkerGain {
                    space: Space::ClayPit,
                    ..
                }
            )
        })
        .expect("historical A121 Clay Pit gain");
    bricks.effects.insert(
        clay_pit,
        CardEffect::AfterWorkerGain {
            space: Space::ExtraLessons,
            good: Good::Clay,
            amount: 1,
        },
    );
    // A122 (PR #3282) migrated from two AfterWorkerGain effects in
    // verified_worker_bonus_cards to one AfterWorkerGainBundle in its
    // per-card file. The sampler goldens below were captured against the
    // two-gain serialization, so restore that historical shape for the
    // reference side only (same pattern as the A121 restoration above).
    let pan_baker = legacy_set
        .definitions
        .iter_mut()
        .find(|c| c.id == "A122")
        .unwrap();
    pan_baker.effects = vec![
        CardEffect::AfterWorkerGain {
            space: Space::GrainUtilization,
            good: Good::Clay,
            amount: 2,
        },
        CardEffect::AfterWorkerGain {
            space: Space::GrainUtilization,
            good: Good::Wood,
            amount: 1,
        },
    ];
    // A037 (#2732) gained its optional renovation exchange and entered the
    // 2p pool; the goldens predate that effect. Clear it on the legacy side
    // only (same pattern as A042/A077/A121/A122 above) so the historical
    // sampler fixtures keep matching.
    let bucksaw = legacy_set
        .definitions
        .iter_mut()
        .find(|c| c.id == "A037")
        .unwrap();
    bucksaw.effects.clear();
    // Restore the pre-change forms of the card definitions corrected in the
    // card-verification sweep so the goldens still hash the historical pool.
    for card in &mut legacy_set.definitions {
        match card.id.as_str() {
            "C011" => card
                .effects
                .retain(|e| !matches!(e, CardEffect::Prerequisite { .. })),
            "A135" => {
                for effect in &mut card.effects {
                    if matches!(effect, CardEffect::AllPlayerEndGameBonus { .. }) {
                        *effect = CardEffect::EndGameBonus {
                            rule: agricola_re_ai::cards::ScoreBonusRule::AllAnimalThresholds,
                        };
                    }
                }
            }
            "B037" => {
                card.effects = vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                }]
            }
            "D005" => card.post_play = agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            "C075" => {
                card.cost.clear();
                card.effects = vec![
                    CardEffect::StartRoundGainFromCard {
                        good: Good::Wood,
                        amount: 1,
                        condition: agricola_re_ai::cards::RoundStartCardCondition::None,
                    },
                    CardEffect::BeforeCookingImprovementMoveFromCard { max: 4 },
                ];
            }
            "E031" => card.cost = vec![(Good::Reed, 1)],
            "E038" => {
                card.points = 0;
                card.effects
                    .retain(|e| !matches!(e, CardEffect::Prerequisite { .. }));
            }
            "E052" => {
                card.cost.clear();
                card.points = 0;
                card.effects
                    .retain(|e| !matches!(e, CardEffect::OnPlayPayAlternativeCost { .. }));
            }
            "B038" => {
                card.effects = vec![CardEffect::Passive {
                    rule: agricola_re_ai::cards::PassiveRule::FutureBuildingSite,
                }]
            }
            _ => {}
        }
    }
    let original = game_with_set(legacy_set);

    assert_ne!(
        original.card_set.content_hash(),
        current.card_set.content_hash()
    );
    // Captured against the pre-change sampler, not generated by this test.
    let seeds = [0, 1, 601];
    let sample_seeds = [
        13080132717333068652,
        7424550030962593201,
        11891639939161174237,
    ];
    let next_rng = [
        8029688165364503082,
        4233614498656942649,
        7981455569938224826,
    ];
    let expected = [
        [
            "bc05a2fd0fd537f92d938de1f290cc33dc741902b0d55cbce547a71795821a15",
            "2c6e273a756794b217dcc38db97e5f62239f04c56b1d9d5468cf9be53ece362e",
            "12049a9114b18809093d01e04f6853a352d06f09b1da9622cb2b68a3b1d7cddb",
        ],
        [
            "50d740f2fb60a49ebefe7fb3aec887dbe5ff8240cc7bb83566b3ee72c29bfaa1",
            "d828e663f7deeb3e7f946b23491330ccf0ef19fed9660f70856be1e1dd618978",
            "eb576d864fe39cfbf65cb041937ffa8c017566fa7d2dc4ebc224a10d35ff823e",
        ],
    ];
    for (seat, hashes) in expected.into_iter().enumerate() {
        let obs = original.observation(seat).unwrap();
        let belief = HiddenBeliefState::from_observation(&obs).unwrap();
        let current_obs = current.observation(seat).unwrap();
        let current_belief = HiddenBeliefState::from_observation(&current_obs).unwrap();
        let serialized = serde_json::to_value(&belief).unwrap();
        assert!(serialized.get("discard_counts").is_none());
        assert!(serialized.get("own_discarded").is_none());
        let legacy: HiddenBeliefState = serde_json::from_value(serialized.clone()).unwrap();
        let mut zeros = obs.clone();
        zeros.discard_counts = vec![0; obs.public.players.len()];
        assert_eq!(HiddenBeliefState::from_observation(&zeros).unwrap(), legacy);
        let mut verbose_json = serialized;
        verbose_json["discard_counts"] = serde_json::json!(zeros.discard_counts);
        let verbose: HiddenBeliefState = serde_json::from_value(verbose_json).unwrap();

        let mut invalid_zeros = zeros.clone();
        invalid_zeros.discard_counts.pop();
        assert!(HiddenBeliefState::from_observation(&invalid_zeros).is_err());
        for verify in [false, true] {
            let sampler = DeterminizationSampler {
                verify_observation_consistency: verify,
                ..DeterminizationSampler::new()
            };
            let mut invalid_rng = ChaCha8Rng::seed_from_u64(0);
            assert!(sampler
                .sample_world(&invalid_zeros, &legacy, &mut invalid_rng)
                .is_err());
            for (observation, valid_belief) in [
                (&obs, &legacy),
                (&zeros, &legacy),
                (&obs, &verbose),
                (&zeros, &verbose),
            ] {
                for (index, seed) in seeds.into_iter().enumerate() {
                    let mut rng = ChaCha8Rng::seed_from_u64(seed);
                    let world = sampler
                        .sample_world(observation, valid_belief, &mut rng)
                        .unwrap();
                    assert_eq!(world.game.state_hash(), hashes[index]);
                    assert_eq!(world.sample_seed, sample_seeds[index]);
                    assert_eq!(rng.next_u64(), next_rng[index]);

                    let mut current_rng = ChaCha8Rng::seed_from_u64(seed);
                    let current_world = sampler
                        .sample_world(&current_obs, &current_belief, &mut current_rng)
                        .unwrap();
                    assert_eq!(current_world.sample_seed, sample_seeds[index]);
                    assert_eq!(current_rng.next_u64(), next_rng[index]);
                    assert_eq!(current_world.game.cards, world.game.cards);
                    assert_eq!(
                        current_world.game.hidden_round_deck,
                        world.game.hidden_round_deck
                    );
                    // The new definitions should be the only difference.
                    let mut normalized = current_world.game;
                    normalized.card_set = original.card_set.clone();
                    assert_eq!(normalized.state_hash(), hashes[index]);
                }
            }
        }
    }
}
