//! End-to-end A149 House Artist checks: four-player eligibility, the optional
//! Traveling Players follow-up action, and per-room reed pricing.

use agricola_re_ai::cards::{
    verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
use agricola_re_ai::registry::{build_default_registry, CardPool, EventKind};

fn a149_definition() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A149")
        .expect("A149 definition")
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    let prefix = match kind {
        CardKind::Occupation => "A149_TEST_OCC",
        CardKind::MinorImprovement => "A149_TEST_MINOR",
        // Merge resolution: PR #729 adds CardKind::MultiType (D025); the
        // filler cards built here never use it, so it shares the minor prefix.
        CardKind::MultiType => "A149_TEST_MINOR",
    };
    CardDefinition {
        id: format!("{prefix}_{index}"),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A valid 4-player test deck. Game entry requires seven cards of each kind
/// per player, so the other cards are inert fillers rather than unrelated effects.
fn a149_card_set() -> CardSet {
    let mut definitions = vec![a149_definition()];
    let cards_per_kind = 7 * 4;
    let occupations = definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .count();
    for index in 0..(cards_per_kind - occupations) {
        definitions.push(filler_card(CardKind::Occupation, index));
    }
    for index in 0..cards_per_kind {
        definitions.push(filler_card(CardKind::MinorImprovement, index));
    }
    CardSet { definitions }
}

fn hands_with_a149_in_seat_zero(set: &CardSet) -> Vec<Vec<String>> {
    let occupations: Vec<_> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let minors: Vec<_> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(occupations.len(), 28);
    assert_eq!(minors.len(), 28);
    assert_eq!(occupations[0], "A149");

    (0..4)
        .map(|seat| {
            let mut hand = occupations[seat * 7..(seat + 1) * 7].to_vec();
            hand.extend_from_slice(&minors[seat * 7..(seat + 1) * 7]);
            hand
        })
        .collect()
}

fn game_with_a149(seed: u64) -> (Game, usize) {
    let card_set = a149_card_set();
    let hands = hands_with_a149_in_seat_zero(&card_set);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        card_set,
        hands,
        0,
    )
    .expect("valid four-player A149 deck");
    let owner = 0;
    assert_eq!(game.public.active_player, owner);
    game.apply(work_action(
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A149".to_owned(),
        },
    ))
    .expect("A149 is a free occupation with no play prerequisite");
    assert!(game.public.players[owner]
        .played_cards
        .iter()
        .any(|card_id| card_id == "A149"));
    advance_to_owner(&mut game);
    (game, owner)
}

fn advance_to_owner(game: &mut Game) {
    for _ in 0..128 {
        if game.public.active_player == 0 {
            return;
        }
        let actor = game.public.active_player;
        let space = game
            .legal_spaces()
            .into_iter()
            .find(|space| {
                !matches!(
                    *space,
                    Space::Forest | Space::ReedBank | Space::TravelingPlayers
                )
            })
            .expect("a non-resource filler action remains available");
        let detail = SimpleDetails
            .produce(&game.observation(actor).unwrap(), space)
            .expect("valid filler-action detail")
            .detail;
        game.apply(Action { space, detail })
            .expect("filler action advances the turn");
    }
    panic!("owner did not become active within the bounded fixture");
}

fn play_resource_space_for_owner(game: &mut Game, space: Space) {
    assert!(matches!(space, Space::Forest | Space::ReedBank));
    for _ in 0..128 {
        advance_to_owner(game);
        if game.legal_spaces().contains(&space) {
            game.apply(work_action(space, Detail::None))
                .expect("owner takes the resource space");
            return;
        }

        let actor = game.public.active_player;
        let filler = game
            .legal_spaces()
            .into_iter()
            .find(|candidate| {
                !matches!(
                    *candidate,
                    Space::Forest | Space::ReedBank | Space::TravelingPlayers
                )
            })
            .expect("a non-resource filler action remains available");
        let detail = SimpleDetails
            .produce(&game.observation(actor).unwrap(), filler)
            .expect("valid filler-action detail")
            .detail;
        game.apply(Action {
            space: filler,
            detail,
        })
        .expect("owner waits for the resource space to refresh");
    }
    panic!("resource space did not become available within the bounded fixture");
}

fn assert_replays(game: &Game) {
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .expect("recorded A149 decisions replay");
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.public, game.public);
}

fn work_action(space: Space, detail: Detail) -> Action {
    Action { space, detail }
}

fn travel_action() -> Action {
    work_action(Space::TravelingPlayers, Detail::None)
}

