//! E005 夜の戦利品 (Night Loot): take 2 different building resources from
//! accumulation spaces, pay 2 food, and pass left. Invalid selections fail
//! closed without mutating the state.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use agricola_re_ai::pass_left_special_ops::{
    apply_e005_night_loot_auto, apply_e005_night_loot_selected,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use std::collections::BTreeMap;

const CARD: &str = "E005";
const B131: &str = "B131";

fn minor(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    }
}

fn game_with_e005() -> Game {
    let set = card_set_for_game(2, true);
    (0..512)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                ..Config::default()
            };
            let dealt = Game::with_cards(config.clone(), set.clone()).unwrap();
            dealt.cards.hands[0].iter().any(|id| id == CARD).then(|| {
                Game::with_cards_and_hands_with_start_player(
                    config,
                    set.clone(),
                    dealt.cards.hands,
                    0,
                )
                .unwrap()
            })
        })
        .expect("E005 must appear in an ordinary dealt hand for seat 0")
}

fn assert_passed_left(game: &Game, owner: usize) {
    let recipient = (owner + 1) % game.config.players;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        assert_eq!(
            hand.iter().any(|id| id == CARD),
            seat == recipient,
            "E005 must pass to the left neighbour at seat {recipient}"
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

fn real_three_player_card(id: &str) -> CardDefinition {
    card_set_for_game(3, true)
        .definitions
        .iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("{id} must exist in the three-player pool"))
        .clone()
}

fn b131_e005_filler(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("E005_B131_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: match kind {
            CardKind::Occupation => vec![],
            CardKind::MinorImprovement => vec![(Good::Food, 20)],
            CardKind::MultiType => vec![],
        },
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn b131_e005_three_player_game() -> Game {
    let mut definitions = vec![real_three_player_card(B131), real_three_player_card(CARD)];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..20 {
            definitions.push(b131_e005_filler(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(3)
        .expect("the B131 and E005 three-player set must be valid");
    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| b131_e005_filler(CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| b131_e005_filler(CardKind::MinorImprovement, index).id)
            .collect()
    };
    let mut seat0 = vec![B131.to_string()];
    seat0.extend(occupations(0..6));
    seat0.push(CARD.to_string());
    seat0.extend(minors(0..6));
    let seat1: Vec<String> = occupations(6..13).into_iter().chain(minors(6..13)).collect();
    let seat2: Vec<String> = occupations(13..20).into_iter().chain(minors(13..20)).collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 11,
            additional_action_space_enabled: false,
        },
        set,
        vec![seat0, seat1, seat2],
        0,
    )
    .expect("the three-player B131 and E005 game must set up")
}

fn reach_b131_pending_after_forest(game: &mut Game) {
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: B131.to_string(),
            },
        })
        .expect("B131 must be playable at Lessons");
    assert!(
        matches!(transition, Transition::Completed),
        "playing B131 itself raises no decision: {transition:?}"
    );
    for space in [Space::Fishing, Space::DayLaborer] {
        let transition = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|err| panic!("filler {space:?} failed: {err}"));
        assert!(
            matches!(transition, Transition::Completed),
            "filler {space:?} raises no decision: {transition:?}"
        );
    }
    assert_eq!(game.public.active_player, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest must be legal on seat 0's second turn");
    assert!(
        matches!(transition, Transition::Paused(_)),
        "B131 must pause after Forest: {transition:?}"
    );
    let pending = game.pending().expect("B131 pending decision");
    assert_eq!(pending.player, 0);
    assert!(matches!(
        &pending.kind,
        PendingKind::GrantedAction {
            source_card,
            action: agricola_re_ai::turn_flow_ops::GrantedActionKind::PlayMinorImprovement,
            trigger_space: Space::Forest,
            optional: true,
        } if source_card == B131
    ));
}

