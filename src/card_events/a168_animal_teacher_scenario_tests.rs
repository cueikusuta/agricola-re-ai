//! A168 動物訓練士 (Animal Teacher) scenario tests through real `Game` actions
//! and the production after-worker dispatcher.
//!
//! Printed text (ledger `card_text`, `data/bga-card-specs/A168.json`): each
//! time you use the Lessons action space, immediately afterward you may also
//! buy 1 sheep/wild boar/cattle for 0/1/2 food. These scenarios cover the
//! 4-player-only eligibility, `Lessons` and 3-4p `ExtraLessons` scope, no
//! self-trigger on the action that plays A168, 0/1/2 food payment and atomic
//! rollback, decline/default paths, pasture placement boundaries, owner-only
//! and non-Lessons exclusions, Lessons fee ordering, and every-use repeats.

use super::dispatch_after_worker_with_previous;
use crate::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, CardState, PostPlayDestination,
};
use crate::engine::{Action, AnimalPlan, Detail};
use crate::model::{pasture_border, Animal, Config, Game, Good, Pasture, Player, Space, Tile};
use crate::pending::{PendingKind, PendingResolution, Transition};
use std::collections::{BTreeMap, BTreeSet};

const CARD: &str = "A168";
const SPEC: &str = include_str!("../../data/bga-card-specs/A168.json");
const TESTS: &str = include_str!("../../data/bga-card-tests/A168.json");

fn occ_filler(index: usize) -> String {
    format!("A168_SCEN_OCC_{index}")
}

fn min_filler(index: usize) -> String {
    format!("A168_SCEN_MIN_{index}")
}

fn plain_card(id: String, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn game_set() -> CardSet {
    let mut definitions = verified_band_a_cards()
        .into_iter()
        .filter(|card| card.id == CARD)
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 1, "A168 must be defined exactly once");
    for index in 0..27 {
        definitions.push(plain_card(occ_filler(index), CardKind::Occupation));
    }
    for index in 0..28 {
        definitions.push(plain_card(min_filler(index), CardKind::MinorImprovement));
    }
    let set = CardSet { definitions };
    set.validate(4)
        .expect("the A168 scenario set must validate");
    set
}

fn game_hands() -> Vec<Vec<String>> {
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
    hands[0].push(CARD.to_owned());
    for index in 0..6 {
        hands[0].push(occ_filler(index));
    }
    for (seat_offset, hand) in hands.iter_mut().skip(1).enumerate() {
        for offset in 0..7 {
            hand.push(occ_filler(6 + seat_offset * 7 + offset));
        }
    }
    for (seat, hand) in hands.iter_mut().enumerate() {
        for offset in 0..7 {
            hand.push(min_filler(seat * 7 + offset));
        }
    }
    hands
}

pub(crate) fn new_game() -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        },
        game_set(),
        game_hands(),
        0,
    )
    .expect("A168 4-player game setup")
}

fn play_occ(space: Space, card_id: &str) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    }
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn take_plain(game: &mut Game, seat: usize, space: Space) {
    assert_eq!(game.public.active_player, seat);
    let tr = game
        .apply_with_decisions(work(space))
        .unwrap_or_else(|err| panic!("seat {seat} on {space:?} must succeed: {err}"));
    assert!(matches!(tr, Transition::Completed));
    assert!(!game.has_pending());
}

fn finish_round_from_turn_two(game: &mut Game, seat_zero_space: Space) {
    take_plain(game, 1, Space::Forest);
    take_plain(game, 2, Space::ClayPit);
    take_plain(game, 3, Space::ReedBank);
    take_plain(game, 0, seat_zero_space);
    take_plain(game, 1, Space::Copse);
    take_plain(game, 2, Space::Grove);
    take_plain(game, 3, Space::Hollow);
}

fn game_ready_for_second_lessons(food_before_fee: u32) -> Game {
    let mut game = new_game();
    let tr = game
        .apply_with_decisions(play_occ(Space::Lessons, CARD))
        .expect("playing A168 on Lessons succeeds");
    assert!(matches!(tr, Transition::Completed));
    assert!(!game.has_pending(), "A168 must not self-trigger on play");
    finish_round_from_turn_two(&mut game, Space::GrainSeeds);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    game.public.players[0]
        .supply
        .set(Good::Food, food_before_fee);
    game
}