#[test]
fn a149_identity_cost_points_prerequisites_and_four_player_eligibility() {
    let card = a149_definition();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "A149 is free to play");
    assert_eq!(card.points, 0);
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        })
    ));
    assert!(matches!(
        card.effects.get(1),
        Some(CardEffect::AfterWorkerSpaceBuildRooms {
            space: Space::TravelingPlayers,
            reed_discount_per_room: 1
        })
    ));

    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("A149").expect("A149 is registered");
    let review = registry.review(card_id).expect("A149 has a review");
    for (players, expected) in [
        (2, agricola_re_ai::card_pool::Eligibility::No),
        (3, agricola_re_ai::card_pool::Eligibility::No),
        (4, agricola_re_ai::card_pool::Eligibility::Yes),
    ] {
        assert_eq!(review.eligibility_at(players), Some(expected));
        let pool = CardPool::new(&registry, players, true);
        assert_eq!(pool.contains(card_id), players == 4);
    }
    assert!(registry
        .event_candidates(EventKind::WorkerPlaced)
        .contains(&card_id));

    for players in [2, 3, 4] {
        let game = Game::new(Config {
            players,
            ..Config::default()
        });
        assert_eq!(
            game.available_spaces().contains(&Space::TravelingPlayers),
            players == 4,
            "Traveling Players availability at {players} players"
        );
    }
}