fn distinct_types(accumulations: &BTreeMap<Space, u32>) -> usize {
    let mut seen = std::collections::BTreeSet::new();
    for (&space, &stock) in accumulations {
        if stock >= 1 {
            if let Some((good, _)) = space.accumulation_for(2) {
                if matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone) {
                    seen.insert(good);
                }
            }
        }
    }
    seen.len()
}

#[test]
fn e005_owner_chooses_two_types_when_three_or_more_are_available() {
    let mut game = game_with_e005();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(game.available_spaces().contains(&Space::MeetingPlace));
    let before = game.public.players[0].supply.clone();
    assert!(before.food >= 2);
    let before_acc = game.public.accumulations.clone();
    assert!(
        distinct_types(&before_acc) >= 3,
        "the 2-player opening board must offer 3+ building resource types: {before_acc:?}"
    );
    let offered =
        agricola_re_ai::on_play_real_actions::e005_available_goods(&before_acc, 2);
    assert!(offered.len() >= 3);

    // The historical fixed priority would take offered[0] + offered[1];
    // choose the LAST two instead so the owner's answer overrides it.
    let chosen = vec![offered[offered.len() - 2], offered[offered.len() - 1]];
    assert_ne!(chosen, vec![offered[0], offered[1]]);

    let Transition::Paused(pending) = game.apply_with_decisions(minor(CARD)).unwrap() else {
        panic!("E005 must pause for the owner's resource choice when 3+ types exist");
    };
    assert_eq!(pending.player, 0);
    assert_eq!(
        pending.kind,
        PendingKind::NightLoot {
            source_card: CARD.into(),
            available_goods: offered.clone(),
            count: 2,
            trigger_space: Space::MeetingPlace,
        }
    );
    assert_eq!(game.public.players[0].supply.food, before.food - 2);
    assert_eq!(game.public.accumulations, before_acc);
    assert!(game.cards.hands.iter().flatten().all(|id| id != CARD));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    let pending_save = game.save_json().unwrap();
    let restored = Game::load_json(&pending_save).unwrap();
    assert_eq!(restored.pending(), game.pending());
    assert_eq!(restored.state_hash(), game.state_hash());

    // Invalid answers stay atomic: same type, count mismatch, non-building,
    // and a resource that is not offered/stocked.
    let missing = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
        .into_iter()
        .find(|good| !offered.contains(good))
        .expect("one of the four building resources is not offered");
    for goods in [
        vec![chosen[0], chosen[0]],
        vec![chosen[0]],
        vec![chosen[0], chosen[1], offered[0]],
        vec![Good::Food, chosen[0]],
        vec![chosen[0], missing],
        vec![missing, chosen[1]],
    ] {
        let mut branch = Game::load_json(&pending_save).unwrap();
        assert!(branch
            .resolve_pending_and_resume(PendingResolution::NightLoot { goods })
            .is_err());
        assert_eq!(branch.save_json().unwrap(), pending_save);
    }

    let transition = game
        .resolve_pending_and_resume(PendingResolution::NightLoot {
            goods: chosen.clone(),
        })
        .unwrap();
    assert!(matches!(transition, Transition::Completed));
    let after = game.public.players[0].supply.clone();
    assert_eq!(after.food, before.food - 2, "E005 costs 2 food");
    let mut gained = 0u32;
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        let delta = after.get(good) - before.get(good);
        let wanted = u32::from(chosen.contains(&good));
        assert_eq!(delta, wanted, "{good:?} delta must follow the owner's choice");
        gained += delta;
    }
    assert_eq!(gained, 2, "exactly two distinct building resources gained");
    assert_eq!(after.grain, before.grain);
    assert_eq!(after.vegetable, before.vegetable);
    for (space, stock) in &before_acc {
        let after_stock = game.public.accumulations.get(space).copied().unwrap_or(0);
        let touched = space
            .accumulation_for(2)
            .is_some_and(|(space_good, _)| chosen.contains(&space_good));
        if touched {
            assert_eq!(
                after_stock,
                stock.saturating_sub(1),
                "{space:?} decremented for the chosen type"
            );
        } else {
            assert_eq!(after_stock, *stock, "{space:?} untouched");
        }
    }
    assert_passed_left(&game, 0);
    assert_replays(&game);
}

