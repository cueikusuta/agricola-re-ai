//! E004 落雷 (Lightning Strike): mandatory discard of all grain from one
//! owner-chosen sown grain field, 2 wood per discarded grain, then pass left.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, Player, RoundCard, Space, Tile};
use agricola_re_ai::pass_left_special_ops::apply_e004_lightning_strike_at;
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

const CARD: &str = "E004";
const SETUP: &str = "E2E_SETUP_E004";

fn minor(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    }
}

fn setup_definition() -> CardDefinition {
    CardDefinition {
        id: SETUP.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 2,
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 8,
            },
            CardEffect::OnPlayGain {
                good: Good::Vegetable,
                amount: 1,
            },
            CardEffect::OnPlayPlowField {
                fields: 3,
                adjacent: false,
                vegetable_only: false,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

/// A 2-player game with E004 and the setup occupation in seat 0's hand.
fn game_with_e004() -> Game {
    let base = card_set_for_game(2, true);
    let mut definitions = base.definitions;
    definitions.push(setup_definition());
    let set = CardSet::new(definitions);

    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != SETUP)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
        .map(|card| card.id.clone())
        .collect();
    let mut hands = vec![vec![CARD.to_owned(), SETUP.to_owned()], Vec::new()];
    let mut occ_iter = occupations.iter();
    hands[0].extend(occ_iter.by_ref().take(6).cloned());
    hands[1].extend(occ_iter.by_ref().take(7).cloned());
    let mut minor_iter = minors.iter();
    hands[0].extend(minor_iter.by_ref().take(6).cloned());
    hands[1].extend(minor_iter.by_ref().take(7).cloned());

    (0..256)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            };
            Game::with_cards_and_hands_with_start_player(
                config,
                set.clone(),
                hands.clone(),
                0,
            )
            .ok()
            .filter(|game| {
                game.public.revealed.contains(&RoundCard::GrainUtilization)
            })
        })
        .expect("a seed with Grain Utilization available in round 1")
}

fn assert_passed_left(game: &Game, owner: usize) {
    let recipient = (owner + 1) % game.config.players;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        assert_eq!(
            hand.iter().any(|id| id == CARD),
            seat == recipient,
            "E004 must pass to the left neighbour at seat {recipient}"
        );
    }
    assert!(game
        .public
        .players
        .iter()
        .all(|p| p.played_cards.iter().all(|id| id != CARD)));
    game.validate().unwrap();
}

fn assert_replays(game: &Game) {
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.log.events, game.log.events);
}

/// Play the setup occupation, sow two grain fields and one vegetable field,
/// then finish the round so seat 0 is active at MeetingPlace in round 2.
fn ready_game() -> Game {
    let mut game = game_with_e004();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: SETUP.into(),
        },
    })
    .unwrap();
    let fields: Vec<usize> = game.public.players[0]
        .farm
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| matches!(cell.tile, Tile::Field { .. }).then_some(index))
        .collect();
    assert_eq!(fields.len(), 3, "setup occupation plows three fields");
    let [grain_a, grain_b, veg_c] = [fields[0], fields[1], fields[2]];

    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, 0);
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![
                Plant {
                    cell: grain_a,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: grain_b,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: veg_c,
                    crop: Crop::Vegetable,
                    extra: false,
                },
            ],
            bake: 0,
        },
    })
    .unwrap();
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    assert!(!game.will_harvest_after_work());
    assert!(game.available_spaces().contains(&Space::MeetingPlace));
    for cell in [grain_a, grain_b] {
        assert!(matches!(
            game.public.players[0].farm[cell].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining
            } if remaining >= 1
        ));
    }
    assert!(matches!(
        game.public.players[0].farm[veg_c].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining
        } if remaining >= 1
    ));
    game
}

