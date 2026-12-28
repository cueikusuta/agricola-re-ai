use super::*;

fn c071_real_r11_before_last_worker(owner: usize, orchard: bool) -> Game {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let opponent = 1 - owner;
    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| card.id != "C071" && !(orchard && card.id == "E068"));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for seat in [owner, opponent] {
            hands[seat].extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3365,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C071".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10],
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![12, 13, 14]],
            },
        ),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 5);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let pasture = game.public.players[owner].pastures[0].id;
    let mut take = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    take.to_pastures = vec![(pasture, 2)];
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[owner])[0];
    for (space, detail) in [
        (Space::SheepMarket, Detail::Animals(take)),
        (Space::Forest, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (
            if orchard {
                Space::MeetingPlace
            } else {
                Space::DayLaborer
            },
            if orchard {
                Detail::PlayMinor {
                    card_id: "E068".into(),
                }
            } else {
                Detail::None
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (
            if orchard {
                Space::Fishing
            } else {
                Space::Forest
            },
            Detail::None,
        ),
        (
            if orchard {
                Space::Forest
            } else {
                Space::Fishing
            },
            Detail::None,
        ),
        (Space::ClayPit, Detail::None),
        (Space::VegetableSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 10);
    let boars = game.public.animal_accumulations[&Space::PigMarket];
    assert!(boars >= 2);
    let mut take = AnimalPlan::discard_all(Animal::Boar, boars - 2);
    take.to_stables = vec![9, 10];
    for (space, detail) in [
        (Space::PigMarket, Detail::Animals(take)),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 11);
    assert_eq!(game.public.active_player, opponent);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[owner].supply.food >= 4);
    assert!(game.public.players[owner].supply.grain >= 1);
    assert!(game.public.players[owner].supply.vegetable >= 1);
    game
}

#[test]
fn c071_real_web_standard_sow_can_plant_actual_cherry_orchard() {
    let game = c071_real_r11_before_last_worker(0, true);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding")
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    session
        .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
        .unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c071_breeding_sow");
    let wood = offer["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|plant| plant["crop"] == "wood")
        .unwrap()
        .clone();
    assert!(offer["card_field_sites"]
        .as_array()
        .unwrap()
        .iter()
        .any(|site| site["cell"] == wood["cell"] && site["card_id"] == "E068"));
    let before = session.game.public.players[0].supply.clone();
    session
        .resolve_decision(&json!({"decision_id":offer["decision_id"],"plantings":[wood]}))
        .unwrap();
    let owner = &session.game.public.players[0];
    assert_eq!(session.game.public.round, 12);
    assert_eq!(owner.supply.wood, before.wood - 1);
    assert_eq!(owner.supply.grain, before.grain);
    let orchard = owner
        .card_fields
        .iter()
        .find(|field| field.spec.card_id == "E068")
        .unwrap();
    assert_eq!(
        orchard.slots[0].as_ref().unwrap().crop,
        crate::card_field::CardFieldCrop::Wood
    );
    assert_eq!(orchard.slots[0].as_ref().unwrap().remaining, 3);
    assert_eq!(
        Game::load_json(&session.game.save_json().unwrap())
            .unwrap()
            .public,
        session.game.public
    );
}

#[test]
fn c071_real_web_r11_breeding_sow_allows_vegetable_and_cpu_decline() {
    use crate::model::{Crop, Tile};
    let game = c071_real_r11_before_last_worker(0, false);
    let mut forged = game.clone();
    forged.enqueue_harvest_offer(crate::harvest_window_and_adjacency::QueuedHarvestOffer {
        offer: crate::harvest_window_and_adjacency::HarvestDecisionOffer {
            offer_id: "external-duplicate".into(),
            card_id: "C071".into(),
            player: 0,
            stage: HarvestSubStage::BreedingPhase,
            discard_down_to: vec![],
            follow_up: Some(HarvestFollowUpAction::Sow),
            optional: true,
        },
        follow_up_choices: vec![],
    });
    let forged_before = forged.save_json().unwrap();
    assert!(Game::load_json(&forged_before).is_err());
    assert!(forged
        .apply_with_plans(
            Action {
                space: Space::ClayPit,
                detail: Detail::None
            },
            None,
            None,
            &SimpleHarvestDetails
        )
        .is_err());
    assert_eq!(forged.save_json().unwrap(), forged_before);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding")
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    let plan = BreedingPlan::simple(&fed.players[0]);
    assert_eq!(
        crate::cards::per_card_generated::c071::kept_newborn_types(&plan),
        2
    );
    session.harvest(&json!({"breeding":plan})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c071_breeding_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    let options: Vec<Plant> = serde_json::from_value(offer["options"].clone()).unwrap();
    let vegetable = options
        .iter()
        .find(|p| p.crop == Crop::Vegetable)
        .unwrap()
        .clone();
    assert!(options
        .iter()
        .any(|p| p.cell == vegetable.cell && p.crop == Crop::Grain));
    let before = session.game.public.clone();
    let mut forged = session.game.clone();
    let pending = forged.pending_mut().unwrap();
    let PendingKind::HarvestDecisionWindow(payload) = &pending.kind else {
        panic!("actual C071 offer")
    };
    let duplicate = crate::harvest_window_and_adjacency::QueuedHarvestOffer {
        offer: payload.offer.clone(),
        follow_up_choices: vec![],
    };
    let crate::pending::Continuation::HarvestWindow(window) = &mut pending.continuation else {
        panic!("actual harvest continuation")
    };
    window.remaining_offers.push(duplicate);
    assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id":id+1,"plantings":[vegetable.clone()]}))
        .is_err());
    assert!(session
        .resolve_decision(
            &json!({"decision_id":id,"plantings":[vegetable.clone(),vegetable.clone()]})
        )
        .is_err());
    assert_eq!(session.game.public, before);
    for accept in [false, true] {
        let mut branch = session.clone();
        branch
            .resolve_decision(
                &json!({"decision_id":id,"plantings":accept.then_some(vec![vegetable.clone()])}),
            )
            .unwrap();
        assert_eq!(branch.game.public.round, 12);
        let owner = &branch.game.public.players[0];
        assert_eq!(owner.supply.grain, before.players[0].supply.grain);
        assert_eq!(
            owner.supply.vegetable,
            before.players[0].supply.vegetable - u32::from(accept)
        );
        assert_eq!(
            owner.farm[vegetable.cell].tile,
            Tile::Field {
                crop: accept.then_some(Crop::Vegetable),
                remaining: if accept { 2 } else { 0 }
            }
        );
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
    let mut cpu = c071_real_r11_before_last_worker(1, false);
    let transition = cpu
        .apply_with_plans(
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(
        matches!(transition,Transition::Paused(ref p) if p.player==1 && p.c071_sow_options().is_some())
    );
    let before = cpu.public.players[1].supply.clone();
    finish_cpu_final_bonus(&mut cpu).unwrap();
    assert_eq!(cpu.public.round, 12);
    assert!(!cpu.has_pending());
    assert_eq!(cpu.public.players[1].supply.grain, before.grain);
    assert_eq!(cpu.public.players[1].supply.vegetable, before.vegetable);
    assert_eq!(
        Game::load_json(&cpu.save_json().unwrap()).unwrap().public,
        cpu.public
    );
}

fn c071_real_r11_with_minor_before_last_worker(minor_id: &str) -> Game {
    let owner = 0;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::AnimalPlan;
    let opponent = 1 - owner;
    let mut set = card_set_for_game(2, true);
    set.definitions
        .sort_by_key(|card| card.id != "C071" && card.id != minor_id);
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
        for seat in [owner, opponent] {
            hands[seat].extend(pool.by_ref().take(7).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 3365,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        owner,
    )
    .unwrap();
    for (space, detail) in [
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C071".into(),
            },
        ),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![9, 10],
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::Fishing, Detail::None),
        (
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![12, 13, 14]],
            },
        ),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 5);
    let sheep = game.public.animal_accumulations[&Space::SheepMarket];
    assert!(sheep >= 2);
    let pasture = game.public.players[owner].pastures[0].id;
    let mut take = AnimalPlan::discard_all(Animal::Sheep, sheep - 2);
    take.to_pastures = vec![(pasture, 2)];
    let cell = crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[owner])[0];
    for (space, detail) in [
        (Space::SheepMarket, Detail::Animals(take)),
        (Space::Forest, Detail::None),
        (Space::Farmland, Detail::Plow { cell }),
        (Space::ClayPit, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ReedBank, Detail::None),
        (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: minor_id.into(),
            },
        ),
        (Space::ClayPit, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::VegetableSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 10);
    let boars = game.public.animal_accumulations[&Space::PigMarket];
    assert!(boars >= 2);
    let mut take = AnimalPlan::discard_all(Animal::Boar, boars - 2);
    take.to_stables = vec![9, 10];
    for (space, detail) in [
        (Space::PigMarket, Detail::Animals(take)),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
        (Space::ClayPit, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::DayLaborer, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 11);
    assert_eq!(game.public.active_player, opponent);
    assert!(game.will_harvest_after_work());
    assert!(game.public.players[owner].supply.food >= 4);
    assert!(game.public.players[owner].supply.grain >= 1);
    assert!(game.public.players[owner].supply.vegetable >= 1);
    game
}

fn c071_real_r11_d058_before_last_worker() -> Game {
    c071_real_r11_with_minor_before_last_worker("D058")
}

#[test]
fn c071_real_breeding_vegetable_sow_dispatches_d058_once() {
    use crate::model::{Crop, Tile};
    let game = c071_real_r11_d058_before_last_worker();
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D058"));
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None
    }));
    session
        .harvest(&json!({"feeding":FeedingPlan::default()}))
        .unwrap();
    let Some(PendingHarvest::Breeding(work, feeding)) = &session.pending else {
        panic!("manual breeding")
    };
    let fed = work.preview(&session.game, Some(feeding)).unwrap();
    let plan = BreedingPlan::simple(&fed.players[0]);
    assert_eq!(
        crate::cards::per_card_generated::c071::kept_newborn_types(&plan),
        2
    );
    session.harvest(&json!({"breeding":plan})).unwrap();
    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "c071_breeding_sow");
    let id = offer["decision_id"].as_u64().unwrap();
    let options: Vec<Plant> = serde_json::from_value(offer["options"].clone()).unwrap();
    let vegetable = options
        .iter()
        .find(|p| p.crop == Crop::Vegetable)
        .unwrap()
        .clone();
    let grain = options
        .iter()
        .find(|p| p.crop == Crop::Grain && p.cell == vegetable.cell)
        .unwrap()
        .clone();
    let before = session.game.public.players[0].supply.clone();
    for (plant, expected) in [(None, 0), (Some(grain), 0), (Some(vegetable.clone()), 1)] {
        let mut branch = session.clone();
        branch
            .resolve_decision(&json!({"decision_id":id,"plantings":plant.map(|p|vec![p])}))
            .unwrap();
        let owner = &branch.game.public.players[0];
        assert_eq!(branch.game.public.round, 12);
        assert_eq!(owner.supply.food, before.food + expected);
        if expected == 1 {
            assert_eq!(
                owner.farm[vegetable.cell].tile,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining: 2
                }
            );
        }
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}