#[test]
fn e005_exactly_two_types_resolves_without_pause() {
    let mut game = game_with_e005();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::ClayPit, 1);
    let before = game.public.players[0].supply.clone();
    let transition = game.apply_with_decisions(minor(CARD)).unwrap();
    assert!(
        matches!(transition, Transition::Completed),
        "with exactly two types the single legal pair resolves without a choice"
    );
    let after = game.public.players[0].supply.clone();
    assert_eq!(after.food, before.food - 2);
    assert_eq!(after.wood, before.wood + 1);
    assert_eq!(after.clay, before.clay + 1);
    assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&2));
    assert!(!game.public.accumulations.contains_key(&Space::ClayPit));
    assert_passed_left(&game, 0);
    // This synthetic board mutates accumulations after setup, so replay from
    // the recorded setup is covered by the real-board tests instead.
}

#[test]
fn e005_headless_apply_uses_deterministic_default_and_passes_left() {
    let mut game = game_with_e005();
    let before = game.public.players[0].supply.clone();
    let before_acc = game.public.accumulations.clone();
    let offered =
        agricola_re_ai::on_play_real_actions::e005_available_goods(&before_acc, 2);
    let expected = [offered[0], offered[1]];
    game.apply(minor(CARD)).unwrap();
    let after = game.public.players[0].supply.clone();
    assert_eq!(after.food, before.food - 2);
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            after.get(good) - before.get(good),
            u32::from(expected.contains(&good))
        );
    }
    assert_passed_left(&game, 0);
    assert_replays(&game);
}

#[test]
fn e005_rejects_play_without_two_distinct_types_or_enough_food() {
    // Fewer than two distinct building resource types.
    let mut game = game_with_e005();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.players[0].supply.food = 5;
    let before = game.save_json().unwrap();
    assert!(game.apply_with_decisions(minor(CARD)).is_err());
    assert_eq!(game.save_json().unwrap(), before);

    // Insufficient food (cost 2, only 1 available).
    let mut game = game_with_e005();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::ClayPit, 1);
    game.public.players[0].supply.food = 1;
    let before = game.save_json().unwrap();
    assert!(game.apply_with_decisions(minor(CARD)).is_err());
    assert_eq!(game.save_json().unwrap(), before);
}

