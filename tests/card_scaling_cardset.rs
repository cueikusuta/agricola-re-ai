//! C5 / Issue #2119: the card-count scaling scenarios must be constructible.
//!
//! `perf_baseline` truncates the full catalog to 30 / 120 / 280 definitions and
//! measures `observation`, `sample_game`, `clone` and the definition-vector
//! clone.  This test proves the same construction the harness uses is valid and
//! that the recorded `card_definitions` value grows with the limit, so a
//! scaling run cannot silently measure the same deck three times.

use agricola_re_ai::cards::card_set_full_catalog;
use agricola_re_ai::mcts;
use agricola_re_ai::model::{Config, Game};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn config() -> Config {
    Config {
        seed: 0x23E0_0000_0000_0BA5,
        players: 2,
        additional_action_space_enabled: false,
    }
}

fn scaled_game(limit: usize) -> Game {
    let mut set = card_set_full_catalog();
    set.definitions.truncate(limit);
    Game::with_cards(config(), set).expect("truncated catalog must build a game")
}

#[test]
fn truncated_catalogs_build_and_grow_with_the_limit() {
    let sizes: Vec<usize> = [30usize, 120, 280]
        .into_iter()
        .map(|limit| {
            let game = scaled_game(limit);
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
}

#[test]
fn observation_and_sampling_work_at_every_size() {
    for limit in [30usize, 120, 280] {
        let game = scaled_game(limit);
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
