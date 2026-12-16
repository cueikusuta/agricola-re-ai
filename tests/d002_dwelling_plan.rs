//! D002 through the normal D-band definition, worker actions and replay.
use agricola_re_ai::cards::{
    verified_band_d_cards, verified_basic_card_set, CardDefinition, PostPlayDestination,
    RenovateCost,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, House, Space};
use agricola_re_ai::on_play_real_actions::{OnPlayRealActionChoice, OnPlayRealActionGrant};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

const D002: &str = "D002";

fn dwelling_plan() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == D002)
        .expect("D002 is registered in the D band")
}

fn new_game(players: usize, owner: usize, starter: usize) -> Game {
    new_game_with_cards(players, owner, starter, &[D002])
}

fn new_game_with_cards(players: usize, owner: usize, starter: usize, required: &[&str]) -> Game {
    let mut cards = verified_basic_card_set(2).unwrap();
    cards.definitions.push(dwelling_plan());
    if players > 2 {
        // Supplement the stock 2p deck with real, playable D-band definitions
        // so this exercises a normal, legal 7+7 hand at every seat.
        for card in verified_band_d_cards() {
            if cards.definition(&card.id).is_none() {
                cards.definitions.push(card);
            }
        }
    }
    (0..100)
        .find_map(|seed| {
            let config = Config {
                players,
                seed,
                ..Config::default()
            };
            let dealt = Game::with_cards(config.clone(), cards.clone()).unwrap();
            let hands = dealt.cards.hands;
            required
                .iter()
                .all(|card| hands[owner].iter().any(|id| id == card))
                .then(|| {
                    Game::with_cards_and_hands_with_start_player(
                        config,
                        cards.clone(),
                        hands,
                        starter,
                    )
                    .unwrap()
                })
        })
        .expect("D002 is eligible for an ordinary dealt hand")
}

fn play_minor(space: Space) -> Action {
    Action {
        space,
        detail: Detail::PlayMinor {
            card_id: D002.into(),
        },
    }
}

fn take(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn replay(game: &Game) -> Game {
    Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap()
}

fn affordable() -> Game {
    let mut game = new_game(2, 0, 0);
    // Leave Clay Pit untouched in round one; it has two clay in round two.
    for space in [
        Space::ReedBank,
        Space::Forest,
        Space::GrainSeeds,
        Space::DayLaborer,
        Space::ClayPit,
        Space::Forest,
    ] {
        take(&mut game, space);
    }
    assert_eq!(game.public.active_player, 0);
    let p = &game.public.players[0];
    assert_eq!(p.supply.clay, 2);
    assert_eq!(p.supply.reed, 1);
    game
}

fn assert_passed(game: &Game, owner: usize) {
    let left = (owner + 1) % game.config.players;
    for (i, hand) in game.cards.hands.iter().enumerate() {
        assert_eq!(hand.iter().any(|id| id == D002), i == left);
    }
    assert!(game
        .public
        .players
        .iter()
        .all(|p| !p.played_cards.iter().any(|id| id == D002)));
    game.validate().unwrap();
}

#[test]
fn d002_confirm_and_decline_both_resume_and_replay_from_the_same_saved_offer() {
    let mut game = affordable();
    let paid_food = game.public.players[0].supply.food - 1;
    let placed = game.public.workers_placed[0];
    let action = play_minor(Space::MeetingPlace);
    let before = game.state_hash();
    game.validate_action(&action).unwrap();
    assert_eq!(game.state_hash(), before);
    let Transition::Paused(decision) = game.apply_with_decisions(action).unwrap() else {
        panic!("playing D002 must pause for an optional renovation");
    };
    assert_eq!(decision.player, 0);
    assert_eq!(
        decision.kind,
        PendingKind::Renovate {
            source_card: D002.into(),
            cost: RenovateCost::Normal,
            target_house: None,
        }
    );
    assert_eq!(game.public.workers_placed[0], placed);
    assert_eq!(game.public.players[0].supply.food, paid_food);
    assert_eq!(game.public.players[0].house, House::Wood);
    assert!(!game.cards.hands.iter().flatten().any(|id| id == D002));
    let saved = game.save_json().unwrap();
    for confirmed in [false, true] {
        // The save loader replays a tail that is explicitly still paused.
        let mut restored = Game::load_json(&saved).unwrap();
        assert_eq!(restored.pending(), game.pending());
        assert_eq!(restored.state_hash(), game.state_hash());
        let grant = OnPlayRealActionGrant::for_card(D002).unwrap();
        assert!(restored.can_execute_on_play_real_action(0, &grant));
        assert!(!restored.can_execute_on_play_real_action(1, &grant));
        assert!(restored
            .execute_on_play_real_action(1, &grant, OnPlayRealActionChoice::Renovate)
            .is_err());
        assert_eq!(restored.save_json().unwrap(), saved);
        if confirmed {
            assert_eq!(
                restored
                    .resolve_pending_and_resume(PendingResolution::Renovate { confirmed })
                    .unwrap(),
                Transition::Completed
            );
        } else {
            assert!(
                !restored
                    .execute_on_play_real_action(0, &grant, OnPlayRealActionChoice::Decline)
                    .unwrap()
                    .executed
            );
        }
        assert!(!restored.has_pending());
        let p = &restored.public.players[0];
        assert_eq!(p.supply.food, paid_food);
        assert_eq!(p.house, if confirmed { House::Clay } else { House::Wood });
        assert_eq!(p.supply.clay, if confirmed { 0 } else { 2 });
        assert_eq!(p.supply.reed, u32::from(!confirmed));
        assert_eq!(restored.public.workers_placed[0], placed + 1);
        assert_eq!(restored.public.active_player, 1);
        assert_passed(&restored, 0);
        assert!(!restored.can_execute_on_play_real_action(0, &grant));
        assert_eq!(
            restored.log.events.last().unwrap().kind,
            "pending_resolution"
        );
        assert_eq!(replay(&restored).state_hash(), restored.state_hash());
        assert_eq!(
            Game::load_json(&restored.save_json().unwrap())
                .unwrap()
                .state_hash(),
            restored.state_hash()
        );
    }
}

#[test]
fn d002_without_building_resources_still_plays_and_passes_left_in_each_player_count() {
    for players in 2..=4 {
        for owner in [0, players - 1] {
            let mut game = new_game(players, owner, owner);
            let d002 = game.card_set.definition(D002).unwrap();
            assert_eq!(d002.cost, vec![(Good::Food, 1)]);
            assert_eq!(d002.post_play, PostPlayDestination::LeftNeighborHand);
            assert_eq!(game.public.active_player, owner);
            let food = game.public.players[owner].supply.food;
            assert_eq!(
                game.apply_with_decisions(play_minor(Space::MeetingPlace))
                    .unwrap(),
                Transition::Completed
            );
            assert_eq!(game.public.players[owner].house, House::Wood);
            assert_eq!(game.public.players[owner].supply.food, food - 1);
            assert_passed(&game, owner);
            assert_eq!(replay(&game).state_hash(), game.state_hash());
        }
    }
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition(D002)
        .is_none());
}

