//! C5 / Issue #2119: the card-count scaling scenarios must be constructible.
//!
//! `perf_baseline` starts from the verified two-player preset (59 cards) and
//! appends catalog cards up to 60 / 120 / 280, skipping ids that are already present
//! and cards whose effects project away at two players.  This test performs the
//! same construction and proves the recorded `card_definitions` value grows with
//! the limit, so a scaling run cannot silently measure the same deck three
//! times.

use agricola_re_ai::cards::{card_set_full_catalog, verified_basic_card_set, CardSet};
use agricola_re_ai::mcts;
use agricola_re_ai::model::{Config, Game};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::collections::BTreeSet;

fn config() -> Config {
    Config {
        seed: 0x23E0_0000_0000_0BA5,
        players: 2,
        additional_action_space_enabled: false,
    }
}

fn scaled_set(limit: usize) -> CardSet {
    let mut set = verified_basic_card_set(2).expect("verified two-player preset");
    if limit <= set.definitions.len() {
        return set;
    }
    {
        let mut seen: BTreeSet<String> =
            set.definitions.iter().map(|card| card.id.clone()).collect();
        for card in card_set_full_catalog().definitions {
            if set.definitions.len() >= limit {
                break;
            }
            if !seen.insert(card.id.clone()) {
                continue;
            }
            let single = CardSet {
                definitions: vec![card.clone()],
            };
            // Projection alone is not enough: a whole-card player-count
            // requirement survives as an unsatisfied guard, which `validate`
            // rejects at the game entry. Skip those cards here instead.
            let usable = single
                .projected_for_players(2)
                .and_then(|projected| projected.validate(2));
            if usable.is_err() {
                continue;
            }
            set.definitions.push(card);
        }
    }
    set
}

#[test]
fn truncated_catalogs_build_and_grow_with_the_limit() {
    let sizes: Vec<usize> = [60usize, 120, 280]
        .into_iter()
        .map(|limit| {
            let game = Game::with_cards(config(), scaled_set(limit))
                .expect("scaled deck must build a game");
            let cards = game.card_set.definitions.len();
            assert!(
                cards > 0 && cards <= limit,
                "limit {limit} produced {cards} definitions"
            );
            cards
        })
        .collect();
    assert!(
        sizes[0] < sizes[1] && sizes[1] < sizes[2],
        "card counts must grow with the limit: {sizes:?}"
    );
    println!("scaling card counts: {sizes:?}");
}

#[test]
fn observation_and_sampling_work_at_every_size() {
    for limit in [60usize, 120, 280] {
        let game = Game::with_cards(config(), scaled_set(limit)).expect("scaled deck");
        let obs = game
            .observation(game.public.active_player)
            .expect("observation for the active player");
        assert_eq!(obs.card_definitions.len(), game.card_set.definitions.len());
        let mut rng = ChaCha8Rng::seed_from_u64(0x23E0_BA5E_0000_0003);
        let sampled = mcts::sample_game(&obs, &mut rng).expect("sample_game must succeed");
        assert_eq!(
            sampled.card_set.definitions.len(),
            game.card_set.definitions.len()
        );
    }
}