#[test]
fn c071_actual_e058_skip_does_not_offer_sow_for_unrealized_births() {
    let game = c071_real_r11_with_minor_before_last_worker("E058");
    let before = &game.public.players[0];
    assert!(before.played_cards.iter().any(|id| id == "E058"));
    let cattle = before.animal_count(Animal::Cattle);
    let sheep = before.animal_count(Animal::Sheep);
    let boar = before.animal_count(Animal::Boar);
    let mut session = Session::new(game.config.clone()).unwrap();
    session.game = game;
    assert!(session.try_cpu_candidate(&Action {
        space: Space::ClayPit,
        detail: Detail::None,
    }));
    for skip in [false, true] {
        let mut branch = session.clone();
        branch
            .harvest(&json!({"feeding":FeedingPlan {
                e058_skip_field_and_breeding:skip,
                ..Default::default()
            }}))
            .unwrap();
        let Some(PendingHarvest::Breeding(work, feeding)) = &branch.pending else {
            panic!("manual breeding");
        };
        let fed = work.preview(&branch.game, Some(feeding)).unwrap();
        let plan = BreedingPlan::simple(&fed.players[0]);
        assert_eq!(
            crate::cards::per_card_generated::c071::kept_newborn_types(&plan),
            2
        );
        branch.harvest(&json!({"breeding":plan})).unwrap();
        if skip {
            assert_eq!(branch.game.public.round, 12);
            assert!(branch.game.pending().is_none());
            let owner = &branch.game.public.players[0];
            assert_eq!(owner.animal_count(Animal::Cattle), cattle);
            assert_eq!(owner.animal_count(Animal::Sheep), sheep);
            assert_eq!(owner.animal_count(Animal::Boar), boar);
        } else {
            let offer = branch.view()["decision"].clone();
            assert_eq!(offer["type"], "c071_breeding_sow");
            branch
                .resolve_decision(&json!({"decision_id":offer["decision_id"],"plantings":null}))
                .unwrap();
            assert_eq!(branch.game.public.round, 12);
        }
        assert_eq!(
            Game::load_json(&branch.game.save_json().unwrap())
                .unwrap()
                .public,
            branch.game.public
        );
    }
}
