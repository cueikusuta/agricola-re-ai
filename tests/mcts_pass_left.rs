//! Legal left passes change hand sizes without leaving a played card behind.
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_band_d_cards, verified_basic_card_set,
    CardKind,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::ismcts::{DeterminizationSampler, HiddenBeliefState};
use agricola_re_ai::mcts::sample_game;
use agricola_re_ai::model::{Config, Game, Space};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn game_with_pass_cards(players: usize, surplus_per_kind: usize) -> Game {
    let mut set = if players == 2 {
        verified_basic_card_set(2).unwrap()
    } else {
        card_set_for_game(players, true)
    };
    for (id, definitions) in [
        ("D002", verified_band_d_cards()),
        ("A006", verified_band_a_cards()),
    ] {
        if set.definition(id).is_none() {
            set.definitions
                .push(definitions.into_iter().find(|card| card.id == id).unwrap());
        }
    }

    // Test both a fully dealt deck and a fixed reserve; registry growth must
    // not change either stock constraint.
    let per_kind = 7 * players + surplus_per_kind;
    let mut remaining = [per_kind, per_kind - 2];
    set.definitions.retain(|card| {
        if matches!(card.id.as_str(), "D002" | "A006") {
            return true;
        }
        let index = match card.kind {
            CardKind::Occupation => 0,
            CardKind::MinorImprovement => 1,
            // MultiType cards never sit in a starting hand and stay out of
            // the deal pool (registry gate), so they consume no per-kind
            // quota here.
            CardKind::MultiType => return true,
        };
        if remaining[index] == 0 {
            return false;
        }
        remaining[index] -= 1;
        true
    });
    assert_eq!(remaining, [0, 0]);

    let config = Config {
        players,
        seed: 2,
        ..Config::default()
    };
    let mut hands = Game::with_cards(config.clone(), set.clone())
        .unwrap()
        .cards
        .hands;
    for id in ["D002", "A006"] {
        if hands[0].iter().any(|card| card == id) {
            continue;
        }
        let slot = hands[0]
            .iter()
            .position(|card| {
                card != "D002"
                    && card != "A006"
                    && set.definition(card).unwrap().kind == CardKind::MinorImprovement
            })
            .unwrap();
        let displaced = std::mem::replace(&mut hands[0][slot], id.to_owned());
        for hand in &mut hands[1..] {
            if let Some(slot) = hand.iter().position(|card| card == id) {
                hand[slot] = displaced;
                break;
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap()
}

fn play_pass_card(game: &mut Game, card_id: &str) {
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    })
    .unwrap();
}

fn continue_round(game: &mut Game, players: usize) {
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::Fishing,
        Space::Grove,
    ]
    .into_iter()
    .take(2 * players - 1)
    {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
}

fn count_minors(game: &Game, seat: usize) -> usize {
    game.cards.hands[seat]
        .iter()
        .filter(|id| game.card_set.definition(id).unwrap().kind == CardKind::MinorImprovement)
        .count()
}

fn verify_searches(game: &Game, transfers: usize, surplus_per_kind: usize) {
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
    let players = game.config.players;
    let mut counts = vec![14; players];
    counts[0] -= transfers;
    counts[1] += transfers;
    for viewer in 0..players {
        let obs = restored.observation(viewer).unwrap();
        assert_eq!(obs.hand_counts, counts);
        assert!(obs.discard_counts.is_empty());
        let belief = HiddenBeliefState::from_observation(&obs).unwrap();
        for seed in [6, 77] {
            let mut rng = ChaCha8Rng::seed_from_u64(seed);
            let regular = sample_game(&obs, &mut rng).unwrap_or_else(|| {
                panic!("MCTS: {players} players, {transfers} passes, seat {viewer}, reserve {surplus_per_kind}, seed {seed}")
            });
            let info = DeterminizationSampler::new()
                .sample_world(&obs, &belief, &mut rng)
                .unwrap_or_else(|error| {
                    panic!("ISMCTS: {players} players, {transfers} passes, seat {viewer}, reserve {surplus_per_kind}, seed {seed}: {error}")
                });
            for sampled in [regular, info.game] {
                assert_eq!(sampled.cards.hands[viewer], obs.hand);
                assert_eq!(sampled.observation(viewer).unwrap(), obs);
                sampled
                    .cards
                    .validate_location_invariant(&sampled.card_set, &sampled.public.players)
                    .unwrap();
                if transfers == 2 && viewer <= 1 {
                    assert_eq!(
                        count_minors(&sampled, 1),
                        9,
                        "preserve the existing nine-minor case for seat {viewer} with reserve {surplus_per_kind}"
                    );
                }
            }
        }
    }
}

fn verify_passes(surplus_per_kind: usize) {
    for players in 2..=4 {
        let mut game = game_with_pass_cards(players, surplus_per_kind);
        verify_searches(&game, 0, surplus_per_kind);
        play_pass_card(&mut game, "D002");
        verify_searches(&game, 1, surplus_per_kind);
        continue_round(&mut game, players);
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        play_pass_card(&mut game, "A006");
        assert_eq!(count_minors(&game, 1), 9);
        verify_searches(&game, 2, surplus_per_kind);
    }
}

#[test]
fn legal_left_passes_determinize_with_a_fully_dealt_deck() {
    verify_passes(0);
}

#[test]
fn legal_left_passes_determinize_with_a_reserve_deck() {
    verify_passes(4);
}
