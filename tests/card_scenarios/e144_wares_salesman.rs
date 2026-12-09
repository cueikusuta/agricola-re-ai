//! E144 セールスマン (Wares Salesman) integration scenarios.
//!
//! The qualifying-card table is cross-checked against PR #859 and the BGA
//! Wares Salesman card page. Tests drive the production play/build dispatchers
//! and the normal pending-resolution/replay path.

use super::harness::Scenario;
use agricola_re_ai::card_events::{
    dispatch_after_clay_construction, dispatch_play, dispatch_start_round,
};
use agricola_re_ai::card_zones::{play_from_hand, CardMoveCtx};
use agricola_re_ai::cards::{
    CardCounterWhen, CardDefinition, CardEffect, CardKind, FeedingExchangeOption,
    PostPlayDestination,
};
use agricola_re_ai::model::{Good, Improvement};
use agricola_re_ai::pending::{GainOption, PendingKind, PendingResolution, Transition};

fn definition(id: &str, kind: CardKind, effects: Vec<CardEffect>) -> CardDefinition {
    CardDefinition {
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects,
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

fn e144_definition() -> CardDefinition {
    definition(
        "E144",
        CardKind::Occupation,
        vec![CardEffect::AfterAnyPlayerCardPlayedGainWares],
    )
}

fn scenario(players: usize, extra: &[CardDefinition]) -> Scenario {
    let mut definitions = vec![e144_definition()];
    definitions.extend(extra.iter().cloned());
    Scenario::with_extra_cards(players, definitions)
}

/// Put the card in its owner's played area, then run the same production
/// dispatcher called by the worker-action engine. This helper is used because
/// the one-shot public `Game::apply` intentionally refuses unresolvable pauses.
fn play_and_dispatch(
    scenario: &mut Scenario,
    player: usize,
    card_id: &str,
    is_improvement_action: bool,
) -> Result<(), String> {
    let game = &mut scenario.game;
    let card_set = game.card_set.clone();
    let card = card_set
        .definition(card_id)
        .ok_or_else(|| format!("missing test card {card_id}"))?;
    if !card.cost.is_empty() {
        return Err(format!("dispatcher probe card {card_id} must be zero-cost"));
    }
    {
        let mut move_context = CardMoveCtx {
            cards: &mut game.cards,
            players: &mut game.public.players,
            improvement_market: &mut game.public.improvement_market,
        };
        play_from_hand(&mut move_context, player, card_id)?;
    }

    let round = game.public.round;
    let used_spaces = game.public.used.clone();
    dispatch_play(
        card_set.as_ref(),
        player,
        card_id,
        0,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.public.well_food_schedule,
        round,
        &used_spaces,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &game.card_use_limits,
        &mut game.pending,
        is_improvement_action,
    )
}

/// Direct dispatcher probes must emulate the engine's pause-commit stamping:
/// install the current state hash and reserve the following decision id.
fn stamp_pending(scenario: &mut Scenario) {
    let hash = scenario.game.state_hash();
    let id = {
        let pending = scenario
            .game
            .pending
            .as_mut()
            .expect("expected a pending decision");
        pending.state_hash_before = hash;
        pending.id
    };
    scenario.game.next_decision_id = scenario
        .game
        .next_decision_id
        .max(id.checked_add(1).expect("decision id overflow"));
}

fn chosen(good: Good) -> PendingResolution {
    PendingResolution::ChooseGain {
        chosen: GainOption { good, amount: 1 },
    }
}

#[test]
fn e144_plays_as_a_free_occupation() {
    let mut s = scenario(2, &[]);
    s.give_hand_card(0, "E144");

    s.play_occupation("E144")
        .expect("E144 has no cost or prerequisite");

    assert!(s.player(0).played_cards.iter().any(|id| id == "E144"));
    assert!(!s.hand(0).iter().any(|id| id == "E144"));
    assert!(s.game.pending.is_none());
}

#[test]
fn e144_self_play_of_single_material_converter_gains_material_and_reed() {
    let mut s = scenario(2, &[definition("E039", CardKind::MinorImprovement, vec![])]);
    s.place_played_card(0, "E144").give_hand_card(0, "E039");
    let clay_before = s.good(0, Good::Clay);
    let reed_before = s.good(0, Good::Reed);

    play_and_dispatch(&mut s, 0, "E039", true).expect("play dispatcher");

    assert!(
        s.game.pending.is_none(),
        "one eligible material needs no choice"
    );
    assert_eq!(s.good(0, Good::Clay), clay_before + 1);
    assert_eq!(s.good(0, Good::Reed), reed_before + 1);
}

#[test]
fn e144_nested_occupation_play_triggers_the_owner() {
    let nested_play = definition(
        "NESTED_PLAY",
        CardKind::MinorImprovement,
        vec![CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost: 1 }],
    );
    let mut s = scenario(
        2,
        &[
            nested_play,
            definition("A034", CardKind::Occupation, vec![]),
        ],
    );
    s.place_played_card(1, "E144")
        .give_hand_card(0, "NESTED_PLAY")
        .give_hand_card(0, "A034")
        .set_good(0, Good::Food, 1);

    // The production Moonshine-style resolver plays the ID-sorted first
    // occupation. Leave A034 as the only occupation in the actor's hand.
    let other_occupations = s.game.cards.hands[0]
        .iter()
        .filter(|id| {
            id.as_str() != "A034"
                && s.game
                    .card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .cloned()
        .collect::<Vec<_>>();
    for id in other_occupations {
        s.game.cards.hands[0].retain(|held| held != &id);
        s.game.cards.undealt.push(id);
    }
    let wood_before = s.good(1, Good::Wood);
    let reed_before = s.good(1, Good::Reed);

    play_and_dispatch(&mut s, 0, "NESTED_PLAY", true)
        .expect("outer play dispatches its nested occupation play");

    assert!(s.player(0).played_cards.iter().any(|id| id == "A034"));
    assert!(s.game.pending.is_none());
    assert_eq!(s.good(1, Good::Wood), wood_before + 1);
    assert_eq!(s.good(1, Good::Reed), reed_before + 1);
}

#[test]
fn e144_other_player_multi_material_converter_queues_owner_choice() {
    let mut s = scenario(2, &[definition("B053", CardKind::MinorImprovement, vec![])]);
    s.place_played_card(0, "E144").give_hand_card(1, "B053");
    let wood_before = s.good(0, Good::Wood);
    let stone_before = s.good(0, Good::Stone);
    let reed_before = s.good(0, Good::Reed);

    play_and_dispatch(&mut s, 1, "B053", true).expect("play dispatcher");

    let pending = s.game.pending.as_ref().expect("E144 choice should pause");
    assert_eq!(pending.player, 0, "the E144 owner makes the choice");
    assert!(matches!(&pending.kind, PendingKind::ChooseGain { .. }));
    assert_eq!(
        pending
            .context
            .get("e144_wares_salesman")
            .and_then(|v| v.as_bool()),
        Some(true)
    );
    match &pending.kind {
        PendingKind::ChooseGain { options, .. } => assert_eq!(
            options,
            &vec![
                GainOption {
                    good: Good::Wood,
                    amount: 1,
                },
                GainOption {
                    good: Good::Stone,
                    amount: 1,
                },
            ]
        ),
        other => panic!("expected ChooseGain, got {other:?}"),
    }
    assert_eq!(s.good(0, Good::Wood), wood_before);
    assert_eq!(s.good(0, Good::Stone), stone_before);
    assert_eq!(s.good(0, Good::Reed), reed_before);

    stamp_pending(&mut s);
    assert_eq!(
        s.game
            .resolve_pending_and_resume(chosen(Good::Stone))
            .expect("resolve E144 choice"),
        Transition::Completed
    );
    assert_eq!(s.good(0, Good::Wood), wood_before);
    assert_eq!(s.good(0, Good::Stone), stone_before + 1);
    assert_eq!(s.good(0, Good::Reed), reed_before + 1);
}

#[test]
fn e144_conditional_converter_is_eligible_without_its_condition_holding() {
    let mut s = scenario(2, &[definition("E054", CardKind::MinorImprovement, vec![])]);
    s.place_played_card(0, "E144").give_hand_card(1, "E054");

    play_and_dispatch(&mut s, 1, "E054", true).expect("play dispatcher");

    let pending = s.game.pending.as_ref().expect("multi-material choice");
    assert_eq!(pending.player, 0);
    match &pending.kind {
        PendingKind::ChooseGain { options, .. } => assert_eq!(
            options.iter().map(|option| option.good).collect::<Vec<_>>(),
            vec![Good::Wood, Good::Clay, Good::Reed, Good::Stone]
        ),
        other => panic!("expected ChooseGain, got {other:?}"),
    }
}

#[test]
fn e144_mixed_food_and_point_converter_still_triggers() {
    let mut s = scenario(2, &[definition("E153", CardKind::Occupation, vec![])]);
    s.place_played_card(0, "E144").give_hand_card(1, "E153");
    let stone_before = s.good(0, Good::Stone);
    let reed_before = s.good(0, Good::Reed);

    play_and_dispatch(&mut s, 1, "E153", false).expect("play dispatcher");

    assert!(s.game.pending.is_none());
    assert_eq!(s.good(0, Good::Stone), stone_before + 1);
    assert_eq!(s.good(0, Good::Reed), reed_before + 1);
}

#[test]
fn e144_building_basketry_triggers_every_owner() {
    let mut s = scenario(2, &[]);
    s.place_played_card(0, "E144");
    let previous = s.player(1).clone();
    let reed_before = s.good(0, Good::Reed);
    s.add_major(1, Improvement::Basketry);
    let game = &mut s.game;
    let used_spaces = game.public.used.clone();

    let transition = dispatch_after_clay_construction(
        game.card_set.as_ref(),
        1,
        &previous,
        Some(Improvement::Basketry),
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.public.well_food_schedule,
        game.public.round,
        &used_spaces,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
    )
    .expect("major improvement dispatcher");

    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        s.good(0, Good::Reed),
        reed_before + 2,
        "Basketry's eligible reed plus E144's reed bonus"
    );
}

#[test]
fn e144_sees_major_improvement_built_by_round_start_card_effect() {
    let e027 = definition(
        "E027",
        CardKind::MinorImprovement,
        vec![CardEffect::AddGoodsToCard {
            when: CardCounterWhen::RoundStart,
            good: Good::Food,
            amount: 1,
            from_supply: false,
            point_per_unit_capped_by_rooms: false,
        }],
    );
    let mut s = scenario(2, &[e027]);
    s.place_played_card(0, "E144").place_played_card(1, "E027");
    s.game.public.players[1].card_goods_on_card.insert(
        "E027".to_owned(),
        std::collections::BTreeMap::from([(Good::Food, 6)]),
    );
    let basketry_index = s
        .game
        .public
        .improvement_market
        .iter()
        .position(|improvement| *improvement == Improvement::Basketry)
        .expect("Basketry remains in the improvement market");
    s.game.public.improvement_market.swap(0, basketry_index);
    let reed_before = s.good(0, Good::Reed);

    let game = &mut s.game;
    let used_spaces = game.public.used.clone();
    let accumulations = game.public.accumulations.clone();
    let revealed = game.public.revealed.clone();
    let round = game.public.round;
    let start_player = game.public.start_player;
    let transition = dispatch_start_round(
        game.card_set.as_ref(),
        &mut game.public.players,
        &mut game.cards,
        &mut game.public.improvement_market,
        &mut game.public.well_food_schedule,
        round,
        &used_spaces,
        &accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        &revealed,
        start_player,
    )
    .expect("round-start card effects dispatch");

    assert_eq!(transition, Transition::Completed);
    assert!(s.player(1).improvements.contains(&Improvement::Basketry));
    assert_eq!(s.good(0, Good::Reed), reed_before + 2);
}

#[test]
fn e144_c054_fence_payment_approximation_does_not_trigger() {
    let c054 = definition(
        "C054",
        CardKind::MinorImprovement,
        vec![CardEffect::HarvestFeedingOptionalExchange {
            options: vec![FeedingExchangeOption {
                // The production card text pays a fence, not wood. This legacy
                // model approximation intentionally resembles a wood exchange
                // so the E144 printed-text exclusion is exercised.
                give: vec![(Good::Grain, 1), (Good::Wood, 1)],
                take_field_grain: false,
                receive_food: 5,
                receive_points: 0,
                receive_animal: false,
            }],
        }],
    );
    let mut s = scenario(2, &[c054]);
    s.place_played_card(0, "E144").give_hand_card(1, "C054");
    let before = s.player(0).supply.clone();

    play_and_dispatch(&mut s, 1, "C054", true).expect("play dispatcher");

    assert!(s.game.pending.is_none());
    assert_eq!(s.player(0).supply, before);
}

#[test]
fn e144_multiple_owners_resolve_and_replay_each_queued_choice() {
    let mut s = scenario(
        3,
        &[
            definition("B053", CardKind::MinorImprovement, vec![]),
            definition(
                "E144-copy",
                CardKind::Occupation,
                vec![CardEffect::AfterAnyPlayerCardPlayedGainWares],
            ),
        ],
    );
    // Card zones contain unique physical card ids; give the second owner a
    // distinct definition with the same trigger instead of moving E144 itself.
    s.place_played_card(0, "E144")
        .place_played_card(1, "E144-copy")
        .give_hand_card(2, "B053");
    let p0_wood = s.good(0, Good::Wood);
    let p0_reed = s.good(0, Good::Reed);
    let p1_stone = s.good(1, Good::Stone);
    let p1_reed = s.good(1, Good::Reed);

    play_and_dispatch(&mut s, 2, "B053", true).expect("play dispatcher");
    let deferred_count = s
        .game
        .pending
        .as_ref()
        .and_then(|pending| pending.context.get("deferred_decisions"))
        .and_then(serde_json::Value::as_array)
        .map(|queue| queue.len());
    assert_eq!(deferred_count, Some(1), "second owner must be queued");
    stamp_pending(&mut s);
    let mut replay = s.game.clone();

    let first_transition = s
        .game
        .resolve_pending_and_resume(chosen(Good::Wood))
        .expect("resolve first owner's choice");
    let first_event = s.game.log.events.last().expect("resolution event").clone();
    replay
        .apply_recorded(&first_event)
        .expect("first queued choice replays");
    assert_eq!(replay.state_hash(), s.game.state_hash());
    assert_eq!(replay.pending, s.game.pending);
    assert_eq!(replay.integrity_hash(), s.game.integrity_hash());
    let next = match first_transition {
        Transition::Paused(pending) => pending,
        other => panic!("second owner's choice should remain queued, got {other:?}"),
    };
    assert_eq!(next.player, 1);

    let second_transition = s
        .game
        .resolve_pending_and_resume(chosen(Good::Stone))
        .expect("resolve second owner's choice");
    let second_event = s.game.log.events.last().expect("resolution event").clone();
    replay
        .apply_recorded(&second_event)
        .expect("second queued choice replays");
    assert_eq!(second_transition, Transition::Completed);
    assert_eq!(replay.state_hash(), s.game.state_hash());
    assert_eq!(replay.pending, s.game.pending);
    assert_eq!(replay.integrity_hash(), s.game.integrity_hash());
    assert_eq!(s.good(0, Good::Wood), p0_wood + 1);
    assert_eq!(s.good(0, Good::Reed), p0_reed + 1);
    assert_eq!(s.good(1, Good::Stone), p1_stone + 1);
    assert_eq!(s.good(1, Good::Reed), p1_reed + 1);
}