pub(crate) fn game_ready_for_a168_b063_lessons(final_worker: bool) -> Game {
    let mut set = game_set();
    let mut hands = game_hands();
    let b063 = card_set_for_game(4, true)
        .definition("B063")
        .unwrap()
        .clone();
    let replaced = min_filler(0);
    *set.definitions
        .iter_mut()
        .find(|card| card.id == replaced)
        .unwrap() = b063;
    hands[0][7] = "B063".into();
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    take_plain(&mut game, 0, Space::Forest);
    take_plain(&mut game, 1, Space::Copse);
    take_plain(&mut game, 2, Space::ClayPit);
    take_plain(&mut game, 3, Space::ReedBank);
    assert!(matches!(
        game.apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B063".into(),
            },
        })
        .unwrap(),
        Transition::Completed
    ));
    take_plain(&mut game, 1, Space::Hollow);
    take_plain(&mut game, 2, Space::Grove);
    take_plain(&mut game, 3, Space::Fishing);
    assert!(matches!(
        game.apply_with_decisions(play_occ(Space::Lessons, CARD))
            .unwrap(),
        Transition::Completed
    ));
    finish_round_from_turn_two(&mut game, Space::GrainSeeds);
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.grain, 1);
    if final_worker {
        // P1 takes the start marker in R3 so P0 places the last person in R4.
        for (seat, space) in [
            (0, Space::DayLaborer),
            (1, Space::MeetingPlace),
            (2, Space::Forest),
            (3, Space::ReedBank),
            (0, Space::Fishing),
            (1, Space::Copse),
            (2, Space::Grove),
            (3, Space::Hollow),
            (1, Space::Forest),
            (2, Space::ClayPit),
            (3, Space::ReedBank),
            (0, Space::DayLaborer),
            (1, Space::Copse),
            (2, Space::Grove),
            (3, Space::Hollow),
        ] {
            take_plain(&mut game, seat, space);
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, 0);
        assert!(game.will_harvest_after_work());
    }
    game
}

pub(crate) fn game_ready_for_a168_d092_lessons() -> Game {
    game_ready_for_d092(false)
}

fn game_ready_for_d092(e122_first: bool) -> Game {
    let mut set = game_set();
    let mut hands = game_hands();
    let d092 = card_set_for_game(4, true)
        .definition("D092")
        .unwrap()
        .clone();
    let replaced = occ_filler(5);
    *set.definitions
        .iter_mut()
        .find(|card| card.id == replaced)
        .unwrap() = d092;
    hands[0][6] = "D092".into();
    let first_occupation = if e122_first {
        let e122 = card_set_for_game(4, true)
            .definition("E122")
            .unwrap()
            .clone();
        let replaced = occ_filler(4);
        *set.definitions
            .iter_mut()
            .find(|card| card.id == replaced)
            .unwrap() = e122;
        hands[0][5] = "E122".into();
        "E122"
    } else {
        CARD
    };
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 168,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let opposing_first = [Space::Copse, Space::ClayPit, Space::Grove];
    let opposing_second = [Space::Hollow, Space::Fishing, Space::GrainSeeds];
    for _ in 1..=2 {
        take_plain(&mut game, 0, Space::Forest);
        for (offset, space) in opposing_first.into_iter().enumerate() {
            take_plain(&mut game, offset + 1, space);
        }
        take_plain(&mut game, 0, Space::ReedBank);
        for (offset, space) in opposing_second.into_iter().enumerate() {
            take_plain(&mut game, offset + 1, space);
        }
    }
    game = (0..crate::model::FARM_CELLS)
        .find_map(|cell| {
            let mut trial = game.clone();
            let transition = trial.apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![cell],
                    stables: vec![],
                },
            });
            matches!(transition, Ok(Transition::Completed)).then_some(trial)
        })
        .expect("the normally acquired wood and reed pay for a legal room");
    for (offset, space) in opposing_first.into_iter().enumerate() {
        take_plain(&mut game, offset + 1, space);
    }
    assert!(matches!(
        game.apply_with_decisions(play_occ(Space::Lessons, first_occupation))
            .unwrap(),
        Transition::Completed
    ));
    for (offset, space) in opposing_second.into_iter().enumerate() {
        take_plain(&mut game, offset + 1, space);
    }
    let d092_work = game
        .apply_with_decisions(play_occ(Space::Lessons, "D092"))
        .unwrap();
    if e122_first {
        assert!(matches!(d092_work, Transition::Completed));
    } else {
        assert_a168_offer(&d092_work);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed":false}),
        })
        .unwrap();
    }
    for (offset, space) in opposing_first.into_iter().enumerate() {
        take_plain(&mut game, offset + 1, space);
    }
    // The untouched food accumulation pays for harvest and the next lesson.
    // Use the first R5 worker so the newborn is still present after the CPU seats.
    take_plain(&mut game, 0, Space::TravelingPlayers);
    for (offset, space) in opposing_second.into_iter().enumerate() {
        take_plain(&mut game, offset + 1, space);
    }
    assert_eq!(game.public.round, 5);
    assert!(game.public.players[0].supply.food > 0);
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].rooms(), 3);
    game
}

