// D102 厩の見本作り (Sample Stable Maker) - per-card definition (Issue #3340).
// Plain line comments only: this file is pulled in via include! inside a generated mod block.
// Printed text (ledger card_text, the authoritative source): at returning-home start, MAY return 1 built stable
// to supply for 1 wood, 1 grain, 1 food and a Minor Improvement action.
// Cost none, 0 points, occupation, played area, eligible 2/3/4.
// Mechanism: ReturningHomeReturnStableForMinorAction scheduled at RoundEnd into a Choice (one option per empty
// stable); accepting returns the stable (ExtraHomeAction::ReturnStable), grants goods, then opens a minor-only
// MajorOrMinorImprovementAction child (source D102, declinable) under the same continuation. No payable minor =
// no pause (A095 precedent). Headless declines (A029/D107 precedent). Spec stays needs_resolution: play-cost
// conflict, exact timing vs RoundEnd, animal-held stables, minor timing remain unresolved there.
// build.rs auto-collects this file; registration joins 2-4 player sets.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D102.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D102".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::ReturningHomeReturnStableForMinorAction { wood: 1, grain: 1, food: 1 }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, card_set_for_game, play, verified_band_a_cards, verified_basic_card_set, CardDefinition, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Player, Space};
    use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};
    use crate::returning_home::{is_d102_return_stable_offer, is_returning_home_choice_offer, scheduled_round_end_effects, ExtraHomeAction, ReturningHomeOp, ReturningHomeResolution, ReturningHomeStage};
    use std::collections::BTreeMap;
    const CARD: &str = "D102";
    const FIXTURE_MINOR: &str = "TEST_D102_MINOR";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/D102.json"));
    const TESTS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/D102.json"));

    fn fixture_minor_definition() -> CardDefinition {
        CardDefinition { use_limit: None, id: FIXTURE_MINOR.to_owned(), kind: CardKind::MinorImprovement, cost: vec![], points: 0, effects: vec![], post_play: PostPlayDestination::PlayedArea }
    }
    #[test]
    fn d102_real_stable_return_notifies_grain_receipt_before_minor_child() {
        let set = card_set_for_game(4, true);
        let featured = ["C120", CARD, "B021", "B008"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 { 2 } else { 0 };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 156,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let occupation = |id: &str| Detail::PlayOccupation {
            card_id: id.into(),
        };
        for round in 1..=3 {
            assert_eq!(game.public.round, round);
            match round {
                1 => work(&mut game, 0, Space::Lessons, occupation("C120")),
                2 => work(&mut game, 0, Space::Lessons, occupation(CARD)),
                _ => work(&mut game, 0, Space::Forest, Detail::None),
            }
            for (seat, space) in [Space::ClayPit, Space::ReedBank, Space::Fishing]
                .into_iter()
                .enumerate()
            {
                work(&mut game, seat + 1, space, Detail::None);
            }
            match round {
                1 => work(&mut game, 0, Space::Forest, Detail::None),
                2 => work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B021".into(),
                    },
                ),
                _ => work(
                    &mut game,
                    0,
                    Space::FarmExpansion,
                    Detail::Build {
                        rooms: vec![],
                        stables: vec![1],
                    },
                ),
            }
            work(&mut game, 1, Space::DayLaborer, Detail::None);
            work(&mut game, 2, Space::GrainSeeds, Detail::None);
            if round < 3 {
                work(&mut game, 3, Space::Grove, Detail::None);
            }
        }
        let step = game
            .apply_with_decisions(Action {
                space: Space::Grove,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        assert!(is_d102_return_stable_offer(game.pending().unwrap()));
        let reserve = |g: &Game, card: &str, good| {
            g.public.card_accumulations[&0]
                .get(card)
                .and_then(|goods| goods.get(&good))
                .copied()
                .unwrap_or(0)
        };
        assert_eq!(reserve(&game, "C120", Good::Clay), 8);
        assert_eq!(reserve(&game, "B021", Good::Food), 4);
        let before = game.public.players[0].supply.clone();
        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::Decline))
            .unwrap();
        assert_eq!(reserve(&declined, "C120", Good::Clay), 8);
        assert_eq!(reserve(&declined, "B021", Good::Food), 4);
        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::ChooseOption {
                index: 0,
            }))
            .unwrap();
        assert!(matches!(step, Transition::Paused(_)));
        assert!(crate::returning_home::is_d102_minor_child(game.pending().unwrap()));
        assert!(!game.public.players[0].farm[1].stable);
        let supply = &game.public.players[0].supply;
        assert_eq!(supply.wood, before.wood + 1);
        assert_eq!(supply.grain, before.grain + 1);
        assert_eq!(supply.clay, before.clay + 1);
        assert_eq!(supply.food, before.food + 2);
        assert_eq!(reserve(&game, "C120", Good::Clay), 7);
        assert_eq!(reserve(&game, "B021", Good::Food), 3);
        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: None,
        })
        .unwrap();
        assert_eq!(game.public.round, 4);
        assert_eq!(reserve(&game, "C120", Good::Clay), 7);
        assert_eq!(reserve(&game, "B021", Good::Food), 3);
        assert_eq!(declined.public.round, 4);
        for branch in [&game, &declined] {
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

    #[test]
    fn d102_definition_matches_the_printed_card() {
        let d = card_definition();
        assert_eq!(d.id, "D102"); assert_eq!(d.kind, CardKind::Occupation);
        assert!(d.cost.is_empty()); assert_eq!(d.points, 0); assert!(d.use_limit.is_none());
        assert_eq!(d.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(d.effects, vec![CardEffect::ReturningHomeReturnStableForMinorAction { wood: 1, grain: 1, food: 1 }]);
    }
    #[test]
    fn d102_spec_and_contract_describe_the_return_stable_choice() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D102 spec");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "厩の見本作り");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "returning_home_phase");
        assert_eq!(spec["effects"][0]["optional"], true);
        assert_eq!(spec["review"]["status"], "needs_resolution");
        assert_eq!(spec["review"]["unresolved_fields"].as_array().expect("unresolved").len(), 4);
        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D102 tests");
        let contract: Vec<&str> = tests["cases"].as_array().expect("cases").iter().map(|c| c["id"].as_str().expect("id")).collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"].as_array().expect("ids").iter().map(|v| v.as_str().expect("id")).collect();
        assert_eq!(contract, spec_ids);
        assert_eq!(contract, vec!["D102-home-phase-return-stable-gain-resources", "D102-home-phase-no-stable", "D102-home-phase-stable-with-animals"]);
        assert_eq!(tests["cases"][0]["expected"]["stables_delta"], -1);
        assert_eq!(tests["cases"][0]["expected"]["wood_gained"], 1);
        assert_eq!(tests["cases"][0]["expected"]["minor_improvement_action_granted"], 1);
    }
    #[test]
    fn d102_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == "D102").count(), 1);
        assert_eq!(verified_band_a_cards().iter().filter(|c| c.id == "D102").count(), 1);
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(CARD).expect("D102 in pool");
            assert_eq!(card.kind, CardKind::Occupation); assert!(card.cost.is_empty());
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            assert_eq!(card.effects, card_definition().effects);
        }
    }
    #[test]
    fn d102_plays_for_free_and_stays_in_front_of_the_owner() {
        let set = crate::cards::CardSet { definitions: vec![card_definition()] };
        let mut player = Player::new(0, 0); let mut hand = vec![CARD.to_string()];
        play(&set, &mut hand, &mut player, CARD, CardKind::Occupation, 1, 0).expect("free play");
        assert!(hand.is_empty()); assert!(player.played_cards.contains(&CARD.to_string()));
    }

    fn game_with_d102(empty_stables: usize, animal_stables: usize) -> Game {
        let mut set = verified_basic_card_set(2).expect("base set");
        set.definitions.push(card_definition()); set.definitions.push(fixture_minor_definition());
        let config = Config { players: 2, seed: 102, additional_action_space_enabled: false };
        let mut game = Game::with_cards(config, set).expect("setup");
        for hand in game.cards.hands.iter_mut() { hand.retain(|id| id != "D102" && id != FIXTURE_MINOR); }
        game.cards.undealt.retain(|id| id != "D102" && id != FIXTURE_MINOR);
        game.public.players[0].played_cards.push("D102".to_owned());
        game.cards.hands[0].push(FIXTURE_MINOR.to_owned());
        let farm = &mut game.public.players[0].farm;
        let mut placed = 0usize;
        for cell in farm.iter_mut() {
            if placed >= empty_stables + animal_stables { break; }
            if !matches!(cell.tile, crate::model::Tile::Empty) { continue; }
            cell.stable = true;
            if placed >= empty_stables { cell.stable_animal = Some(Animal::Sheep); }
            placed += 1;
        }
        assert_eq!(placed, empty_stables + animal_stables, "enough empty cells for the fixture stables");
        game.public.active_player = 0; game
    }
    fn empty_stable_cells(game: &Game) -> Vec<usize> {
        game.public.players[0].farm.iter().enumerate().filter(|(_, c)| c.stable && c.stable_animal.is_none()).map(|(i, _)| i).collect()
    }
    #[test]
    fn d102_schedules_one_option_per_empty_stable_only() {
        let game = game_with_d102(2, 1);
        let effects = scheduled_round_end_effects(&game);
        assert_eq!(effects.len(), 1);
        let effect = &effects[0];
        assert_eq!(effect.stage, ReturningHomeStage::RoundEnd); assert_eq!(effect.owner, 0);
        assert_eq!(effect.card_id, "D102"); assert_eq!(effect.max_per_round, Some(1));
        match &effect.op {
            ReturningHomeOp::Choice { options, allow_decline } => {
                assert!(*allow_decline); assert_eq!(options.len(), 2);
                let expected = empty_stable_cells(&game);
                for (option, cell) in options.iter().zip(&expected) {
                    assert!(option.cost.is_empty()); assert!(option.gain_goods.is_empty()); assert_eq!(option.gain_points, 0);
                    assert_eq!(option.extra_action, Some(ExtraHomeAction::ReturnStable { cell: *cell, gain_goods: BTreeMap::from([(Good::Wood, 1), (Good::Grain, 1), (Good::Food, 1)]) }));
                }
            }
            other => panic!("unexpected op: {other:?}"),
        }
        assert!(scheduled_round_end_effects(&game_with_d102(0, 0)).is_empty());
        assert!(scheduled_round_end_effects(&game_with_d102(0, 1)).is_empty(), "animal-held stable never offered");
    }
    fn place_three_workers(game: &mut Game) {
        game.apply(Action { space: Space::Forest, detail: Detail::None }).expect("p0 forest");
        game.apply(Action { space: Space::ClayPit, detail: Detail::None }).expect("p1 claypit");
        game.apply(Action { space: Space::Fishing, detail: Detail::None }).expect("p0 fishing");
    }
    fn final_placement() -> Action { Action { space: Space::ReedBank, detail: Detail::None } }
    fn resolution(res: ReturningHomeResolution) -> PendingResolution { PendingResolution::Custom { payload: serde_json::to_value(res).unwrap() } }
    fn supply_at_pause(game: &Game) -> (u32, u32, u32) {
        let o = &game.public.players[0]; (o.supply.get(Good::Wood), o.supply.get(Good::Grain), o.supply.get(Good::Food))
    }
    fn paused_d102_choice(game: &mut Game) -> (u32, u32, u32) {
        place_three_workers(game);
        let t = game.apply_with_decisions(final_placement()).expect("reaches pause");
        assert!(matches!(t, Transition::Paused(_)));
        let p = game.pending().expect("stored");
        assert!(is_d102_return_stable_offer(p)); assert!(is_returning_home_choice_offer(p)); assert_eq!(p.player, 0);
        supply_at_pause(game)
    }

    #[test]
    fn d102_return_stable_gains_the_bundle_and_offers_a_minor() {
        let mut game = game_with_d102(2, 0);
        let cells = empty_stable_cells(&game);
        let (w0, g0, f0) = paused_d102_choice(&mut game);
        let step = game.resolve_pending_and_resume(resolution(ReturningHomeResolution::ChooseOption { index: 0 })).expect("opens minor");
        assert!(matches!(step, Transition::Paused(_)));
        let o = &game.public.players[0];
        assert_eq!(o.supply.get(Good::Wood), w0 + 1); assert_eq!(o.supply.get(Good::Grain), g0 + 1); assert_eq!(o.supply.get(Good::Food), f0 + 1);
        assert_eq!(empty_stable_cells(&game), vec![cells[1]]);
        assert!(!game.public.players[0].farm[cells[0]].stable);
        let child = game.pending().expect("minor decision").clone();
        assert_eq!(child.player, 0);
        let PendingKind::MajorOrMinorImprovementAction { source_card, options, declinable, .. } = &child.kind else { panic!("minor decision") };
        assert_eq!(source_card, "D102"); assert!(*declinable);
        assert!(options.iter().all(|op| matches!(op, MajorOrMinorOption::Minor { .. })), "minor only, never a major");
        let pos = options.iter().position(|op| matches!(op, MajorOrMinorOption::Minor { card_id, .. } if card_id == FIXTURE_MINOR)).expect("fixture offered");
        let step = game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction { option: Some(pos) }).expect("plays minor");
        assert_eq!(step, Transition::Completed); assert!(game.pending.is_none()); assert_eq!(game.public.round, 2);
        assert!(game.public.players[0].played_cards.contains(&FIXTURE_MINOR.to_owned()));
        assert!(!game.cards.hands[0].contains(&FIXTURE_MINOR.to_owned()));
    }
    #[test]
    fn d102_declined_minor_keeps_the_bundle_and_finishes_the_round() {
        let mut game = game_with_d102(1, 0);
        let (w0, g0, f0) = paused_d102_choice(&mut game);
        let step = game.resolve_pending_and_resume(resolution(ReturningHomeResolution::ChooseOption { index: 0 })).expect("accepts");
        assert!(matches!(step, Transition::Paused(_)));
        let step = game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction { option: None }).expect("declines grant");
        assert_eq!(step, Transition::Completed); assert_eq!(game.public.round, 2);
        let o = &game.public.players[0];
        assert_eq!(o.supply.get(Good::Wood), w0 + 1); assert_eq!(o.supply.get(Good::Grain), g0 + 1); assert_eq!(o.supply.get(Good::Food), f0 + 1);
        assert!(empty_stable_cells(&game).is_empty());
        assert!(game.cards.hands[0].contains(&FIXTURE_MINOR.to_owned()));
    }
    #[test]
    fn d102_decline_keeps_the_stable_and_offers_again_next_round() {
        let mut game = game_with_d102(1, 0);
        let before = paused_d102_choice(&mut game);
        let step = game.resolve_pending_and_resume(resolution(ReturningHomeResolution::Decline)).expect("declines");
        assert_eq!(step, Transition::Completed); assert!(game.pending.is_none()); assert_eq!(game.public.round, 2);
        assert_eq!(supply_at_pause(&game), before); assert_eq!(empty_stable_cells(&game).len(), 1);
        assert_eq!(scheduled_round_end_effects(&game).len(), 1);
    }
    #[test]
    fn d102_without_a_stable_never_pauses() {
        let mut game = game_with_d102(0, 0); place_three_workers(&mut game);
        let before = supply_at_pause(&game);
        game.apply(final_placement()).expect("no offer");
        assert!(game.pending.is_none()); assert_eq!(supply_at_pause(&game), before); assert_eq!(game.public.round, 2);
    }
    #[test]
    fn d102_animal_only_stable_never_pauses() {
        let mut game = game_with_d102(0, 1); place_three_workers(&mut game);
        let before = supply_at_pause(&game);
        game.apply(final_placement()).expect("not offered");
        assert!(game.pending.is_none()); assert_eq!(supply_at_pause(&game), before);
        assert_eq!(game.public.players[0].farm.iter().filter(|c| c.stable && c.stable_animal == Some(Animal::Sheep)).count(), 1, "the animal-held stable stands untouched");
        assert_eq!(game.public.round, 2);
    }
    #[test]
    fn d102_headless_one_shot_declines_the_choice() {
        let mut game = game_with_d102(1, 0); place_three_workers(&mut game);
        let before = supply_at_pause(&game);
        game.apply(final_placement()).expect("headless declines");
        assert!(game.pending.is_none()); assert_eq!(supply_at_pause(&game), before);
        assert_eq!(empty_stable_cells(&game).len(), 1); assert_eq!(game.public.round, 2);
    }
}
