use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
    PostPlayDestination,
};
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

fn organic_c019_deal() -> (Game, Config, CardSet, Vec<Vec<String>>) {
    let c019 = card_set_for_game(2, true)
        .definition("C019")
        .expect("C019 in the game set")
        .clone();
    let mut definitions = vec![c019];
    let mut occupations = Vec::new();
    let mut minors = Vec::new();
    for index in 0..28 {
        let id = format!("C019_PAD_OCC_{index}");
        occupations.push(id.clone());
        definitions.push(CardDefinition {
            id,
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    for index in 0..28 {
        let id = format!("C019_PAD_MINOR_{index}");
        minors.push(id.clone());
        definitions.push(CardDefinition {
            id,
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };
    let hand = |seat: usize| {
        let mut cards = occupations[seat * 7..seat * 7 + 7].to_vec();
        if seat == 0 {
            cards.push("C019".to_owned());
            cards.extend(minors[0..6].iter().cloned());
        } else {
            let start = 6 + (seat - 1) * 7;
            cards.extend(minors[start..start + 7].iter().cloned());
        }
        cards
    };
    let hands = vec![hand(0), hand(1), hand(2)];
    let config = Config {
        players: 3,
        seed: 1901,
        additional_action_space_enabled: false,
    };
    let game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        set.clone(),
        hands.clone(),
        0,
    )
    .expect("C019 hand deal builds");
    (game, config, set, hands)
}

fn other_turn(game: &mut Game, safe: &[Space]) {
    let space = safe
        .iter()
        .copied()
        .find(|space| game.legal_spaces().contains(space))
        .expect("a safe backup-player space");
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("backup player action");
}

fn let_others_act(game: &mut Game, safe: &[Space]) {
    for _ in 0..2 {
        if game.public.active_player == 0 {
            break;
        }
        other_turn(game, safe);
    }
    assert_eq!(game.public.active_player, 0);
}

fn play_occupation(game: &mut Game, space: Space, card_id: &str) {
    game.apply(Action {
        space,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    })
    .expect("occupation play");
}

fn play_to_c019(game: &mut Game) {
    let occs: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id.as_str())
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .take(3)
        .cloned()
        .collect();
    assert_eq!(occs.len(), 3);

    let round1 = [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::DayLaborer,
    ];
    let round2 = [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Forest,
    ];
    play_occupation(game, Space::Lessons, &occs[0]);
    let_others_act(game, &round1);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("wood for C019");
    let_others_act(game, &round1);
    assert_eq!(game.public.round, 2);

    play_occupation(game, Space::Lessons, &occs[1]);
    let_others_act(game, &round2);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("occupation fee food");
    let_others_act(game, &round2);
    assert_eq!(game.public.round, 3);

    play_occupation(game, Space::Lessons, &occs[2]);
    let_others_act(game, &round2);
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("occupation fee food");
    let_others_act(game, &round2);
    assert_eq!(game.public.round, 4);

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C019".into(),
        },
    })
    .expect("play C019");
    let_others_act(game, &round2);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "C019"));
    assert_eq!(feats(game, 0, "C019"), 4);
}

fn farmland_offer(game: &mut Game) -> PendingKind {
    let first =
        agricola_re_ai::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
    let result = game
        .apply_with_decisions(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: first },
        })
        .expect("Farmland applies");
    let Transition::Paused(pending) = result else {
        panic!("C019 offer missing");
    };
    pending.kind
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

fn assert_c019_offer(kind: &PendingKind, expected_amount: u32) -> Vec<usize> {
    let PendingKind::PlowFields {
        source_card,
        valid_sites,
        amount,
        trigger_space,
        ..
    } = kind
    else {
        panic!("not a PlowFields decision");
    };
    assert_eq!(source_card, "C019");
    assert_eq!(*amount, expected_amount);
    assert_eq!(*trigger_space, Space::Farmland);
    valid_sites.clone()
}