/// E122 pauses before worker placement; its answer commits placement before
/// the remaining AfterWorker scan offers D092.
fn pause_d092_at_committed_meeting_place(game: &mut Game) {
    let actor = 0;
    let space = Space::MeetingPlace;
    let before = game.public.workers_placed[actor];
    let Transition::Paused(e122) = game
        .apply_with_decisions(Action {
            space,
            detail: Detail::PlayMinor {
                card_id: min_filler(0),
            },
        })
        .unwrap()
    else {
        panic!("E122 must follow the ordinary minor improvement");
    };
    let PendingKind::ChooseGain {
        source_card,
        options,
    } = &e122.kind
    else {
        panic!("expected E122's resource choice");
    };
    assert_eq!(source_card, "E122");
    let chosen = options
        .iter()
        .find(|option| option.good == Good::Wood)
        .unwrap()
        .clone();
    let Transition::Paused(d092) = game
        .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen })
        .unwrap()
    else {
        panic!("D092 must follow the E122 choice");
    };
    assert!(matches!(
        &d092.kind,
        PendingKind::Custom { source_card, .. } if source_card == "D092"
    ));
    let crate::pending::Continuation::PostWork {
        resume, completion, ..
    } = &d092.continuation
    else {
        panic!("D092 must resume the same work");
    };
    assert!(resume.space_applied);
    assert_eq!(completion.action.space, space);
    assert_eq!(game.public.workers_placed[actor], before + 1);
}

fn d092_birth_spaces(game: &Game) -> Vec<Space> {
    game.public
        .returning_home
        .placements
        .iter()
        .filter(|record| record.owner == 0 && record.is_newborn)
        .map(|record| record.space)
        .collect()
}

fn independently_replay_d092_game(game: &Game) -> Game {
    Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap()
}

#[test]
fn d092_after_a_committed_meeting_place_records_one_newborn_and_replays() {
    let mut game = game_ready_for_d092(true);
    let actor = 0;
    let space = Space::MeetingPlace;
    let before = game.public.workers_placed[actor];
    pause_d092_at_committed_meeting_place(&mut game);
    assert!(d092_birth_spaces(&game).is_empty());
    for accept in [true, false] {
        let mut after = game.clone();
        assert!(matches!(
            after
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":accept}),
                })
                .unwrap(),
            Transition::Completed
        ));
        assert_eq!(after.public.workers_placed[actor], before + 1);
        assert_eq!(after.public.players[actor].family, 2 + u8::from(accept));
        assert_eq!(after.public.players[actor].newborns, u8::from(accept));
        assert_eq!(
            d092_birth_spaces(&after),
            if accept { vec![space] } else { vec![] }
        );
        let restored = Game::load_json(&after.save_json().unwrap()).unwrap();
        assert_eq!(restored.state_hash(), after.state_hash());
        assert_eq!(d092_birth_spaces(&restored), d092_birth_spaces(&after));
    }
}