#[test]
fn d002_headless_default_uses_the_same_pending_resolution_as_explicit_confirmation() {
    let start = affordable();
    let action = play_minor(Space::MeetingPlace);
    let mut headless = start.clone();
    headless.apply(action.clone()).unwrap();
    let mut explicit = start;
    assert!(matches!(
        explicit.apply_with_decisions(action).unwrap(),
        Transition::Paused(_)
    ));
    explicit
        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .unwrap();
    assert_eq!(headless.state_hash(), explicit.state_hash());
    assert_eq!(headless.log.events, explicit.log.events);
    assert_passed(&headless, 0);
}

#[test]
fn d002_last_worker_renovates_before_harvest_in_both_preview_and_real_game() {
    let mut game = new_game(2, 0, 1);
    for space in [
        // Round 1 leaves the Clay Pit untouched.
        Space::Forest,
        Space::ReedBank,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Forest,
        Space::ClayPit,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Forest,
        Space::ReedBank,
        Space::DayLaborer,
        Space::GrainSeeds,
        // Round 4: it is now the last player's last placement.
        Space::Forest,
        Space::GrainSeeds,
        Space::DayLaborer,
    ] {
        take(&mut game, space);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0);
    assert!(game.will_harvest_after_work());
    let before = game.save_json().unwrap();
    let action = play_minor(Space::MeetingPlace);
    let preview = game.preview_harvest(&action, None).unwrap();
    assert_eq!(preview.players[0].house, House::Clay);
    assert_eq!(preview.players[0].supply.clay, 0);
    assert_eq!(
        game.save_json().unwrap(),
        before,
        "preview must not change the game"
    );
    assert!(matches!(
        game.apply_with_decisions(action).unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(game.public.round, 4, "harvest must wait for the choice");
    game.resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .unwrap();
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_passed(&game, 0);
    assert_eq!(replay(&game).state_hash(), game.state_hash());
}

#[test]
fn d002_uses_the_normal_renovation_discount_and_after_renovation_trigger() {
    let mut game = new_game_with_cards(2, 0, 0, &[D002, "D081"]);
    take(&mut game, Space::Forest);
    take(&mut game, Space::DayLaborer);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D081".into(),
        },
    })
    .unwrap();
    take(&mut game, Space::GrainSeeds);
    take(&mut game, Space::ClayPit);
    take(&mut game, Space::Forest);
    assert_eq!(game.public.players[0].supply.reed, 0);
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert!(matches!(
        game.apply_with_decisions(play_minor(Space::MeetingPlace))
            .unwrap(),
        Transition::Paused(_)
    ));
    let grant = OnPlayRealActionGrant::for_card(D002).unwrap();
    let outcome = game
        .execute_on_play_real_action(0, &grant, OnPlayRealActionChoice::Renovate)
        .unwrap();
    assert!(outcome.executed);
    assert_eq!(outcome.triggers.len(), 1);
    let player = &game.public.players[0];
    assert_eq!(player.house, House::Clay);
    assert_eq!(player.supply.clay, 0);
    assert_eq!(player.supply.reed, 0, "Roof Ladder waives the reed");
    assert_eq!(
        player.supply.stone, 1,
        "Roof Ladder triggers once after renovation"
    );
    assert_passed(&game, 0);
    assert_eq!(replay(&game).state_hash(), game.state_hash());
}