#[test]
fn e005_b131_grant_owner_chooses_two_types_and_passes_left() {
    let mut game = b131_e005_three_player_game();
    reach_b131_pending_after_forest(&mut game);
    let before = game.public.players[0].supply.clone();
    assert!(before.food >= 2, "seat 0 must afford E005's 2 food");
    let before_acc = game.public.accumulations.clone();
    let offered =
        agricola_re_ai::on_play_real_actions::e005_available_goods(&before_acc, 3);
    assert!(
        offered.len() >= 3,
        "the three-player board after Forest must keep 3+ building types: {offered:?}"
    );
    let chosen = vec![offered[offered.len() - 2], offered[offered.len() - 1]];
    assert_ne!(chosen, vec![offered[0], offered[1]]);

    let transition = game
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::PlayMinor {
                card_id: CARD.to_string(),
            }),
        })
        .expect("B131 must accept the E005 granted play");
    let Transition::Paused(child) = transition else {
        panic!("E005 through B131 must pause for the owner's choice: {transition:?}");
    };
    assert_eq!(child.player, 0);
    assert_eq!(
        child.kind,
        PendingKind::NightLoot {
            source_card: CARD.into(),
            available_goods: offered.clone(),
            count: 2,
            trigger_space: Space::Forest,
        }
    );
    assert_eq!(game.public.players[0].supply.food, before.food - 2);
    assert_eq!(game.public.accumulations, before_acc);
    assert!(game.cards.hands.iter().flatten().all(|id| id != CARD));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == B131));
    let pending_save = game.save_json().unwrap();
    let restored = Game::load_json(&pending_save).unwrap();
    assert_eq!(restored.pending(), game.pending());
    assert_eq!(restored.state_hash(), game.state_hash());
    for goods in [
        vec![chosen[0], chosen[0]],
        vec![chosen[0]],
        vec![Good::Food, chosen[0]],
    ] {
        let mut branch = Game::load_json(&pending_save).unwrap();
        assert!(branch
            .resolve_pending_and_resume(PendingResolution::NightLoot { goods })
            .is_err());
        assert_eq!(branch.save_json().unwrap(), pending_save);
    }

    let transition = game
        .resolve_pending_and_resume(PendingResolution::NightLoot {
            goods: chosen.clone(),
        })
        .unwrap();
    assert!(matches!(transition, Transition::Completed));
    let after = game.public.players[0].supply.clone();
    assert_eq!(after.food, before.food - 2);
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            after.get(good) - before.get(good),
            u32::from(chosen.contains(&good)),
            "{good:?} delta must follow the owner's B131 E005 choice"
        );
    }
    assert_eq!(
        game.public.accumulations.iter().map(|(_, stock)| *stock).sum::<u32>(),
        before_acc.values().sum::<u32>() - 2,
        "E005 removes one resource for each chosen type"
    );
    assert_passed_left(&game, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == B131));
    assert!(game.public.used.contains(&Space::Forest));
    assert_eq!(game.public.workers_placed[0], 2);
    assert_eq!(game.public.active_player, 1);
    game.validate().unwrap();
    assert_replays(&game);
}

#[test]
fn e005_b131_grant_exactly_two_types_resolves_without_pause() {
    let mut game = b131_e005_three_player_game();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::ClayPit, 1);
    game.public.accumulations.insert(Space::ReedBank, 2);
    reach_b131_pending_after_forest(&mut game);
    let offered =
        agricola_re_ai::on_play_real_actions::e005_available_goods(&game.public.accumulations, 3);
    assert_eq!(
        offered,
        vec![Good::Reed, Good::Clay],
        "exactly two building types remain after Forest"
    );
    let before = game.public.players[0].supply.clone();
    let transition = game
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::PlayMinor {
                card_id: CARD.to_string(),
            }),
        })
        .expect("B131 E005 with exactly two types must resolve");
    assert!(
        matches!(transition, Transition::Completed),
        "exactly two types resolve without a choice: {transition:?}"
    );
    let after = game.public.players[0].supply.clone();
    assert_eq!(after.food, before.food - 2);
    assert_eq!(after.wood, before.wood);
    assert_eq!(after.clay, before.clay + 1);
    assert_eq!(after.reed, before.reed + 1);
    assert_eq!(after.stone, before.stone);
    assert_eq!(game.public.accumulations.get(&Space::Forest), None);
    assert_eq!(game.public.accumulations.get(&Space::ClayPit), None);
    assert_eq!(game.public.accumulations.get(&Space::ReedBank), Some(&1));
    assert_passed_left(&game, 0);
    assert!(game.public.used.contains(&Space::Forest));
    assert_eq!(game.public.workers_placed[0], 2);
    game.validate().unwrap();
}

#[test]
fn e005_b131_grant_rejects_fewer_than_two_types_atomically() {
    let mut game = b131_e005_three_player_game();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::ClayPit, 1);
    reach_b131_pending_after_forest(&mut game);
    assert_eq!(
        agricola_re_ai::on_play_real_actions::e005_available_goods(&game.public.accumulations, 3),
        vec![Good::Clay],
        "only one building type remains after Forest"
    );
    let before = game.save_json().unwrap();
    assert!(game
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::PlayMinor {
                card_id: CARD.to_string(),
            }),
        })
        .is_err());
    assert_eq!(game.save_json().unwrap(), before);
    assert!(matches!(
        &game.pending().unwrap().kind,
        PendingKind::GrantedAction { .. }
    ));
    let transition = game
        .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
        .expect("declining B131 must still complete the Forest action");
    assert!(matches!(transition, Transition::Completed));
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .all(|id| id != CARD));
    game.validate().unwrap();
}