fn use_d092_owned_space_without_growth(game: &mut Game, space: Space) {
    assert_eq!(game.public.active_player, 0);
    match game.apply_with_decisions(work(space)).unwrap() {
        Transition::Paused(pending) => {
            assert!(matches!(
                &pending.kind,
                PendingKind::Custom { source_card, .. } if source_card == "D092"
            ));
            assert!(matches!(
                game.resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":false}),
                })
                .unwrap(),
                Transition::Completed
            ));
        }
        Transition::Completed => {}
    }
}

#[test]
fn d092_newborn_returns_and_pays_one_food_in_the_real_round_seven_harvest() {
    let mut game = game_ready_for_d092(true);
    let other_first = [Space::Forest, Space::ClayPit, Space::ReedBank];
    let other_second = [Space::Copse, Space::Grove, Space::Hollow];
    for round in [5, 6] {
        assert_eq!(game.public.round, round);
        use_d092_owned_space_without_growth(&mut game, Space::DayLaborer);
        for (offset, space) in other_first.into_iter().enumerate() {
            take_plain(&mut game, offset + 1, space);
        }
        use_d092_owned_space_without_growth(&mut game, Space::TravelingPlayers);
        for (offset, space) in other_second.into_iter().enumerate() {
            take_plain(&mut game, offset + 1, space);
        }
    }
    assert_eq!(game.public.round, 7);
    pause_d092_at_committed_meeting_place(&mut game);

    for accept in [true, false] {
        let mut after = game.clone();
        assert!(matches!(
            after
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed":accept}),
                })
                .unwrap(),
            Transition::Completed
        ));
        let replayed = independently_replay_d092_game(&after);
        assert_eq!(replayed.state_hash(), after.state_hash());
        assert_eq!(replayed.public.players[0].newborns, u8::from(accept));
        assert_eq!(
            d092_birth_spaces(&replayed),
            if accept {
                vec![Space::MeetingPlace]
            } else {
                vec![]
            }
        );
        assert_eq!(d092_birth_spaces(&replayed), d092_birth_spaces(&after));

        for (offset, space) in other_first.into_iter().enumerate() {
            take_plain(&mut after, offset + 1, space);
        }
        use_d092_owned_space_without_growth(&mut after, Space::DayLaborer);
        take_plain(&mut after, 1, Space::Copse);
        take_plain(&mut after, 2, Space::Grove);
        assert!(after.will_harvest_after_work());
        let food_before = after.public.players[0].supply.food;
        let begging_before = after.public.players[0].begging;
        assert!(food_before >= 5);
        take_plain(&mut after, 3, Space::Hollow);
        assert_eq!(after.public.round, 8);
        let owner = &after.public.players[0];
        assert_eq!(owner.family, 2 + u8::from(accept));
        assert_eq!(owner.newborns, 0);
        assert_eq!(owner.begging, begging_before);
        assert_eq!(owner.supply.food, food_before - if accept { 5 } else { 4 });
        assert!(d092_birth_spaces(&after).is_empty());

        let replayed = independently_replay_d092_game(&after);
        assert_eq!(replayed.state_hash(), after.state_hash());
        assert_eq!(d092_birth_spaces(&replayed), d092_birth_spaces(&after));
    }
}

fn assert_a168_offer(tr: &Transition) {
    let Transition::Paused(decision) = tr else {
        panic!("expected A168 optional_buy_animal pause, got {tr:?}");
    };
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        panic!("expected Custom pending kind, got {:?}", decision.kind);
    };
    assert_eq!(source_card, CARD);
    assert_eq!(payload["type"], "optional_buy_animal");
    assert_eq!(payload["mode"], "table");
    assert_eq!(payload["sheep_food"], 0);
    assert_eq!(payload["boar_food"], 1);
    assert_eq!(payload["cattle_food"], 2);
}

fn add_single_cell_pastures(player: &mut Player, cells: &[usize]) {
    let mut fences = BTreeSet::new();
    for (id, &cell) in cells.iter().enumerate() {
        player.farm[cell].tile = Tile::Pasture { id: id as u8 };
        player.pastures.push(Pasture {
            id: id as u8,
            cells: vec![cell],
            animal: None,
            quantity: 0,
        });
        fences.extend(pasture_border(&[cell]));
    }
    player.fences = fences;
}

fn pasture_plan(animal: Animal, pasture_id: u8) -> AnimalPlan {
    AnimalPlan {
        animal,
        to_pastures: vec![(pasture_id, 1)],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: 0,
        to_cards: vec![],
    }
}

