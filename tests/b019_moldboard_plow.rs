use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

#[test]
fn b019_spends_only_two_successfully_placed_extra_fields_and_replays() {
    let cards = card_set_for_game(2, true);
    let featured = ["B019", "A101"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|card| card.id.clone()),
            );
        }
    }
    let config = Config {
        seed: 19,
        ..Config::default()
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        cards.clone(),
        hands.clone(),
        0,
    )
    .unwrap();
    let apply = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.available_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let play_plow = || Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B019".into(),
        },
    };
    apply(&mut game, 0, Space::Forest, Detail::None);
    apply(&mut game, 1, Space::ClayPit, Detail::None);
    let before = game.save_json().unwrap();
    assert!(
        game.apply(play_plow()).is_err(),
        "requires an occupation despite sufficient wood"
    );
    assert_eq!(game.save_json().unwrap(), before);
    apply(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A101".into(),
        },
    );
    apply(&mut game, 1, Space::ReedBank, Detail::None);
    assert_eq!(game.public.round, 2);
    let wood = game.public.players[0].supply.get(Good::Wood);
    game.apply(play_plow()).unwrap();
    assert_eq!(game.public.players[0].supply.get(Good::Wood), wood - 2);
    apply(&mut game, 1, Space::ClayPit, Detail::None);
    apply(&mut game, 0, Space::DayLaborer, Detail::None);
    apply(&mut game, 1, Space::Fishing, Detail::None);

    let count_tiles = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B019"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or(0)
    };
    let count_fields = |game: &Game| {
        game.public.players[0]
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
            .count()
    };
    assert_eq!(count_tiles(&game), 2);
    for (round, accept, left) in [(3, false, 2), (4, true, 1), (5, true, 0), (6, false, 0)] {
        assert_eq!(game.public.round, round);
        assert_eq!(game.public.active_player, 0);
        let field_count = count_fields(&game);
        let tile_count = count_tiles(&game);
        let cell =
            agricola_re_ai::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let result = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell },
            })
            .unwrap();
        assert_eq!(count_fields(&game), field_count + 1);
        assert_eq!(count_tiles(&game), tile_count);
        if round == 6 {
            assert!(
                matches!(result, Transition::Completed),
                "exhausted offer is absent"
            );
        } else {
            let Transition::Paused(pending) = result else {
                panic!("B019 offer missing")
            };
            let PendingKind::PlowFields {
                source_card,
                valid_sites,
                ..
            } = &pending.kind
            else {
                panic!("not a plow");
            };
            assert_eq!(source_card, "B019");
            let held = game.save_json().unwrap();
            assert!(game
                .resolve_pending_and_resume(PendingResolution::PlowFields {
                    site_indices: vec![valid_sites.len()],
                })
                .is_err());
            assert_eq!(game.save_json().unwrap(), held);
            let loaded = Game::load_json(&held).unwrap();
            assert_eq!(loaded.pending(), game.pending());
            game.resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: if accept { vec![0] } else { vec![] },
            })
            .unwrap();
        }
        assert_eq!(count_fields(&game), field_count + 1 + usize::from(accept));
        assert_eq!(count_tiles(&game), left);
        apply(&mut game, 1, Space::ClayPit, Detail::None);
        apply(&mut game, 0, Space::DayLaborer, Detail::None);
        apply(&mut game, 1, Space::Fishing, Detail::None);
    }
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        cards,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
    assert_eq!(replay.integrity_hash(), game.integrity_hash());
}