#[test]
fn e004_owner_chooses_the_grain_field_before_passing_left() {
    let mut game = ready_game();
    let fields: Vec<usize> = game.public.players[0]
        .farm
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| match cell.tile {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining,
            } if remaining >= 1 => Some(index),
            _ => None,
        })
        .collect();
    assert_eq!(fields.len(), 2);
    let [grain_a, grain_b] = [fields[0], fields[1]];
    let veg_c = game.public.players[0]
        .farm
        .iter()
        .enumerate()
        .find_map(|(index, cell)| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    ..
                }
            )
            .then_some(index)
        })
        .unwrap();
    let before_play = game.save_json().unwrap();
    let wood_before = game.public.players[0].supply.wood;
    let field_a_before = game.public.players[0].farm[grain_a].tile;
    let field_b_before = game.public.players[0].farm[grain_b].tile;
    let veg_before = game.public.players[0].farm[veg_c].tile;

    let Transition::Paused(decision) = game.apply_with_decisions(minor(CARD)).unwrap() else {
        panic!("E004 must pause for the owner's grain-field choice");
    };
    assert_eq!(decision.player, 0);
    assert_eq!(
        decision.kind,
        PendingKind::PlowFields {
            source_card: CARD.into(),
            valid_sites: vec![grain_a, grain_b],
            amount: 1,
            trigger_space: Space::MeetingPlace,
            once_per_game: false,
            cost: None,
        },
        "only the owner's sown grain fields are offered (the vegetable field is not)"
    );
    assert_eq!(game.public.players[0].supply.wood, wood_before);
    assert_eq!(game.public.players[0].farm[grain_a].tile, field_a_before);
    assert_eq!(game.public.players[0].farm[grain_b].tile, field_b_before);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(game.cards.hands.iter().flatten().all(|id| id != CARD));
    let pending_save = game.save_json().unwrap();

    let restored = Game::load_json(&pending_save).unwrap();
    assert_eq!(restored.pending(), game.pending());
    assert_eq!(restored.state_hash(), game.state_hash());

    // Empty, non-offered and multi-field selections are refused atomically.
    for site_indices in [vec![], vec![2], vec![99], vec![0, 1]] {
        let mut branch = Game::load_json(&pending_save).unwrap();
        assert!(
            branch
                .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                .is_err()
        );
        assert_eq!(branch.save_json().unwrap(), pending_save);
    }

    // Choosing either offered field discards all grain only from that field,
    // grants 2 wood per grain and passes the card left.
    for (index, target, untouched, target_before) in [
        (0usize, grain_a, grain_b, field_a_before),
        (1usize, grain_b, grain_a, field_b_before),
    ] {
        let remaining = match target_before {
            Tile::Field {
                remaining: value, ..
            } => u32::from(value),
            _ => unreachable!(),
        };
        let mut branch = Game::load_json(&pending_save).unwrap();
        let transition = branch
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: vec![index],
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(
            branch.public.players[0].farm[target].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
        assert_eq!(
            branch.public.players[0].farm[untouched].tile,
            if target == grain_a {
                field_b_before
            } else {
                field_a_before
            }
        );
        assert_eq!(branch.public.players[0].farm[veg_c].tile, veg_before);
        assert_eq!(
            branch.public.players[0].supply.wood,
            wood_before + 2 * remaining
        );
        assert_passed_left(&branch, 0);
        assert_replays(&branch);
    }

    // The one-shot simulator path keeps a deterministic default (first
    // offered field) and still passes left.
    let mut headless = Game::load_json(&before_play).unwrap();
    headless.apply(minor(CARD)).unwrap();
    let field_a_remaining = match field_a_before {
        Tile::Field {
            remaining: value, ..
        } => u32::from(value),
        _ => unreachable!(),
    };
    assert_eq!(
        headless.public.players[0].farm[grain_a].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
    assert_eq!(
        headless.public.players[0].supply.wood,
        wood_before + 2 * field_a_remaining
    );
    assert_passed_left(&headless, 0);
    assert_replays(&headless);
}

#[test]
fn e004_rejects_play_without_a_sown_grain_field() {
    let mut game = game_with_e004();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    assert!(game.available_spaces().contains(&Space::MeetingPlace));
    let before = game.save_json().unwrap();
    assert!(game.apply_with_decisions(minor(CARD)).is_err());
    assert_eq!(game.save_json().unwrap(), before);
}

#[test]
fn e004_discards_all_grain_and_rejects_non_grain_targets() {
    let mut player = Player::new(0, 0);
    player.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    player.farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    player.farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let wood_before = player.supply.wood;

    for bad in [0, 3, 4, 99] {
        assert!(apply_e004_lightning_strike_at(&mut player, bad, 2).is_err());
    }
    assert_eq!(player.supply.wood, wood_before);
    assert_eq!(
        player.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        }
    );

    let gained = apply_e004_lightning_strike_at(&mut player, 2, 2).unwrap();
    assert_eq!(gained, 6);
    assert_eq!(player.supply.wood, wood_before + 6);
    assert_eq!(
        player.farm[2].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        }
    );
    assert_eq!(
        player.farm[3].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        }
    );
    // The field is now empty, so it cannot be targeted a second time.
    assert!(apply_e004_lightning_strike_at(&mut player, 2, 2).is_err());
}