fn run_dispatch(
    set: &CardSet,
    players: &mut [Player],
    actor: usize,
    space: Space,
    previous_player: Option<Player>,
) -> (Transition, Option<crate::pending::PendingDecision>) {
    let mut cards = CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let used = BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    let mut well_schedule = BTreeMap::new();
    let tr = dispatch_after_worker_with_previous(
        set,
        actor,
        space,
        None,
        &mut cards,
        players,
        &mut market,
        &mut well,
        2,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        true,
        &mut well_schedule,
        previous_player,
        None,
        None,
        1,
        vec![],
    )
    .expect("after-worker dispatch must succeed");
    (tr, pending)
}

#[test]
fn a168_definition_spec_and_eligibility_match_printed_text() {
    let set = card_set_for_game(4, true);
    let card = set.definition(CARD).expect("A168 in the 4-player pool");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(card.use_limit.is_none());
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.effects.len(), 2);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
            space: Space::Lessons,
            sheep_food: 0,
            boar_food: 1,
            cattle_food: 2,
        }
    )));
    assert!(card_set_for_game(2, true).definition(CARD).is_none());
    assert!(card_set_for_game(3, true).definition(CARD).is_none());

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A168 spec JSON");
    assert_eq!(spec["card_id"], CARD);
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["bga"]["eligibility"]["2"], "no");
    assert_eq!(spec["bga"]["eligibility"]["3"], "no");
    assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
    assert_eq!(spec["review"]["implementation_status"], "tested");

    let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A168 test JSON");
    let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
        .as_array()
        .expect("spec test_case_ids")
        .iter()
        .map(|v| v.as_str().expect("case id string"))
        .collect();
    let test_ids: Vec<&str> = tests["cases"]
        .as_array()
        .expect("contract cases")
        .iter()
        .map(|v| v["id"].as_str().expect("case id string"))
        .collect();
    assert_eq!(spec_ids, test_ids);
}

#[test]
fn a168_does_not_trigger_when_playing_itself_on_lessons_or_extra_lessons() {
    let mut on_lessons = new_game();
    on_lessons.public.players[0].supply.set(Good::Food, 0);
    let tr = on_lessons
        .apply_with_decisions(play_occ(Space::Lessons, CARD))
        .expect("first occupation on Lessons is free");
    assert!(matches!(tr, Transition::Completed));
    assert!(!on_lessons.has_pending());
    assert_eq!(on_lessons.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(on_lessons.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(on_lessons.public.players[0].animal_count(Animal::Boar), 0);
    assert_eq!(on_lessons.public.players[0].animal_count(Animal::Cattle), 0);
    assert_eq!(
        on_lessons.public.players[0].played_cards,
        vec![CARD.to_owned()]
    );

    let mut on_extra = new_game();
    on_extra.public.players[0].supply.set(Good::Food, 1);
    let tr = on_extra
        .apply_with_decisions(play_occ(Space::ExtraLessons, CARD))
        .expect("first occupation on 4p ExtraLessons costs 1 food");
    assert!(matches!(tr, Transition::Completed));
    assert!(!on_extra.has_pending());
    assert_eq!(on_extra.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(on_extra.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(on_extra.public.players[0].animal_count(Animal::Boar), 0);
    assert_eq!(on_extra.public.players[0].animal_count(Animal::Cattle), 0);
    assert_eq!(
        on_extra.public.players[0].played_cards,
        vec![CARD.to_owned()]
    );
}

#[test]
fn a168_buys_sheep_boar_or_cattle_at_printed_food_costs() {
    let cases = [
        ("sheep", Animal::Sheep, 1u32, 0u32),
        ("boar", Animal::Boar, 2u32, 1u32),
        ("cattle", Animal::Cattle, 3u32, 2u32),
    ];
    for (name, animal, food_before_fee, expected_buy_cost) in cases {
        let mut game = game_ready_for_second_lessons(food_before_fee);
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
            .expect("second occupation on Lessons pauses for A168");
        assert_a168_offer(&tr);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            expected_buy_cost,
            "1-food Lessons fee must be deducted before {name} purchase"
        );
        let done = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "animal": name }),
            })
            .expect("valid animal purchase succeeds");
        assert!(matches!(done, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[0].animal_count(animal), 1);
    }
}

