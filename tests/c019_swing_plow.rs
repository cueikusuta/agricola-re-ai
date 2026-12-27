use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardKind, CardRequirement};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn feats(game: &Game, seat: usize, card: &str) -> u32 {
    game.public
        .card_accumulations
        .get(&seat)
        .and_then(|cards| cards.get(card))
        .and_then(|goods| goods.get(&Good::Food))
        .copied()
        .unwrap_or(0)
}

fn fields(game: &Game, seat: usize) -> usize {
    game.public.players[seat]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

fn ready_game(seed: u64, tiles: u32) -> Game {
    let set = card_set_for_game(2, true);
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game builds");
    game.public.players[0].played_cards.push("C019".to_owned());
    game.public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry("C019".to_owned())
        .or_default()
        .insert(Good::Food, tiles);
    game.public.active_player = 0;
    game
}

#[test]
fn c019_definition_matches_spec_and_ledger() {
    let set = card_set_for_game(2, true);
    let card = set.definition("C019").expect("C019 in game card set");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 3)]);
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            },
            CardEffect::OnPlayPlaceFieldTilesOnCard { amount: 4 },
            CardEffect::AfterWorkerPlowExtraFromCard {
                space: Space::Farmland,
                max: 2,
            },
        ]
    );
}

#[test]
fn c019_prerequisite_requires_three_occupations_and_places_four_tiles() {
    let set = card_set_for_game(2, true);
    let occ_ids: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation && card.id != "C019")
        .take(3)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(occ_ids.len(), 3);
    let mut hands = vec![vec!["C019".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C019");
        for hand in &mut hands {
            let have = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            let need = 7usize.saturating_sub(have);
            hand.extend(pool.by_ref().take(need).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 1901,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("game builds");
    game.public.players[0].supply.wood = 3;
    game.public.players[0].played_cards.push(occ_ids[0].clone());
    game.public.players[0].played_cards.push(occ_ids[1].clone());
    let before = game.save_json().expect("snapshot");
    assert!(
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C019".into(),
            },
        })
        .is_err(),
        "two occupations do not satisfy C019's prerequisite"
    );
    assert_eq!(game.save_json().expect("unchanged"), before);
    game.public.players[0].played_cards.push(occ_ids[2].clone());
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C019".into(),
        },
    })
    .expect("three occupations satisfy C019");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C019"));
    assert_eq!(feats(&game, 0, "C019"), 4);
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn c019_normal_plows_up_to_two_extra_fields() {
    let mut game = ready_game(1902, 4);
    let first = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let before = fields(&game, 0);
    let result = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: first },
        })
        .expect("Farmland applies");
    let Transition::Paused(pending) = result else {
        panic!("C019 offer missing");
    };
    let PendingKind::PlowFields {
        source_card,
        valid_sites,
        amount,
        trigger_space,
        ..
    } = &pending.kind
    else {
        panic!("not a PlowFields decision");
    };
    assert_eq!(source_card, "C019");
    assert_eq!(*amount, 2);
    assert_eq!(*trigger_space, Space::Farmland);
    assert!(valid_sites.len() >= 2);
    assert_eq!(fields(&game, 0), before + 1);
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0, 1],
    })
    .expect("accept two extra fields");
    assert_eq!(fields(&game, 0), before + 3);
    assert_eq!(feats(&game, 0, "C019"), 2);
}

#[test]
fn c019_boundary_with_one_tile_plows_only_one() {
    let mut game = ready_game(1903, 1);
    let first = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let before = fields(&game, 0);
    let result = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: first },
        })
        .expect("Farmland applies");
    let Transition::Paused(pending) = result else {
        panic!("C019 offer missing");
    };
    let PendingKind::PlowFields {
        amount,
        valid_sites,
        ..
    } = &pending.kind
    else {
        panic!("not a PlowFields decision");
    };
    assert_eq!(*amount, 1);
    assert!(!valid_sites.is_empty());
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0],
    })
    .expect("accept the only tile");
    assert_eq!(fields(&game, 0), before + 2);
    assert_eq!(feats(&game, 0, "C019"), 0);
}

#[test]
fn c019_may_plow_one_of_two_offered_fields() {
    let mut game = ready_game(1904, 4);
    let first = agricola_re_ai::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let before = fields(&game, 0);
    let result = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: first },
        })
        .expect("Farmland applies");
    assert!(matches!(result, Transition::Paused(_)));
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0],
    })
    .expect("C019 allows any number up to two");
    assert_eq!(fields(&game, 0), before + 2);
    assert_eq!(feats(&game, 0, "C019"), 3);
}

#[test]
fn c019_does_not_trigger_outside_farmland() {
    let mut game = ready_game(1905, 4);
    let before = fields(&game, 0);
    let result = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest applies");
    assert!(matches!(result, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(fields(&game, 0), before);
    assert_eq!(feats(&game, 0, "C019"), 4);
}