#[test]
fn e005_rejects_non_owner_or_inactive_owner_answer() {
    let mut game = game_with_e005();
    let Transition::Paused(_) = game.apply_with_decisions(minor(CARD)).unwrap() else {
        panic!("E005 must pause for the owner's choice");
    };
    let offered = agricola_re_ai::on_play_real_actions::e005_available_goods(
        &game.public.accumulations,
        2,
    );
    let chosen = vec![offered[0], offered[1]];
    let paused_save = game.save_json().unwrap();

    let mut foreign = Game::load_json(&paused_save).unwrap();
    foreign.pending_mut().unwrap().player = 1;
    let foreign_save = foreign.save_json().unwrap();
    assert!(foreign
        .resolve_pending_and_resume(PendingResolution::NightLoot {
            goods: chosen.clone(),
        })
        .is_err());
    assert_eq!(foreign.save_json().unwrap(), foreign_save);
    assert_eq!(foreign.pending().unwrap().player, 1);

    let mut inactive = Game::load_json(&paused_save).unwrap();
    inactive.public.active_player = 1;
    let inactive_save = inactive.save_json().unwrap();
    assert!(inactive
        .resolve_pending_and_resume(PendingResolution::NightLoot { goods: chosen })
        .is_err());
    assert_eq!(inactive.save_json().unwrap(), inactive_save);
}

#[test]
fn e005_explicit_selection_rejects_same_type_missing_stock_and_non_building() {
    let mut player = Player::new(0, 0);
    let mut acc = BTreeMap::from([
        (Space::Forest, 3u32),
        (Space::ClayPit, 1u32),
        (Space::ReedBank, 0u32),
    ]);
    let before_acc = acc.clone();

    // Same resource twice.
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Wood], 2)
            .is_err()
    );
    // Non-building resource.
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Food], 2)
            .is_err()
    );
    // Wrong count.
    assert!(apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood], 2).is_err());
    assert!(apply_e005_night_loot_selected(
        &mut player,
        &mut acc,
        2,
        &[Good::Wood, Good::Clay, Good::Reed],
        2
    )
    .is_err());
    // Resource with no stock on accumulation spaces.
    assert!(apply_e005_night_loot_selected(
        &mut player,
        &mut acc,
        2,
        &[Good::Wood, Good::Stone],
        2
    )
    .is_err());
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Reed], 2)
            .is_err()
    );
    assert_eq!(acc, before_acc, "rejected selections must not mutate");
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.supply.clay, 0);
    assert_eq!(player.supply.reed, 0);

    // Auto-selection also fails closed when fewer than two types have stock.
    let mut low_acc = BTreeMap::from([(Space::Forest, 3u32), (Space::ReedBank, 0u32)]);
    let before_low = low_acc.clone();
    assert!(apply_e005_night_loot_auto(&mut player, &mut low_acc, 2, 2).is_err());
    assert_eq!(low_acc, before_low);
    assert_eq!(player.supply.wood, 0);

    // Valid explicit selection takes 1 each from the stocked spaces.
    let taken =
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Clay], 2)
            .unwrap();
    assert_eq!(taken.len(), 2);
    assert_eq!(player.supply.wood, 1);
    assert_eq!(player.supply.clay, 1);
    assert_eq!(acc[&Space::Forest], 2);
    assert_eq!(acc[&Space::ClayPit], 0);
    assert_eq!(acc[&Space::ReedBank], 0);
}