#[test]
fn a168_extra_lessons_triggers_and_repeats_every_use() {
    let mut game = new_game();
    add_single_cell_pastures(&mut game.public.players[0], &[1, 2]);
    game.public.players[0].supply.set(Good::Food, 7);

    // Round 1, turn 1: play A168 itself on Lessons (fee 0, no self-trigger).
    let tr = game
        .apply_with_decisions(play_occ(Space::Lessons, CARD))
        .expect("playing A168 on Lessons succeeds");
    assert!(matches!(tr, Transition::Completed));
    assert!(!game.has_pending());

    take_plain(&mut game, 1, Space::Forest);
    take_plain(&mut game, 2, Space::ClayPit);
    take_plain(&mut game, 3, Space::ReedBank);

    // Round 1, turn 5: 2nd occupation on 4p ExtraLessons (fee 1 -> 6 food left).
    let tr = game
        .apply_with_decisions(play_occ(Space::ExtraLessons, &occ_filler(0)))
        .expect("ExtraLessons triggers A168");
    assert_a168_offer(&tr);
    let done = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "animal": "sheep",
                "plan": pasture_plan(Animal::Sheep, 0),
            }),
        })
        .expect("buying sheep on ExtraLessons succeeds");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(game.public.players[0].supply.get(Good::Food), 6);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);

    take_plain(&mut game, 1, Space::Copse);
    take_plain(&mut game, 2, Space::Grove);
    take_plain(&mut game, 3, Space::Hollow);
    assert_eq!(game.public.round, 2);

    // Round 2, turn 1: 3rd occupation on Lessons (fee 1 -> 5 food left).
    let tr = game
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(1)))
        .expect("second trigger on Lessons");
    assert_a168_offer(&tr);
    let done = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "animal": "boar",
                "plan": pasture_plan(Animal::Boar, 1),
            }),
        })
        .expect("buying boar on Lessons succeeds");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(game.public.players[0].supply.get(Good::Food), 4);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);

    finish_round_from_turn_two(&mut game, Space::GrainSeeds);
    assert_eq!(game.public.round, 3);

    // Round 3, turn 1: 4th occupation on 4p ExtraLessons (fee 2 -> 2 food left).
    let tr = game
        .apply_with_decisions(play_occ(Space::ExtraLessons, &occ_filler(2)))
        .expect("third trigger on ExtraLessons");
    assert_a168_offer(&tr);
    let done = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "cattle" }),
        })
        .expect("buying cattle on ExtraLessons succeeds");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
}

#[test]
fn a168_declining_offer_and_headless_default_change_nothing() {
    for payload in [
        serde_json::json!({ "animal": "none" }),
        serde_json::json!({ "confirmed": false }),
    ] {
        let mut game = game_ready_for_second_lessons(3);
        let tr = game
            .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
            .expect("second Lessons pauses for A168");
        assert_a168_offer(&tr);
        let done = game
            .resolve_pending_and_resume(PendingResolution::Custom { payload })
            .expect("decline resolution succeeds");
        assert!(matches!(done, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 0);
    }

    let mut headless = game_ready_for_second_lessons(3);
    headless
        .apply(play_occ(Space::Lessons, &occ_filler(0)))
        .expect("headless apply declines A168 via default_resolution");
    assert!(!headless.has_pending());
    assert!(headless.public.players[0]
        .played_cards
        .contains(&occ_filler(0)));
    assert_eq!(headless.public.players[0].supply.get(Good::Food), 2);
    assert_eq!(headless.public.players[0].animal_count(Animal::Sheep), 0);
}

#[test]
fn a168_unpayable_or_invalid_choices_roll_back_atomically() {
    let mut zero_food = game_ready_for_second_lessons(1);
    let tr = zero_food
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
        .expect("paused with 0 food left");
    assert_a168_offer(&tr);
    for invalid in ["boar", "cattle", "horse"] {
        assert!(zero_food
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "animal": invalid }),
            })
            .is_err());
        assert!(zero_food.has_pending());
        assert_eq!(zero_food.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(zero_food.public.players[0].animal_count(Animal::Boar), 0);
        assert_eq!(zero_food.public.players[0].animal_count(Animal::Cattle), 0);
    }
    let done = zero_food
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "sheep" }),
        })
        .expect("0-food sheep still succeeds after rollback");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(zero_food.public.players[0].animal_count(Animal::Sheep), 1);

    let mut one_food = game_ready_for_second_lessons(2);
    let tr = one_food
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
        .expect("paused with 1 food left");
    assert_a168_offer(&tr);
    assert!(one_food
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "cattle" }),
        })
        .is_err());
    assert!(one_food.has_pending());
    assert_eq!(one_food.public.players[0].supply.get(Good::Food), 1);
    assert_eq!(one_food.public.players[0].animal_count(Animal::Cattle), 0);
    let done = one_food
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "boar" }),
        })
        .expect("1-food boar still succeeds after cattle rejection");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(one_food.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(one_food.public.players[0].animal_count(Animal::Boar), 1);
}

