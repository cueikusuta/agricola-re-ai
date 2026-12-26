// E134 Omnifarmer - per-card definition (Issue #3735).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (//! ) fail with E0753.
//
// Printed text (ledger card_text in data/bga-card-base-ledger.csv): each
// harvest, place 1 harvested crop or 1 newborn animal on this card; once
// per game exchange 2/3/4/5 distinct goods on this card for 3/5/7/9 bonus
// points. Identity: occupation, no cost, no prerequisite, 0 printed points,
// played area (data/bga-card-specs/E134.json).
//
// Harvest placement is plan-driven: FeedingPlan::e134_store_crop /
// e134_store_newborn select at most one item per harvest (never both).
// Stored in card_storage stack (duplicates kept); excluded from supply,
// breeding and scoring. Discarded newborns never stored (BGA #156603).
// Exchange rides V10 Anytime (OncePerGame) via new tail variant
// ExchangeStoredDistinctForPoints (Simple payload), removing one item of
// each distinct type and adding bonus points. Spec sources: ledger text,
// unofficial Compendium v4.1 and BGA wiki (rule-decisions.md E134 entry);
// unresolved boundary (newborn with no farm room) stays in the spec JSON.

use crate::cards::{AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CommitBoundary, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E134".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork, AnytimeWindowKind::OwnTurnAfterWork],
            frequency: AnytimeFrequency::OncePerGame,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::ExchangeStoredDistinctForPoints { tiers: vec![(2, 3), (3, 5), (4, 7), (5, 9)] },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_storage::CardStorageItem;
    use crate::cards::{all_per_card_definitions, card_set_for_game, verified_band_a_cards, AnytimeActionKind, AnytimeFrequency, CardEffect, CardKind, CardSet, PostPlayDestination};
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::harvest::FeedingPlan;
    use crate::model::{Animal, Config, Game, Good, Tile};
    use crate::pending::Transition;
    use crate::registry::{build_default_registry, EventKind};

    const CARD: &str = "E134";
    const SPEC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-specs/E134.json"));
    const CONTRACT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/data/bga-card-tests/E134.json"));

    fn stored(game: &Game, seat: usize) -> Vec<CardStorageItem> {
        game.public.card_storage(seat, CARD).map(|s| s.stack.clone()).unwrap_or_default()
    }

    fn exchange_action() -> FreeAction {
        FreeAction::CardAnytime { card_id: CARD.to_owned(), effect_index: 0, payload: AnytimePayload::Simple }
    }

    fn game_with_e134() -> Game {
        let set = CardSet { definitions: vec![card_definition()] };
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(set.into_indexed());
        game
    }

    fn owner_with_field_and_breeding(game: &mut Game) -> usize {
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        owner.farm[6].tile = Tile::Field { crop: Some(crate::model::Crop::Grain), remaining: 1 };
        owner.pastures.push(crate::model::Pasture { id: 0, cells: vec![7, 8], animal: Some(Animal::Sheep), quantity: 2 });
        owner.farm[7].tile = Tile::Pasture { id: 0 };
        owner.farm[8].tile = Tile::Pasture { id: 0 };
        0
    }

    fn run_harvest(game: &mut Game, plans: Vec<FeedingPlan>) -> Result<(), String> {
        let mut full: Vec<FeedingPlan> = plans;
        while full.len() < game.public.players.len() { full.push(FeedingPlan::default()); }
        let breeding: Vec<crate::breeding::BreedingPlan> = game.public.players.iter().map(crate::breeding::BreedingPlan::simple).collect();
        game.run_harvest_from_stage(crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase, &full, &breeding, None, false)
    }
    fn any_game() -> Game {
        let set = card_set_for_game(4, true);
        assert!(set.definition(CARD).is_some());
        let mut game = Game::with_cards(Config { players: 4, seed: 3735, additional_action_space_enabled: false }, set).unwrap();
        let mut pool = std::mem::take(&mut game.cards.undealt);
        for hand in &mut game.cards.hands { pool.append(hand); }
        pool.retain(|id| id != CARD);
        game.cards.undealt = pool;
        for hand in &mut game.cards.hands { hand.retain(|id| id != CARD); }
        let p0 = &mut game.public.players[0];
        p0.played_cards.push(CARD.to_owned());
        game.public.active_player = 0;
        game.public.start_player = 0;
        game
    }


    #[test]
    fn e134_definition_matches_ledger_spec_and_contract() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.effects.len(), 1);
        match &def.effects[0] {
            CardEffect::Anytime(spec) => {
                assert_eq!(spec.frequency, AnytimeFrequency::OncePerGame);
                assert_eq!(spec.action, AnytimeActionKind::ExchangeStoredDistinctForPoints { tiers: vec![(2, 3), (3, 5), (4, 7), (5, 9)] });
                assert_eq!(def.effects[0].public_tag(), "anytime");
            }
            other => panic!("unexpected E134 effect: {other:?}"),
        }
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E134 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E134 contract JSON");
        let cases: Vec<&str> = contract["cases"].as_array().expect("cases").iter().map(|c| c["id"].as_str().expect("case id")).collect();
        assert_eq!(cases, vec!["E134-harvest", "E134-scoring", "E134-scoring-4-types"]);
    }

    #[test]
    fn e134_is_collected_and_registered() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert!(verified_band_a_cards().iter().any(|c| c.id == CARD));
        for players in 2..=4 { assert!(card_set_for_game(players, true).definition(CARD).is_some(), "E134 at {players}"); }
        let registry = build_default_registry().expect("registry");
        assert!(registry.get_by_external(CARD).is_some());
        let cid = registry.card_id(CARD).expect("E134 registered");
        assert_eq!(registry.get(cid).expect("def").to_card_definition(), card_definition());
        // Anytime effects map to no event candidates (card_effect_meta),
        // so E134 is reached through the anytime enumeration instead.
        assert!(!registry.event_candidates(EventKind::WorkerPlaced).contains(&cid));
    }

    #[test]
    fn e134_harvest_stores_one_crop_per_harvest_via_normal_harvest() {
        let mut game = game_with_e134();
        owner_with_field_and_breeding(&mut game);
        let plan = FeedingPlan {
            e134_store_crop: Some(Good::Grain),
            ..Default::default()
        };
        run_harvest(&mut game, vec![plan]).expect("harvest");
        assert_eq!(stored(&game, 0), vec![CardStorageItem::Good(Good::Grain)]);
        assert_eq!(game.public.players[0].supply.grain, 0, "stored grain left supply");
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3, "newborn stayed on farm");
    }

    #[test]
    fn e134_harvest_stores_newborn_instead_of_crop_when_chosen() {
        let mut game = game_with_e134();
        owner_with_field_and_breeding(&mut game);
        let plan = FeedingPlan {
            e134_store_newborn: Some(Animal::Sheep),
            ..Default::default()
        };
        run_harvest(&mut game, vec![plan]).expect("harvest");
        assert_eq!(stored(&game, 0), vec![CardStorageItem::Animal(Animal::Sheep)]);
        // The choice stores the newborn instead of the crop: no crop is
        // placed on the card, and the harvested grain stays in normal
        // supply (the default feeding plan spends it as food).
        assert_eq!(stored(&game, 0).iter().filter(|it| matches!(it, CardStorageItem::Good(_))).count(), 0, "crop choice not taken");
        assert_eq!(game.public.players[0].supply.grain, 0, "grain spent feeding the family, not stored");
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2, "stored newborn not counted on farm");
    }

    #[test]
    fn e134_storing_both_crop_and_newborn_is_rejected_without_mutation() {
        let mut game = game_with_e134();
        owner_with_field_and_breeding(&mut game);
        let before = game.public.players[0].clone();
        let plan = FeedingPlan {
            e134_store_crop: Some(Good::Grain),
            e134_store_newborn: Some(Animal::Sheep),
            ..Default::default()
        };
        assert!(run_harvest(&mut game, vec![plan]).is_err());
        assert_eq!(game.public.players[0], before);
    }

    #[test]
    fn e134_without_card_stores_nothing_and_discarded_newborn_stores_nothing() {
        let mut game = game_with_e134();
        owner_with_field_and_breeding(&mut game);
        game.public.players[0].played_cards.clear();
        let plan = FeedingPlan {
            e134_store_crop: Some(Good::Grain),
            ..Default::default()
        };
        assert!(run_harvest(&mut game, vec![plan]).is_err());
        assert!(stored(&game, 0).is_empty());
        // No placement choice: newborn goes to farm normally.
        let mut game2 = game_with_e134();
        owner_with_field_and_breeding(&mut game2);
        run_harvest(&mut game2, vec![FeedingPlan::default()]).expect("harvest");
        assert!(stored(&game2, 0).is_empty());
        assert_eq!(game2.public.players[0].animal_count(Animal::Sheep), 3);
    }

    #[test]
    fn e134_anytime_exchange_three_distinct_and_four_distinct() {
        for (items, expected_points, remaining) in [
            (vec![CardStorageItem::Good(Good::Grain), CardStorageItem::Good(Good::Vegetable), CardStorageItem::Animal(Animal::Sheep)], 5, vec![]),
            (vec![CardStorageItem::Good(Good::Grain), CardStorageItem::Good(Good::Vegetable), CardStorageItem::Animal(Animal::Sheep), CardStorageItem::Animal(Animal::Boar)], 7, vec![]),
        ] {
            let mut game = any_game();
            let st = game.public.card_storage_mut(0, CARD);
            for it in &items { st.push_stack(*it); }
            game.public.active_player = 0;
            assert!(game.legal_anytime_actions(0).contains(&exchange_action()));
            let r = game.apply_free_with_transition(0, exchange_action());
            assert_eq!(r, Ok(Transition::Completed), "exchange must complete");
            assert_eq!(game.public.players[0].bonus_points, expected_points);
            assert_eq!(stored(&game, 0), remaining);
            assert!(game.legal_anytime_actions(0).is_empty(), "once per game");
            assert!(game.apply_free(0, exchange_action()).is_err());
        }
    }

    #[test]
    fn e134_exchange_below_two_distinct_and_duplicates() {
        let mut game = any_game();


        { let st = game.public.card_storage_mut(0, CARD); st.push_stack(CardStorageItem::Good(Good::Grain)); st.push_stack(CardStorageItem::Good(Good::Grain)); }
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, exchange_action()).is_err());
        assert_eq!(game.public.players[0].bonus_points, 0);
        assert_eq!(stored(&game, 0).len(), 2, "failed exchange kept duplicates");
        // Two distinct with a duplicate: exchange removes one of each distinct type.
        { let st = game.public.card_storage_mut(0, CARD); st.push_stack(CardStorageItem::Good(Good::Vegetable)); }
        assert!(game.legal_anytime_actions(0).contains(&exchange_action()));
        assert!(game.apply_free(0, exchange_action()).is_ok());
        assert_eq!(game.public.players[0].bonus_points, 3);
        assert_eq!(stored(&game, 0), vec![CardStorageItem::Good(Good::Grain)]);
    }
    #[test]
    fn e134_real_r4_storage_requires_a_crop_from_this_field_phase() {
        use crate::engine::{Action, Detail, Plant};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::{Crop, Space};
        let mut set = card_set_for_game(2, true);
        set.definitions.sort_by_key(|card| !matches!(card.id.as_str(), "E134" | "E112"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 2, seed: 3735, additional_action_space_enabled: false },
            set, hands, 0,
        ).unwrap();
        for (space, detail) in [
            (Space::Lessons, Detail::PlayOccupation {card_id: "E134".into()}),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Fishing, Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        for (space, detail) in [
            (Space::Farmland, Detail::Plow {cell:field}),
            (Space::Forest, Detail::None),
            (Space::Lessons, Detail::PlayOccupation {card_id:"E112".into()}),
            (Space::Fishing, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Forest, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Forest, Detail::None),
        ] {
            game.apply(Action {space, detail}).unwrap();
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0].supply.grain >= 2);
        let mut unplanted = game.clone();
        unplanted.apply(Action {space:Space::ReedBank,detail:Detail::None}).unwrap();
        let final_action = Action {space:Space::DayLaborer,detail:Detail::None};
        let plan = FeedingPlan {e134_store_crop:Some(Good::Grain), ..Default::default()};
        let before = unplanted.public.clone();
        assert!(unplanted.apply_with_plans(final_action.clone(),Some(vec![plan.clone(),FeedingPlan::default()]),None,&SimpleHarvestDetails).is_err());
        assert_eq!(unplanted.public,before);
        game.apply(Action {space:Space::GrainUtilization,detail:Detail::Sow {
            plantings:vec![Plant {cell:field,crop:Crop::Grain,extra:false}],bake:0
        }}).unwrap();
        let mut retained = game.clone();
        let mut retained_plan = plan.clone();
        retained_plan.e112_leave_crop_fields = vec![field];
        let before = retained.public.clone();
        assert!(retained.apply_with_plans(final_action.clone(),Some(vec![retained_plan,FeedingPlan::default()]),None,&SimpleHarvestDetails).is_err());
        assert_eq!(retained.public,before);
        let before = game.public.clone();
        let mut skipped = game.clone();
        skipped.public.players[0].c108_next_harvest_skip.armed = true;
        let skipped_before = skipped.public.clone();
        assert!(skipped.harvest_fields_with_plan(&[plan.clone(), FeedingPlan::default()]).is_err());
        assert_eq!(skipped.public, skipped_before);
        let mut preview = game.clone();
        preview.harvest_fields_with_plan(&[plan.clone(),FeedingPlan::default()]).unwrap();
        assert_eq!(stored(&preview,0),vec![CardStorageItem::Good(Good::Grain)]);
        assert_ne!(preview.public,before);
        assert!(matches!(game.apply_with_plans(final_action,Some(vec![plan,FeedingPlan::default()]),None,&SimpleHarvestDetails).unwrap(),Transition::Completed));
        assert_eq!(game.public.round,5);
        assert_eq!(stored(&game,0),vec![CardStorageItem::Good(Good::Grain)]);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

    #[test]
    fn e134_takes_the_newborn_from_its_selected_destination_not_its_parents() {
        use crate::breeding::{BirthChoice, BirthDestination, BreedingPlan};
        for destination in [BirthDestination::Pet, BirthDestination::Stable(9)] {
            let mut game = game_with_e134();
            owner_with_field_and_breeding(&mut game);
            game.public.players[0].farm[9].stable = true;
            let mut breeding: Vec<_> = game.public.players.iter().map(BreedingPlan::simple).collect();
            breeding[0].births = vec![BirthChoice { species: Animal::Sheep, destination: destination.clone() }];
            let mut feeding = vec![FeedingPlan::default();game.public.players.len()];
            feeding[0].e134_store_newborn = Some(Animal::Sheep);
            let mut skipped = game.clone();
            skipped.public.players[0].c108_next_harvest_skip.armed = true;
            let before = skipped.public.clone();
            assert!(skipped.run_harvest_from_stage(crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase, &feeding, &breeding, None, false).is_err());
            assert_eq!(skipped.public, before);
            game.run_harvest_from_stage(crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase, &feeding, &breeding, None, false).unwrap();
            let owner = &game.public.players[0];
            assert_eq!(owner.pastures[0].quantity, 2, "the existing parents remain together");
            assert_eq!(owner.pastures[0].animal, Some(Animal::Sheep));
            assert_eq!(owner.pet, None);
            assert_eq!(owner.farm[9].stable_animal, None);
            assert_eq!(stored(&game,0), vec![CardStorageItem::Animal(Animal::Sheep)]);
        }
    }
    #[test]
    fn e134_real_r7_transfers_selected_newborn_from_stable_or_pet() {
        use crate::breeding::{BirthChoice, BirthDestination, BreedingPlan};
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::harvest::SimpleHarvestDetails;
        use crate::model::Space;
        let mut set = card_set_for_game(2, true);
        set.definitions.sort_by_key(|card| card.id != CARD);
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 2, seed: 3735, additional_action_space_enabled: false },
            set, hands, 0,
        ).unwrap();
        for (space, detail) in [
            (Space::Lessons, Detail::PlayOccupation {card_id:CARD.into()}),
            (Space::ClayPit, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::FarmExpansion, Detail::Build {rooms:vec![], stables:vec![9,10,11]}),
            (Space::Fishing, Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        let field = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        for (space, detail) in [
            (Space::Farmland, Detail::Plow {cell:field}),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::GrainUtilization, Detail::Sow {plantings:vec![crate::engine::Plant {cell:field,crop:crate::model::Crop::Grain,extra:false}],bake:0}),
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
        ] {
            game.apply(Action {space,detail}).unwrap();
        }
        game.apply_with_plans(
            Action {space:Space::ClayPit,detail:Detail::None},
            Some(vec![FeedingPlan {e134_store_crop:Some(Good::Grain),..Default::default()}, FeedingPlan::default()]),
            None,&SimpleHarvestDetails,
        ).unwrap();
        assert_eq!(game.public.round, 5);
        let sheep = game.public.animal_accumulations[&Space::SheepMarket];
        assert!(sheep >= 2);
        let mut placement = AnimalPlan::discard_all(Animal::Sheep, sheep-2);
        placement.to_stables = vec![9,10];
        game.apply(Action {space:Space::SheepMarket,detail:Detail::Animals(placement)}).unwrap();
        for space in [Space::Forest, Space::DayLaborer, Space::ClayPit] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
        for space in [Space::DayLaborer, Space::Forest, Space::Fishing, Space::ClayPit] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
        for space in [Space::DayLaborer, Space::Forest, Space::Fishing] {
            game.apply(Action {space,detail:Detail::None}).unwrap();
        }
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.active_player, 1);
        assert!(game.public.players[0].supply.food >= 4);
        for destination in [BirthDestination::Stable(11), BirthDestination::Pet] {
            let mut resolved = game.clone();
            let feeding = vec![FeedingPlan {e134_store_newborn:Some(Animal::Sheep),..Default::default()}, FeedingPlan::default()];
            let breeding = vec![
                BreedingPlan {births:vec![BirthChoice {species:Animal::Sheep,destination}],before_birth:None,e090_plows:0},
                BreedingPlan::simple(&resolved.public.players[1]),
            ];
            assert!(matches!(resolved.apply_with_plans(Action {space:Space::ClayPit,detail:Detail::None},Some(feeding),Some(breeding),&SimpleHarvestDetails).unwrap(),Transition::Completed));
            assert_eq!(resolved.public.round,8);
            let owner = &resolved.public.players[0];
            assert_eq!(owner.farm[9].stable_animal,Some(Animal::Sheep));
            assert_eq!(owner.farm[10].stable_animal,Some(Animal::Sheep));
            assert_eq!(owner.farm[11].stable_animal,None);
            assert_eq!(owner.pet,None);
            assert_eq!(stored(&resolved,0),vec![CardStorageItem::Good(Good::Grain), CardStorageItem::Animal(Animal::Sheep)]);
            assert_eq!(Game::load_json(&resolved.save_json().unwrap()).unwrap().public,resolved.public);
            let mut forged = resolved.clone();
            forged.public.card_storage_mut(0,CARD).push_stack(CardStorageItem::Good(Good::Vegetable));
            assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
            let points = resolved.public.players[0].bonus_points;
            resolved.apply_free(0,exchange_action()).unwrap();
            assert_eq!(resolved.public.players[0].bonus_points,points+3);
            assert!(stored(&resolved,0).is_empty());
            assert_eq!(Game::load_json(&resolved.save_json().unwrap()).unwrap().public,resolved.public);
            let mut forged = resolved.clone();
            forged.public.card_uses_game.remove(CARD);
            assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
            let mut forged = resolved.clone();
            forged.public.players[0].bonus_points += 1;
            assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
        }
    }
}