#[test]
fn a149_builds_two_rooms_for_one_reed_each_in_one_extra_action() {
    let (mut game, owner) = game_with_a149(14901);
    for _ in 0..8 {
        let supply = &game.public.players[owner].supply;
        if supply.wood >= 10 && supply.reed >= 2 {
            break;
        }
        if supply.wood < 10 {
            play_resource_space_for_owner(&mut game, Space::Forest);
        }
        if game.public.players[owner].supply.reed < 2 {
            play_resource_space_for_owner(&mut game, Space::ReedBank);
        }
    }
    assert!(
        game.public.players[owner].supply.wood >= 10,
        "fixture should collect room wood: {}",
        game.public.players[owner].supply.wood
    );
    assert!(
        game.public.players[owner].supply.reed >= 2,
        "fixture should collect room reed: {}",
        game.public.players[owner].supply.reed
    );
    let rooms_before = game.public.players[owner].rooms();

    advance_to_owner(&mut game);
    let wood_before = game.public.players[owner].supply.wood;
    let reed_before = game.public.players[owner].supply.reed;
    let transition = game.apply_with_decisions(travel_action()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let (valid_sites, default_sites) = match &game.pending().expect("A149 pending action").kind {
        PendingKind::BuildRooms {
            source_card,
            valid_sites,
            default_sites,
            reed_discount_per_room,
            trigger_space,
        } => {
            assert_eq!(source_card, "A149");
            assert_eq!(*reed_discount_per_room, 1);
            assert_eq!(*trigger_space, Space::TravelingPlayers);
            (valid_sites.clone(), default_sites.clone())
        }
        other => panic!("expected A149 BuildRooms pending, got {other:?}"),
    };
    assert!(valid_sites.len() >= 2);
    assert_eq!(
        default_sites.len(),
        2,
        "10 wood and 2 discounted reed pay for two rooms"
    );

    let resolved = game
        .resolve_pending_and_resume(PendingResolution::BuildRooms {
            sites: default_sites,
        })
        .unwrap();
    assert_eq!(resolved, Transition::Completed);
    let player = &game.public.players[owner];
    assert_eq!(player.rooms(), rooms_before + 2);
    assert_eq!(player.supply.wood, wood_before - 10);
    assert_eq!(
        player.supply.reed,
        reed_before - 2,
        "one reed is paid per room"
    );
    assert!(game.pending().is_none());
    game.validate().unwrap();
    assert_replays(&game);
}

#[test]
fn a149_decline_is_legal_and_does_not_pay_or_build() {
    let (mut game, owner) = game_with_a149(14902);
    game.public.players[owner].supply.wood = 5;
    game.public.players[owner].supply.reed = 1;
    let rooms_before = game.public.players[owner].rooms();

    assert!(matches!(
        game.apply_with_decisions(travel_action()).unwrap(),
        Transition::Paused(_)
    ));
    let pending = game.pending().expect("optional A149 action is pending");
    assert!(matches!(&pending.kind, PendingKind::BuildRooms { .. }));
    let resolved = game
        .resolve_pending_and_resume(PendingResolution::BuildRooms { sites: vec![] })
        .unwrap();

    assert_eq!(resolved, Transition::Completed);
    let player = &game.public.players[owner];
    assert_eq!(player.rooms(), rooms_before);
    assert_eq!(player.supply.wood, 5);
    assert_eq!(player.supply.reed, 1);
    assert!(game.pending().is_none());
}

#[test]
fn a149_one_reed_pays_for_only_one_room_and_rejects_an_over_budget_sequence_atomically() {
    let (mut game, owner) = game_with_a149(14903);
    game.public.players[owner].supply.wood = 10;
    game.public.players[owner].supply.reed = 1;
    let rooms_before = game.public.players[owner].rooms();

    assert!(matches!(
        game.apply_with_decisions(travel_action()).unwrap(),
        Transition::Paused(_)
    ));
    let (first, second, default_sites) = match &game.pending().unwrap().kind {
        PendingKind::BuildRooms {
            valid_sites,
            default_sites,
            ..
        } => {
            assert!(valid_sites.len() >= 2);
            (valid_sites[0], valid_sites[1], default_sites.clone())
        }
        other => panic!("expected A149 BuildRooms pending, got {other:?}"),
    };
    assert_eq!(default_sites.len(), 1);

    let before_bad_resolution = game.state_hash();
    assert!(game
        .resolve_pending_and_resume(PendingResolution::BuildRooms {
            sites: vec![first, second],
        })
        .is_err());
    assert_eq!(game.state_hash(), before_bad_resolution);
    assert!(
        game.pending().is_some(),
        "invalid choices keep the decision resolvable"
    );
    assert_eq!(game.public.players[owner].rooms(), rooms_before);
    assert_eq!(game.public.players[owner].supply.wood, 10);
    assert_eq!(game.public.players[owner].supply.reed, 1);

    game.resolve_pending_and_resume(PendingResolution::BuildRooms {
        sites: default_sites,
    })
    .unwrap();
    assert_eq!(game.public.players[owner].rooms(), rooms_before + 1);
    assert_eq!(game.public.players[owner].supply.wood, 5);
    assert_eq!(game.public.players[owner].supply.reed, 0);
}

#[test]
fn a149_headless_default_uses_the_extra_action_but_other_spaces_do_not_trigger_it() {
    let (mut game, owner) = game_with_a149(14904);
    game.public.players[owner].supply.wood = 5;
    game.public.players[owner].supply.reed = 1;
    let rooms_before = game.public.players[owner].rooms();

    game.apply(travel_action()).unwrap();
    assert_eq!(game.public.players[owner].rooms(), rooms_before + 1);
    assert_eq!(game.public.players[owner].supply.wood, 0);
    assert_eq!(game.public.players[owner].supply.reed, 0);
    assert!(game.pending().is_none());

    let (mut other_game, other_owner) = game_with_a149(14905);
    other_game.public.players[other_owner].supply.wood = 5;
    other_game.public.players[other_owner].supply.reed = 1;
    let other_rooms = other_game.public.players[other_owner].rooms();
    let non_travel_space = other_game
        .legal_spaces()
        .into_iter()
        .find(|space| {
            !matches!(
                *space,
                Space::Forest | Space::ReedBank | Space::TravelingPlayers
            )
        })
        .expect("a non-resource, non-Traveling Players action remains available");
    let detail = SimpleDetails
        .produce(
            &other_game.observation(other_owner).unwrap(),
            non_travel_space,
        )
        .expect("valid non-Traveling Players detail")
        .detail;
    other_game
        .apply_with_decisions(work_action(non_travel_space, detail))
        .unwrap();
    assert_eq!(other_game.public.players[other_owner].rooms(), other_rooms);
    assert_eq!(other_game.public.players[other_owner].supply.wood, 5);
    assert_eq!(other_game.public.players[other_owner].supply.reed, 1);
    assert!(other_game.pending().is_none());
}

#[test]
fn a149_no_room_resources_creates_no_meaningless_decision() {
    let (mut game, owner) = game_with_a149(14906);
    let rooms_before = game.public.players[owner].rooms();
    let transition = game.apply_with_decisions(travel_action()).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(game.public.players[owner].rooms(), rooms_before);
    assert_eq!(game.public.players[owner].supply.wood, 0);
    assert_eq!(game.public.players[owner].supply.reed, 0);
    assert!(game.pending().is_none());
}

#[test]
fn a149_does_not_discount_the_ordinary_farm_expansion_action() {
    let (mut game, owner) = game_with_a149(14907);
    game.public.players[owner].supply.wood = 5;
    game.public.players[owner].supply.reed = 2;
    let rooms_before = game.public.players[owner].rooms();

    game.apply_with_decisions(work_action(
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    ))
    .unwrap();

    assert_eq!(game.public.players[owner].rooms(), rooms_before + 1);
    assert_eq!(game.public.players[owner].supply.wood, 0);
    assert_eq!(game.public.players[owner].supply.reed, 0);
    assert!(game.pending().is_none());
}