#[test]
fn a168_placement_boundary_pasture_plan_and_occupied_pet_rollback() {
    let mut game = game_ready_for_second_lessons(2);
    add_single_cell_pastures(&mut game.public.players[0], &[1]);
    game.public.players[0].pet = Some(Animal::Boar);

    let tr = game
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
        .expect("paused with occupied pet and empty pasture");
    assert_a168_offer(&tr);

    assert!(game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "sheep" }),
        })
        .is_err());
    assert!(game.has_pending());
    assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);

    let done = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "animal": "sheep",
                "plan": pasture_plan(Animal::Sheep, 0),
            }),
        })
        .expect("explicit pasture plan succeeds when pet is occupied");
    assert!(matches!(done, Transition::Completed));
    assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
    assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);
}

#[test]
fn a168_lessons_fees_are_paid_before_the_buy_offer() {
    let mut game = game_ready_for_second_lessons(0);
    let before = game.public.players[0].clone();
    assert!(game
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
        .is_err());
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].played_cards, before.played_cards);
    assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
    assert!(game.cards.hands[0].contains(&occ_filler(0)));

    let mut third_occ = game_ready_for_second_lessons(3);
    let tr = third_occ
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(0)))
        .expect("second occupation pauses for A168");
    assert_a168_offer(&tr);
    third_occ
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "none" }),
        })
        .expect("decline second offer");
    finish_round_from_turn_two(&mut third_occ, Space::GrainSeeds);
    assert_eq!(third_occ.public.round, 3);
    third_occ.public.players[0].supply.set(Good::Food, 2);

    let tr = third_occ
        .apply_with_decisions(play_occ(Space::ExtraLessons, &occ_filler(1)))
        .expect("third occupation on 4p ExtraLessons pays 2 food then pauses");
    assert_a168_offer(&tr);
    assert_eq!(third_occ.public.players[0].supply.get(Good::Food), 0);
    assert!(third_occ
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "boar" }),
        })
        .is_err());
    third_occ
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "animal": "sheep" }),
        })
        .expect("0-food sheep still available after 2-food ExtraLessons fee");
    assert_eq!(third_occ.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(third_occ.public.players[0].animal_count(Animal::Sheep), 1);
}

