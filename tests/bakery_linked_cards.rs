//! Contract tests for the four linked Bake Bread minor improvements.
//!
//! Spec contracts: data/bga-card-tests/{A030,B067,C061,D066}.json.
//! All effects are exercised through the real worker-action path, not a mock.

use agricola_re_ai::cards::{
    verified_band_a_cards, verified_band_b_cards, verified_band_c_cards, verified_band_d_cards,
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, RoundCard, Space, Tile};
use agricola_re_ai::model::{Crop, Good};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn definition(id: &str) -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .chain(verified_band_b_cards())
        .chain(verified_band_c_cards())
        .chain(verified_band_d_cards())
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must be defined in its band pool"))
}

fn game_with_card_in_hand(id: &str) -> Game {
    let mut set = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    set.definitions.retain(|card| card.id != id);
    set.definitions.push(definition(id));
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 0,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("single-card hand setup");
    game.public.active_player = 0;
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|card_id| card_id != id);
    }
    game.cards.undealt.retain(|card_id| card_id != id);
    game.cards.hands[0].push(id.to_owned());
    game
}

fn game_with_cards(ids: &[&str]) -> Game {
    let mut set = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    for id in ids {
        set.definitions.push(definition(id));
    }
    let mut game = (67..2_000u64)
        .map(|seed| {
            Game::with_cards(
                Config {
                    players: 2,
                    seed,
                    additional_action_space_enabled: false,
                },
                set.clone(),
            )
            .expect("bakery test game setup")
        })
        .find(|game| game.public.revealed.first() == Some(&RoundCard::GrainUtilization))
        .expect("a seed must reveal GrainUtilization in round 1");
    game.public.active_player = 0;
    for id in ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|card_id| card_id != id);
        }
        game.cards.undealt.retain(|card_id| card_id != id);
        game.public.players[0].played_cards.push((*id).to_owned());
    }
    game
}

fn give_fireplace(game: &mut Game) {
    let position = game
        .public
        .improvement_market
        .iter()
        .position(|improvement| *improvement == Improvement::Fireplace2)
        .expect("Fireplace2 must start in the market");
    let fireplace = game.public.improvement_market.remove(position);
    game.public.players[0].improvements.push(fireplace);
}

fn bake() -> Action {
    Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    }
}

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn apply_completed(game: &mut Game, action: Action) {
    let transition = game
        .apply_with_decisions(action)
        .expect("action must be legal");
    assert_eq!(transition, Transition::Completed);
}

fn prepare_two_own_accumulation_workers(game: &mut Game) {
    game.public.players[0].family = 3;
    game.public.work_quota[0] = 3;
    apply_completed(game, plain(Space::Forest));
    apply_completed(game, plain(Space::DayLaborer));
    apply_completed(game, plain(Space::ClayPit));
    apply_completed(game, plain(Space::Fishing));
}

#[test]
fn b067_normal_gains_one_grain_per_own_person_before_baking() {
    let mut game = game_with_cards(&["B067"]);
    give_fireplace(&mut game);
    prepare_two_own_accumulation_workers(&mut game);
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.food = 0;

    apply_completed(&mut game, bake());

    let player = &game.public.players[0];
    assert_eq!(
        player.supply.grain, 1,
        "two workers grant 2, baking spends 1"
    );
    assert_eq!(
        player.supply.food, 2,
        "the ordinary Fireplace2 conversion remains"
    );
}

#[test]
fn b067_none_ignores_opponent_people_on_accumulation_spaces() {
    let mut game = game_with_cards(&["B067"]);
    give_fireplace(&mut game);
    game.public.active_player = 1;
    apply_completed(&mut game, plain(Space::Forest));
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 0;

    apply_completed(&mut game, bake());

    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, 2);
}

#[test]
fn b067_not_triggered_by_a_non_baking_action() {
    let mut game = game_with_cards(&["B067"]);
    prepare_two_own_accumulation_workers(&mut game);
    game.public.players[0].supply.grain = 0;

    apply_completed(&mut game, plain(Space::GrainSeeds));

    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "only the Grain Seeds space's ordinary grain is gained"
    );
}