#[test]
fn d002_renovates_clay_with_normal_discounts_and_cannot_renovate_stone() {
    for house in [House::Clay, House::Stone] {
        let mut game = new_game(2, 0, 0);
        // A late-game resource fixture; the actual card, payment and choice
        // below still go through the production minor-improvement action.
        let player = &mut game.public.players[0];
        player.house = house;
        player.supply.stone = 1;
        player.supply.wood = 2;
        player.stone_cost_discount = 1;
        player.renovation_reed_discount = 1;
        player.timber_shingle_maker = true;
        let food = player.supply.food;
        let transition = game
            .apply_with_decisions(play_minor(Space::MeetingPlace))
            .unwrap();
        if house == House::Clay {
            assert!(matches!(transition, Transition::Paused(_)));
            game.resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
                .unwrap();
        } else {
            assert_eq!(transition, Transition::Completed);
        }
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Stone);
        assert_eq!(player.supply.food, food - 1);
        assert_eq!(player.supply.reed, 0);
        assert_eq!(player.supply.stone, u32::from(house == House::Stone));
        assert_eq!(player.supply.wood, 2 * u32::from(house == House::Stone));
        assert_eq!(player.farm[0].wood_on_room, u32::from(house == House::Clay));
        assert_passed(&game, 0);
    }
}

#[test]
fn d002_resumes_with_an_existing_round_space_schedule_in_the_work_snapshot() {
    use agricola_re_ai::cards::{card_set_for_game, CardKind};
    // A round-1 Chain Float reserves fields on rounds 8, 9 and 10. Those
    // numbers are JSON object keys both on the board and in the paused worker.
    let cards = card_set_for_game(2, true);
    let by_kind = |kind| {
        cards
            .definitions
            .iter()
            .filter(move |d| d.kind == kind && !matches!(d.id.as_str(), "B020" | D002))
            .map(|d| d.id.clone())
    };
    let mut occupations = by_kind(CardKind::Occupation);
    let mut minors = by_kind(CardKind::MinorImprovement);
    let hands = vec![
        occupations
            .by_ref()
            .take(7)
            .chain(minors.by_ref().take(5))
            .chain(["B020".into(), D002.into()])
            .collect(),
        occupations.take(7).chain(minors.take(7)).collect(),
    ];
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 4,
            ..Config::default()
        },
        cards,
        hands,
        0,
    )
    .unwrap();
    take(&mut game, Space::Forest);
    take(&mut game, Space::DayLaborer);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B020".into(),
        },
    })
    .unwrap();
    for space in [
        Space::GrainSeeds,
        Space::ClayPit,
        Space::Forest,
        Space::ReedBank,
        Space::GrainSeeds,
    ] {
        take(&mut game, space);
    }
    assert_eq!(game.public.round, 3);
    let scheduled = game.public.players[0].round_space_deliveries.clone();
    assert_eq!(scheduled.keys().copied().collect::<Vec<_>>(), [8, 9, 10]);
    let Transition::Paused(_) = game
        .apply_with_decisions(play_minor(Space::MeetingPlace))
        .unwrap()
    else {
        panic!("D002 must wait for its owner");
    };
    let saved = game.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.save_json().unwrap(), saved);
    assert_eq!(restored.pending(), game.pending());
    for confirmed in [false, true] {
        let mut resumed = restored.clone();
        let mut control = game.clone();
        for g in [&mut control, &mut resumed] {
            assert_eq!(
                g.resolve_pending_and_resume(PendingResolution::Renovate { confirmed })
                    .unwrap(),
                Transition::Completed
            );
        }
        assert_eq!(
            resumed.public.players[0].house,
            if confirmed { House::Clay } else { House::Wood }
        );
        assert_eq!(resumed.public.players[0].round_space_deliveries, scheduled);
        assert_passed(&resumed, 0);
        assert_eq!(resumed.save_json().unwrap(), control.save_json().unwrap());
        assert_eq!(resumed.log.events, replay(&resumed).log.events);
    }
    let mut edited: serde_json::Value = serde_json::from_str(&saved).unwrap();
    let schedule = &mut edited["pending"]["continuation"]["completion"]["previous_player"]
        ["round_space_deliveries"];
    let delivery = schedule.as_object_mut().unwrap().remove("10").unwrap();
    assert!(Game::load_json(&edited.to_string()).is_err());
    for invalid in ["010", "not-a-round", "256"] {
        let mut bad = edited.clone();
        bad["pending"]["continuation"]["completion"]["previous_player"]["round_space_deliveries"]
            [invalid] = delivery.clone();
        assert!(serde_json::from_value::<Game>(bad).is_err());
    }
}