#[test]
fn a168_non_lessons_spaces_and_other_players_do_not_trigger() {
    let mut game = new_game();
    game.public.players[1].supply.set(Good::Food, 2);

    let tr = game
        .apply_with_decisions(play_occ(Space::Lessons, CARD))
        .expect("play A168");
    assert!(matches!(tr, Transition::Completed));

    // Seat 1 uses ExtraLessons (while seat 0 owns A168).
    let tr = game
        .apply_with_decisions(play_occ(Space::ExtraLessons, &occ_filler(6)))
        .expect("seat 1 ExtraLessons must not trigger seat 0's A168");
    assert!(matches!(tr, Transition::Completed));
    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
    assert_eq!(game.public.players[1].animal_count(Animal::Sheep), 0);

    take_plain(&mut game, 2, Space::ClayPit);
    take_plain(&mut game, 3, Space::ReedBank);
    take_plain(&mut game, 0, Space::MeetingPlace);
    take_plain(&mut game, 1, Space::Copse);
    take_plain(&mut game, 2, Space::Grove);
    take_plain(&mut game, 3, Space::Hollow);

    // Round 2: seat 0 takes non-Lessons spaces; seat 1 uses Lessons.
    take_plain(&mut game, 0, Space::Forest);
    let tr = game
        .apply_with_decisions(play_occ(Space::Lessons, &occ_filler(7)))
        .expect("seat 1 Lessons must not trigger seat 0's A168");
    assert!(matches!(tr, Transition::Completed));
    assert!(!game.has_pending());
    take_plain(&mut game, 2, Space::ClayPit);
    take_plain(&mut game, 3, Space::ReedBank);
    take_plain(&mut game, 0, Space::DayLaborer);
    assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);

    let set = game_set();
    for space in [
        Space::DayLaborer,
        Space::SheepMarket,
        Space::PigMarket,
        Space::CattleMarket,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::GrainSeeds,
        Space::ResourceMarket,
        Space::TravelingPlayers,
        Space::MeetingPlace,
    ] {
        let mut players = (0..4).map(|seat| Player::new(seat, 5)).collect::<Vec<_>>();
        players[0].played_cards.push(CARD.to_owned());
        let prev = players[0].clone();
        let (tr, pending) = run_dispatch(&set, &mut players, 0, space, Some(prev));
        assert!(matches!(tr, Transition::Completed), "{space:?}");
        assert!(pending.is_none(), "{space:?}");
    }
}

#[test]
fn a168_dispatcher_respects_previous_player_snapshot_and_missing_card() {
    let mut set = game_set();
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "OTHER_LESSONS_CLAY".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerGain {
            space: Space::Lessons,
            good: Good::Clay,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    });

    // Unplayed A168 stays silent on both Lessons and ExtraLessons.
    for space in [Space::Lessons, Space::ExtraLessons] {
        let mut players = (0..4).map(|seat| Player::new(seat, 5)).collect::<Vec<_>>();
        let (tr, pending) = run_dispatch(&set, &mut players, 0, space, None);
        assert!(matches!(tr, Transition::Completed));
        assert!(pending.is_none());
    }

    // Without a pre-action snapshot, an already-played A168 fires on both spaces.
    for space in [Space::Lessons, Space::ExtraLessons] {
        let mut players = (0..4).map(|seat| Player::new(seat, 5)).collect::<Vec<_>>();
        players[0].played_cards.push(CARD.to_owned());
        let (tr, pending) = run_dispatch(&set, &mut players, 0, space, None);
        assert_a168_offer(&tr);
        assert!(pending.is_some());
    }

    // With a pre-action snapshot lacking A168, neither Lessons nor ExtraLessons fires A168
    // and no ChooseTriggerOrder pause appears alongside another Lessons effect.
    let mut players = (0..4).map(|seat| Player::new(seat, 5)).collect::<Vec<_>>();
    players[0]
        .played_cards
        .push("OTHER_LESSONS_CLAY".to_owned());
    let prev_without_a168 = players[0].clone();
    players[0].played_cards.push(CARD.to_owned());
    let (tr, pending) = run_dispatch(
        &set,
        &mut players,
        0,
        Space::Lessons,
        Some(prev_without_a168),
    );
    assert!(matches!(tr, Transition::Completed));
    assert!(pending.is_none());
    assert_eq!(players[0].supply.clay, 1);

    let mut players_extra = (0..4).map(|seat| Player::new(seat, 5)).collect::<Vec<_>>();
    players_extra[0].played_cards.push(CARD.to_owned());
    let (tr, pending) = run_dispatch(
        &set,
        &mut players_extra,
        0,
        Space::ExtraLessons,
        Some(Player::new(0, 5)),
    );
    assert!(matches!(tr, Transition::Completed));
    assert!(pending.is_none());

    // With A168 already present in the pre-action snapshot, both spaces pause.
    for space in [Space::Lessons, Space::ExtraLessons] {
        let mut players = (0..4).map(|seat| Player::new(seat, 5)).collect::<Vec<_>>();
        players[0].played_cards.push(CARD.to_owned());
        let prev = players[0].clone();
        let (tr, pending) = run_dispatch(&set, &mut players, 0, space, Some(prev));
        assert_a168_offer(&tr);
        assert!(pending.is_some());
    }
}