#[test]
fn c019_organic_play_and_normal_farmland_replay_consume_tiles() {
    let (mut game, config, set, hands) = organic_c019_deal();
    play_to_c019(&mut game);
    let before = fields(&game, 0);
    let kind = farmland_offer(&mut game);
    let sites = assert_c019_offer(&kind, 2);
    assert!(sites.len() >= 2);
    assert_eq!(fields(&game, 0), before + 1);
    let mut forged_offer = game.clone();
    if let Some(pending) = forged_offer.pending.as_mut() {
        if let PendingKind::PlowFields { amount, .. } = &mut pending.kind {
            *amount = 1;
        }
    }
    let error = Game::load_json(&forged_offer.save_json().expect("restamp offer")).unwrap_err();
    assert!(
        error.contains("saved C019 field offer"),
        "tampered C019 offer must be rejected: {error}"
    );
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0, 1],
    })
    .expect("accept two extra fields");
    assert_eq!(fields(&game, 0), before + 3);
    assert_eq!(feats(&game, 0, "C019"), 2);

    let saved = game.save_json().expect("save");
    assert_eq!(Game::load_json(&saved).expect("load").public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .expect("replay");
    assert_eq!(replay.public, game.public);
    assert_eq!(replay.integrity_hash(), game.integrity_hash());

    let mut forged = game.clone();
    forged
        .public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry("C019".to_owned())
        .or_default()
        .insert(Good::Food, 4);
    assert_eq!(forged.state_hash(), game.state_hash());
    let error = Game::load_json(&forged.save_json().expect("restamp")).unwrap_err();
    assert!(
        error.contains("saved C019 field tiles"),
        "changed card tiles must be rejected: {error}"
    );

    // The v5 hash omits card_accumulations, including unrelated goods.
    // Compare the whole card-specific map rather than just its tile token.
    let mut forged_extra = game.clone();
    forged_extra
        .public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry("C019".to_owned())
        .or_default()
        .insert(Good::Wood, 1);
    assert_eq!(forged_extra.state_hash(), game.state_hash());
    let error = Game::load_json(&forged_extra.save_json().expect("restamp extra good"))
        .unwrap_err();
    assert!(
        error.contains("saved C019 field tiles"),
        "forged extra good in the card ledger must be rejected: {error}"
    );
}

#[test]
fn c019_organic_offer_allows_one_of_two_and_rejects_extra() {
    let (mut game, _, _, _) = organic_c019_deal();
    play_to_c019(&mut game);
    let before = fields(&game, 0);
    let kind = farmland_offer(&mut game);
    let sites = assert_c019_offer(&kind, 2);
    assert!(sites.len() >= 2);
    let mut extra = vec![0, 1, 2];
    if sites.len() < 3 {
        extra.truncate(sites.len());
    }
    if extra.len() > 2 {
        assert!(game
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: extra,
            })
            .is_err());
    }
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0],
    })
    .expect("one of the two offered fields is legal");
    assert_eq!(fields(&game, 0), before + 2);
    assert_eq!(feats(&game, 0, "C019"), 3);
}

#[test]
fn c019_organic_decline_and_non_farmland_do_not_consume_tiles() {
    let (mut game, _, _, _) = organic_c019_deal();
    play_to_c019(&mut game);
    let before = fields(&game, 0);
    let result = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest applies");
    assert!(matches!(result, Transition::Completed));
    assert_eq!(fields(&game, 0), before);
    assert_eq!(feats(&game, 0, "C019"), 4);

    let (mut game, _, _, _) = organic_c019_deal();
    play_to_c019(&mut game);
    let before = fields(&game, 0);
    let kind = farmland_offer(&mut game);
    assert_c019_offer(&kind, 2);
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![],
    })
    .expect("decline");
    assert_eq!(fields(&game, 0), before + 1);
    assert_eq!(feats(&game, 0, "C019"), 4);
}

#[test]
fn c019_organic_boundary_spends_last_tile_then_stops_offering() {
    let (mut game, _, _, _) = organic_c019_deal();
    play_to_c019(&mut game);
    let before = fields(&game, 0);
    let kind = farmland_offer(&mut game);
    assert_c019_offer(&kind, 2);
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0, 1],
    })
    .unwrap();
    assert_eq!(feats(&game, 0, "C019"), 2);
    let round2 = [
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::Forest,
        Space::DayLaborer,
    ];
    let_others_act(&mut game, &round2);
    assert_eq!(game.public.round, 5);

    let kind = farmland_offer(&mut game);
    assert_c019_offer(&kind, 2);
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0],
    })
    .unwrap();
    assert_eq!(feats(&game, 0, "C019"), 1);
    let_others_act(&mut game, &round2);
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let_others_act(&mut game, &round2);
    assert_eq!(game.public.round, 6);

    let kind = farmland_offer(&mut game);
    assert_c019_offer(&kind, 1);
    game.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![0],
    })
    .unwrap();
    assert_eq!(feats(&game, 0, "C019"), 0);
    assert_eq!(fields(&game, 0), before + 3 + 4);
}

#[test]
fn c019_fixture_for_browser() {
    let Ok(dir) = std::env::var("AGRICOLA_C019_FIXTURE_DIR") else {
        return;
    };
    let (mut game, _, _, _) = organic_c019_deal();
    play_to_c019(&mut game);
    std::fs::write(
        std::path::Path::new(&dir).join("before-plow.json"),
        game.save_json().expect("fixture save"),
    )
    .expect("fixture written");
}