fn resolve_before_bake_exchange(game: &mut Game, confirmed: bool) {
    let resolution: PendingResolution = serde_json::from_value(serde_json::json!({
        "kind": "before_bake_bread_optional_exchange",
        "confirmed": confirmed,
    }))
    .expect("before-bake resolution must deserialize");
    let transition = game
        .resolve_pending_and_resume(resolution)
        .expect("before-bake decision must resolve and resume the action");
    assert_eq!(transition, Transition::Completed);
}

#[test]
fn d066_normal_exchanges_clay_for_grain_before_baking() {
    let mut game = game_with_cards(&["D066"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    resolve_before_bake_exchange(&mut game, true);

    let player = &game.public.players[0];
    assert_eq!(player.supply.clay, 0, "clay_delta -1");
    assert_eq!(player.supply.grain, 0, "the exchanged grain is baked");
    assert_eq!(player.supply.food, 2, "the ordinary bake still resolves");
}

#[test]
fn d066_declined_keeps_clay_and_uses_existing_grain() {
    let mut game = game_with_cards(&["D066"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    resolve_before_bake_exchange(&mut game, false);

    let player = &game.public.players[0];
    assert_eq!(player.supply.clay, 1, "declining does not spend clay");
    assert_eq!(player.supply.grain, 0, "the existing grain is baked");
    assert_eq!(player.supply.food, 2);
}

#[test]
fn d066_not_triggered_by_a_non_baking_action() {
    let mut game = game_with_cards(&["D066"]);
    game.public.players[0].supply.clay = 1;

    apply_completed(&mut game, plain(Space::Forest));

    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert!(game.pending().is_none());
}

fn after_bake_resolution(confirmed: bool) -> PendingResolution {
    serde_json::from_value(serde_json::json!({
        "kind": "after_bake_bread_optional_exchange",
        "confirmed": confirmed,
    }))
    .expect("after-bake resolution must deserialize")
}

fn resolve_after_bake_exchange(game: &mut Game, confirmed: bool) {
    let transition = game
        .resolve_pending_and_resume(after_bake_resolution(confirmed))
        .expect("after-bake decision must resolve and finish the action");
    assert_eq!(transition, Transition::Completed);
}

#[test]
fn a030_normal_exchanges_remaining_grain_for_food_and_bonus_point() {
    let mut game = game_with_cards(&["A030"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.grain = 2;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    resolve_after_bake_exchange(&mut game, true);

    let player = &game.public.players[0];
    assert_eq!(player.supply.grain, 0, "one grain baked, one exchanged");
    assert_eq!(player.supply.food, 4, "two food from each conversion");
    assert_eq!(player.bonus_points, 1);
    assert_eq!(player.card_points, 0, "bonus points are not printed points");
}

#[test]
fn a030_not_triggered_when_no_grain_remains_after_baking() {
    let mut game = game_with_cards(&["A030"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 0;

    apply_completed(&mut game, bake());

    let player = &game.public.players[0];
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.food, 2, "only the ordinary bake resolves");
    assert_eq!(player.bonus_points, 0);
    assert!(game.pending().is_none());
}

#[test]
fn c061_normal_exchanges_remaining_grain_for_food_and_bonus_point() {
    let mut game = game_with_cards(&["C061"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.grain = 2;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    resolve_after_bake_exchange(&mut game, true);

    let player = &game.public.players[0];
    assert_eq!(player.supply.grain, 0, "one grain baked, one exchanged");
    assert_eq!(player.supply.food, 4, "two food from each conversion");
    assert_eq!(player.bonus_points, 1);
}

#[test]
fn c061_declined_keeps_the_remaining_grain() {
    let mut game = game_with_cards(&["C061"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.grain = 2;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    resolve_after_bake_exchange(&mut game, false);

    let player = &game.public.players[0];
    assert_eq!(player.supply.grain, 1, "declining spends no extra grain");
    assert_eq!(player.supply.food, 2, "only the ordinary bake resolves");
    assert_eq!(player.bonus_points, 0);
}

#[test]
fn c061_no_grain_after_baking_offers_no_choice() {
    let mut game = game_with_cards(&["C061"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.food = 0;

    apply_completed(&mut game, bake());

    let player = &game.public.players[0];
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.food, 2);
    assert_eq!(player.bonus_points, 0);
    assert!(game.pending().is_none());
}

#[test]
fn a030_cannot_be_played_with_a_grain_field() {
    let mut game = game_with_card_in_hand("A030");
    game.public.players[0].farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let error = game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A030".to_owned(),
            },
        })
        .expect_err("A030 printed prerequisite is no grain field");
    assert!(
        error.contains("prerequisite"),
        "unexpected rejection: {error}"
    );
}

#[test]
fn a030_can_be_played_without_a_grain_field() {
    let mut game = game_with_card_in_hand("A030");
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A030".to_owned(),
        },
    })
    .expect("A030 is legal with no grain field");
    assert!(game.public.players[0]
        .played_cards
        .contains(&"A030".to_owned()));
}

#[test]
fn bakery_definitions_match_spec_costs_prerequisites_and_destinations() {
    let a030 = definition("A030");
    assert_eq!(a030.kind, CardKind::MinorImprovement);
    assert!(a030.cost.is_empty());
    assert_eq!(a030.points, 0);
    assert_eq!(a030.post_play, PostPlayDestination::PlayedArea);
    assert!(a030.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MaximumCropFields {
                crop: Crop::Grain,
                number: 0,
            }
        }
    )));

    let b067 = definition("B067");
    assert_eq!(b067.kind, CardKind::MinorImprovement);
    assert_eq!(b067.cost, vec![(Good::Wood, 1)]);
    assert_eq!(b067.points, 0);
    assert_eq!(b067.post_play, PostPlayDestination::PlayedArea);

    let c061 = definition("C061");
    assert_eq!(c061.kind, CardKind::MinorImprovement);
    assert_eq!(c061.cost, vec![(Good::Clay, 1)]);
    assert_eq!(c061.points, 0);
    assert_eq!(c061.post_play, PostPlayDestination::PlayedArea);

    let d066 = definition("D066");
    assert_eq!(d066.kind, CardKind::MinorImprovement);
    assert!(d066.cost.is_empty());
    assert_eq!(d066.points, 0);
    assert_eq!(d066.post_play, PostPlayDestination::PlayedArea);
}

#[test]
fn before_bake_resume_applies_b067_once_then_uses_d066_grain() {
    let mut game = game_with_cards(&["B067", "D066"]);
    give_fireplace(&mut game);
    prepare_two_own_accumulation_workers(&mut game);
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    resolve_before_bake_exchange(&mut game, true);

    let player = &game.public.players[0];
    assert_eq!(player.supply.clay, 0);
    assert_eq!(
        player.supply.grain, 2,
        "B067 grants 2 once, D066 adds 1, baking spends 1"
    );
    assert_eq!(player.supply.food, 2);
}

#[test]
fn after_bake_resume_offers_each_optional_card_once() {
    let mut game = game_with_cards(&["A030", "C061"]);
    give_fireplace(&mut game);
    game.public.players[0].supply.grain = 3;
    game.public.players[0].supply.food = 0;

    let transition = game.apply_with_decisions(bake()).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    assert!(matches!(
        &game.pending().unwrap().kind,
        PendingKind::AfterBakeBreadOptionalExchange { source_card, .. }
            if source_card == "A030"
    ));

    let transition = game
        .resolve_pending_and_resume(after_bake_resolution(true))
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    assert!(matches!(
        &game.pending().unwrap().kind,
        PendingKind::AfterBakeBreadOptionalExchange { source_card, .. }
            if source_card == "C061"
    ));

    let transition = game
        .resolve_pending_and_resume(after_bake_resolution(true))
        .unwrap();
    assert_eq!(transition, Transition::Completed);

    let player = &game.public.players[0];
    assert_eq!(player.supply.grain, 0, "one baked and two exchanged");
    assert_eq!(player.supply.food, 6, "three conversions produce 2 each");
    assert_eq!(player.bonus_points, 2);
    assert!(game.pending().is_none());
}
