// B140 農場労働者 (Farmyard Worker) - per-card definition (Issue #3713).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, row 309):
//   各労働フェイズで、農場スペースのいずれかに新たな品物（あなたのストックや農場
//   以外から取ったもの）を1つ以上新たに置いたら、そのフェイズの終わりに食料2を得る。
//   （家畜の移動などは含まない）
// Each work phase, if you place at least 1 new good (taken from your supply or
// from outside your farm) on one of your farmyard spaces, you get 2 food at the
// end of that phase. (Animal moves do not count.)
//
// Cost: none (ledger cost none). Points: 0. Occupation, no player-count guard.
//
// Rules ruling (spec `review.status: needs_resolution`, because the spec
// predicate `farmyard_goods_placed_this_phase` is not in the engine vocabulary).
// Sources, all UNOFFICIAL community references, cross-checked against the
// printed ledger text above:
//   - Unofficial Compendium v4.1 (Agricola card compendium, scribd)
//   - PlayAgricola card id 8093
//   - BoardGameGeek thread 2938744 "Difference between farm and farmyard"
// English working text used: "At the end of each work phase in which you placed
// at least 1 good on 1 of your farmyard spaces, you get 2 food."
// Implementation decision: a "good" placed on the farmyard means a crop sown
// on a farm field, or an animal newly placed from supply / acquired by a
// worker action onto a pasture, stable or the house pet slot. Animal moves
// between farmyard spaces, tiles, stables, fences and card-local zones do not
// count. The engine counts these in `engine::record_work_phase_commit` as a
// before/after diff of `Player::farmyard_goods_count` over each worker-action
// commit, so harvest-time and round-event placements are never counted.
//
// Timing: spec trigger `after_work_phase`, fired from `EventKind::WorkPhaseEnd`
// (before the harvest). The gain is `EndOfWorkPhaseGainIfFarmyardGoodPlaced`,
// gated by `Player::work_phase_farmyard_goods_placed >= 1`, which is cleared at
// every round start.
//
// Test contract: the `tests` module below (B140 scenario tests).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for B140 農場労働者 (Farmyard Worker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B140".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced {
            good: Good::Food,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{all_per_card_definitions, verified_basic_card_set, CardEffect, CardKind};
    use crate::engine::{sow, Plant};
    use crate::model::{Animal, Config, Crop, Game, Good, Space, Tile};
    use crate::registry::{build_default_registry, EventKind};

    fn b140_game() -> Game {
        // The B140 test set: the verified 2-player set plus B140. B140 is not
        // in the deal pool (its review is `needs_resolution`), so it is added
        // explicitly, as the B081 scenario tests do.
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 140,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("B140 scenario game setup");
        game.start_round().expect("round 1 start");
        game
    }

    #[test]
    fn b140_definition_matches_the_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, "B140");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        let effect = &card.effects[0];
        assert!(matches!(
            effect,
            CardEffect::EndOfWorkPhaseGainIfFarmyardGoodPlaced { good: Good::Food, amount: 2 }
        ));
    }

    #[test]
    fn b140_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B140"));
        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id("B140")
            .expect("B140 must be registered in the default registry");
        assert!(registry
            .event_candidates(EventKind::WorkPhaseEnd)
            .contains(&card_id));
    }

    /// A worker action that sows one grain on a plowed field places a farmyard
    /// good, so the per-phase counter that gates B140's gain goes to 1.
    #[test]
    fn b140_counts_a_crop_sown_by_a_worker_action() {
        let mut game = b140_game();
        game.public.players[0].supply.grain = 1;
        game.public.players[0]
            .plow_field()
            .expect("plow a field for the sow");
        let cell = game.public.players[0]
            .farm
            .iter()
            .position(|c| matches!(c.tile, Tile::Field { .. }))
            .expect("plowed field present");
        let before = game.public.players[0].clone();
        let planting = Plant {
            cell,
            crop: Crop::Grain,
            extra: false,
        };
        sow(&mut game.public.players[0], &[planting]).expect("sow one grain");
        game.record_work_phase_commit(0, Space::GrainUtilization, &before);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed, 1);
        assert_eq!(game.public.players[1].work_phase_farmyard_goods_placed, 0);
    }

    /// An animal newly placed in the house (a farmyard space) counts once.
    #[test]
    fn b140_counts_an_animal_placed_on_the_farmyard() {
        let mut game = b140_game();
        let before = game.public.players[0].clone();
        game.public.players[0].pet = Some(Animal::Sheep);
        game.record_work_phase_commit(0, Space::SheepMarket, &before);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed, 1);
    }

    /// Grain taken from the general supply is not a farmyard placement, so the
    /// counter stays at 0 and the B140 gain does not fire.
    #[test]
    fn b140_ignores_a_gain_that_stays_off_the_farmyard() {
        let mut game = b140_game();
        let before = game.public.players[0].clone();
        game.public.players[0].supply.grain += 1;
        game.record_work_phase_commit(0, Space::GrainSeeds, &before);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed, 0);
    }
    #[test]
    fn b140_receives_actual_a113_under_crop_without_new_occupied_field() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail};
        use crate::model::RoundCard;
        let mut set=card_set_for_game(4,true);
        if set.definition("B140").is_none() {
            set.definitions.push(card_definition());
        }
        assert!(set.definition("A113").is_some());
        let mut hands=vec![vec!["B140".to_owned(),"A113".to_owned(),"D150".to_owned()],Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!matches!(card.id.as_str(),"B140"|"A113"|"D150"));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=(1..=128).find_map(|seed| {
            let game=Game::with_cards_and_hands_with_start_player(
                Config {players:4,seed,additional_action_space_enabled:false},set.clone(),hands.clone(),0
            ).unwrap();
            (game.public.revealed.contains(&RoundCard::GrainUtilization)
             || game.hidden_round_deck.iter().rev().take(2).any(|c|*c==RoundCard::GrainUtilization)).then_some(game)
        }).unwrap();
        let cell=crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let work=|g:&mut Game,space,detail| g.apply(Action {space,detail}).unwrap();
        for (card,space,detail) in [
            ("B140",Space::Farmland,Detail::Plow {cell}),
            ("A113",Space::GrainSeeds,Detail::None),
        ] {
            work(&mut game,Space::Lessons,Detail::PlayOccupation {card_id:card.into()});
            for other in [Space::Fishing,Space::Forest,Space::ClayPit] {work(&mut game,other,Detail::None);}
            work(&mut game,space,detail);
            for other in [Space::DayLaborer,Space::ReedBank,Space::ResourceMarket] {work(&mut game,other,Detail::None);}
        }
        assert_eq!(game.public.round,3);
        work(&mut game,Space::GrainUtilization,Detail::Sow {
            plantings:vec![Plant {cell,crop:Crop::Grain,extra:false}],bake:0
        });
        for other in [Space::Fishing,Space::Forest,Space::ClayPit,Space::DayLaborer,Space::ReedBank,Space::Copse,Space::Grove] {
            work(&mut game,other,Detail::None);
        }
        assert_eq!(game.public.round,4);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        assert_eq!(game.public.players[0].farmyard_goods_count().0,1);
        assert_eq!(game.public.players[0].under_crop_overlay.get(cell),0);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
        let mut forged=game.clone();
        forged.public.players[0].work_phase_farmyard_goods_placed=1;
        assert_eq!(forged.state_hash(),game.state_hash());
        assert_eq!(forged.integrity_hash(),game.integrity_hash());
        assert!(Game::load_json(&forged.save_json().unwrap()).unwrap_err().contains("saved B140 farmyard placement receipt"));
        work(&mut game,Space::Lessons,Detail::PlayOccupation {card_id:"D150".into()});
        assert_eq!(game.public.players[0].farmyard_goods_count().0,1);
        assert_eq!(game.public.players[0].under_crop_overlay.get(cell),1);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,1);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
        for (seat,count) in [(0,0),(1,1)] {
            let mut forged=game.clone();
            forged.public.players[seat].work_phase_farmyard_goods_placed=count;
            assert_eq!(forged.state_hash(),game.state_hash());
            assert_eq!(forged.integrity_hash(),game.integrity_hash());
            assert!(Game::load_json(&forged.save_json().unwrap()).unwrap_err().contains("saved B140 farmyard placement receipt"));
        }
        for other in [Space::Fishing,Space::Forest,Space::ClayPit,Space::DayLaborer,Space::ReedBank,Space::Copse] {
            work(&mut game,other,Detail::None);
        }
        let food=game.public.players[0].supply.food;
        assert!(food>=2);
        work(&mut game,Space::Grove,Detail::None);
        assert_eq!(game.public.round,5);
        assert_eq!(game.public.players[0].supply.food,food+2-4);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        assert_eq!(game.public.players[0].under_crop_overlay.get(cell),1);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }


    #[test]
    fn b140_receives_actual_c164_sheep_on_rival_pig_market() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::model::RoundCard;
        let mut set=card_set_for_game(4,true);
        if set.definition("B140").is_none() {
            set.definitions.push(card_definition());
        }
        assert!(set.definition("C164").is_some());
        let featured=["B140","C164"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:4,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let work=|g:&mut Game,space,detail| g.apply(Action {space,detail}).unwrap();
        for round in 1..=9 {
            assert_eq!(game.public.round,round);
            assert_eq!(game.public.active_player,0);
            let target=game.public.revealed.contains(&RoundCard::PigMarket);
            let food=game.public.players[0].supply.food;
            assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
            if target {
                // The same owner using Pig Market is accounted for by the
                // normal work commit, not a second cross-seat receipt.
                let mut own=game.clone();
                let pigs=own.public.animal_accumulations[&Space::PigMarket];
                work(&mut own,Space::PigMarket,Detail::Animals(AnimalPlan::discard_all(Animal::Boar,pigs)));
                assert_eq!(own.public.players[0].pet,Some(Animal::Sheep));
                assert_eq!(own.public.players[0].work_phase_farmyard_goods_placed,1);
                assert_eq!(Game::load_json(&own.save_json().unwrap()).unwrap().public,own.public);
            }
            if round==1 {
                work(&mut game,Space::Lessons,Detail::PlayOccupation {card_id:"B140".into()});
            } else {
                work(&mut game,Space::DayLaborer,Detail::None);
            }
            if target {
                assert_eq!(game.public.active_player,1);
                assert!(game.public.players[0].pet.is_none());
                assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
                let pigs=game.public.animal_accumulations[&Space::PigMarket];
                assert!(pigs>0);
                work(&mut game,Space::PigMarket,Detail::Animals(AnimalPlan::discard_all(Animal::Boar,pigs)));
                assert_eq!(game.public.players[0].pet,Some(Animal::Sheep));
                assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,1);
                assert_eq!(game.public.players[1].work_phase_farmyard_goods_placed,0);
                assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
            } else {
                work(&mut game,Space::Forest,Detail::None);
            }
            for space in [Space::Grove,Space::Copse] {
                work(&mut game,space,Detail::None);
            }
            let (space,detail)=match round {
                1=>(Space::DayLaborer,Detail::None),
                2=>(Space::Lessons,Detail::PlayOccupation {card_id:"C164".into()}),
                _=>(Space::GrainSeeds,Detail::None),
            };
            work(&mut game,space,detail);
            for space in [Space::Fishing,Space::Hollow,Space::ClayPit] {
                work(&mut game,space,Detail::None);
            }
            if target {
                assert_eq!(game.public.round,round+1);
                let charge=if crate::model::HARVEST_ROUNDS.contains(&round) {4} else {0};
                assert_eq!(game.public.players[0].supply.food,food+2+2-charge);
                assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
                assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
                return;
            }
        }
        panic!("Pig Market must be revealed by round 9");
    }

    #[test]
    fn b140_receives_actual_c152_free_occupation_boar_on_rival_work() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        let mut set=card_set_for_game(4,true);
        if set.definition("B140").is_none() {
            set.definitions.push(card_definition());
        }
        for id in ["C152","E165"] {
            assert!(set.definition(id).is_some());
        }
        let featured=["B140","C152","E165"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:4,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let work=|g:&mut Game,space,detail| g.apply(Action {space,detail}).unwrap();
        for (space,detail,next_space,next_detail) in [
            (Space::Lessons,Detail::PlayOccupation {card_id:"B140".into()},Space::DayLaborer,Detail::None),
            (Space::DayLaborer,Detail::None,Space::Lessons,Detail::PlayOccupation {card_id:"C152".into()}),
        ] {
            work(&mut game,space,detail);
            for other in [Space::Forest,Space::Grove,Space::Copse] {work(&mut game,other,Detail::None);}
            work(&mut game,next_space,next_detail);
            for other in [Space::Fishing,Space::Hollow,Space::ClayPit] {work(&mut game,other,Detail::None);}
        }
        assert_eq!(game.public.round,3);
        work(&mut game,Space::DayLaborer,Detail::None);
        assert_eq!(game.public.active_player,1);
        let food=game.public.players[0].supply.food;
        assert!(food>=1);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        let Transition::Paused(pending)=game.apply_with_decisions(Action {space:Space::TravelingPlayers,detail:Detail::None}).unwrap()
        else {panic!("real C152 interrupt")};
        assert_eq!(pending.player,0);
        assert!(matches!(&pending.kind, PendingKind::C152PuppeteerInterrupt {..}));
        for accepted in [false,true] {
            let mut branch=game.clone();
            branch.resolve_pending_and_resume(PendingResolution::C152PuppeteerInterrupt {
                detail:accepted.then(|| Detail::PlayOccupation {card_id:"E165".into()})
            }).unwrap();
            let owner=&branch.public.players[0];
            assert_eq!(owner.pet,accepted.then_some(Animal::Boar));
            assert_eq!(owner.work_phase_farmyard_goods_placed,u32::from(accepted));
            assert_eq!(owner.supply.food,food-u32::from(accepted));
            assert_eq!(branch.public.players[1].work_phase_farmyard_goods_placed,0);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
            for space in [Space::Grove,Space::Copse,Space::GrainSeeds,Space::Fishing,Space::Hollow,Space::ClayPit] {
                work(&mut branch,space,Detail::None);
            }
            assert_eq!(branch.public.round,4);
            assert_eq!(branch.public.players[0].supply.food,food+u32::from(accepted));
            assert_eq!(branch.public.players[0].work_phase_farmyard_goods_placed,0);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
        }
    }

    #[test]
    fn b140_receives_actual_a072_extra_crop_on_existing_field() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail};
        use crate::model::{RoundCard, Tile};
        let mut set=card_set_for_game(4,true);
        if set.definition("B140").is_none() { set.definitions.push(card_definition()); }
        assert!(set.definition("A072").is_some());
        let featured=["B140","A072"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:4,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let cell=crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let work=|g:&mut Game,space,detail| g.apply(Action {space,detail}).unwrap();
        for (first,first_detail,second,second_detail) in [
            (Space::Lessons,Detail::PlayOccupation {card_id:"B140".into()},Space::MeetingPlace,Detail::PlayMinor {card_id:"A072".into()}),
            (Space::GrainSeeds,Detail::None,Space::Farmland,Detail::Plow {cell}),
            (Space::GrainUtilization,Detail::Sow {plantings:vec![Plant{cell,crop:Crop::Grain,extra:false}],bake:0},Space::DayLaborer,Detail::None),
            (Space::DayLaborer,Detail::None,Space::GrainSeeds,Detail::None),
        ] {
            work(&mut game,first,first_detail);
            for other in [Space::Forest,Space::Grove,Space::Copse] {work(&mut game,other,Detail::None);}
            work(&mut game,second,second_detail);
            for other in [Space::Fishing,Space::Hollow,Space::ClayPit] {work(&mut game,other,Detail::None);}
        }
        assert_eq!(game.public.round,5);
        assert!(matches!(game.public.players[0].farm[cell].tile,Tile::Field{crop:Some(Crop::Grain),remaining:2}));
        for round in 5..=7 {
            assert_eq!(game.public.round,round);
            let quarry=game.public.revealed.contains(&RoundCard::WesternQuarry);
            let food=game.public.players[0].supply.food;
            assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
            work(&mut game,Space::DayLaborer,Detail::None);
            for other in [Space::Forest,Space::Grove,Space::Copse] {work(&mut game,other,Detail::None);}
            let space=if quarry {Space::WesternQuarry} else {Space::GrainSeeds};
            work(&mut game,space,Detail::None);
            if quarry {
                let owner=&game.public.players[0];
                assert_eq!(owner.farmyard_goods_count().0,1);
                assert!(matches!(owner.farm[cell].tile,Tile::Field{crop:Some(Crop::Grain),remaining:3}));
                assert_eq!(owner.work_phase_farmyard_goods_placed,1);
                assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
            }
            for other in [Space::Fishing,Space::Hollow,Space::ClayPit] {work(&mut game,other,Detail::None);}
            if quarry {
                let feeding=if crate::model::HARVEST_ROUNDS.contains(&round) {4} else {0};
                assert_eq!(game.public.players[0].supply.food,food+2+2-feeding);
                assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
                assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
                return;
            }
        }
        panic!("Western quarry must be revealed by round 7");
    }

    #[test]
    fn b140_receives_actual_d112_granted_free_sow_in_work_turn() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail, FreeAction};
        use crate::model::{Improvement, RoundCard, Tile};
        let mut set=card_set_for_game(4,true);
        if set.definition("B140").is_none() { set.definitions.push(card_definition()); }
        assert!(set.definition("D112").is_some());
        let featured=["B140","D112"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:4,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let cell=crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        let work=|g:&mut Game,space,detail| g.apply(Action{space,detail}).unwrap();
        for (first,second,detail,tail) in [
            ("B140",Space::Farmland,Detail::Plow {cell},[Space::Hollow,Space::ClayPit,Space::Forest]),
            ("D112",Space::Hollow,Detail::None,[Space::ClayPit,Space::Forest,Space::ReedBank]),
        ] {
            work(&mut game,Space::Lessons,Detail::PlayOccupation {card_id:first.into()});
            for other in [Space::Fishing,Space::Copse,Space::Grove] {work(&mut game,other,Detail::None);}
            work(&mut game,second,detail);
            for other in tail {work(&mut game,other,Detail::None);}
        }
        for round in 3..=4 {
            assert_eq!(game.public.round,round);
            let major=game.public.revealed.contains(&RoundCard::MajorImprovement);
            let food=game.public.players[0].supply.food;
            if major {
                assert!(game.public.players[0].supply.clay>=2);
                work(&mut game,Space::MajorImprovement,Detail::Buy {improvement:Improvement::Fireplace2,instant_bake:0});
            } else {
                work(&mut game,Space::GrainSeeds,Detail::None);
            }
            for other in [Space::Fishing,Space::Copse,Space::Grove] {work(&mut game,other,Detail::None);}
            if major {
                assert_eq!(game.public.active_player,0);
                assert!(game.public.players[0].granted_actions.iter().any(|grant|grant.kind=="sow"&&grant.source_card=="D112"));
                assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
                let quota=game.public.workers_placed.clone();
                let grain=game.public.players[0].supply.grain;
                game.apply_free(0,FreeAction::Sow {plantings:vec![Plant {cell,crop:Crop::Grain,extra:false}]}).unwrap();
                assert_eq!(game.public.workers_placed,quota);
                let owner=&game.public.players[0];
                assert_eq!(owner.supply.grain,grain-1);
                assert!(matches!(owner.farm[cell].tile,Tile::Field{crop:Some(Crop::Grain),remaining:3}));
                assert_eq!(owner.work_phase_farmyard_goods_placed,1);
                assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
            }
            work(&mut game,Space::DayLaborer,Detail::None);
            for other in [Space::ClayPit,Space::Forest,Space::Hollow] {work(&mut game,other,Detail::None);}
            if major {
                let meals=if crate::model::HARVEST_ROUNDS.contains(&round) {4} else {0};
                assert_eq!(game.public.players[0].supply.food,food+2+2-meals);
                assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
                assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
                return;
            }
        }
        panic!("Major Improvement must be revealed by round 4");
    }

    #[test]
    fn b140_counts_c069_new_vegetable_even_as_total_crop_count_falls() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail, FreeAction, AnytimePayload};
        let mut set=card_set_for_game(3,true);
        if set.definition("B140").is_none() { set.definitions.push(card_definition()); }
        assert!(set.definition("C069").is_some());
        let featured=["B140","C069"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config { players:3, seed:19, additional_action_space_enabled:false },
            set,hands,0,
        ).unwrap();
        let field=crate::sow_hooks::valid_plow_sites_for_player(&game.public.players[0])[0];
        for (seat,space,detail) in [
            (0,Space::Lessons,Detail::PlayOccupation {card_id:"B140".into()}),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
            (0,Space::MeetingPlace,Detail::PlayMinor {card_id:"C069".into()}),
            (1,Space::DayLaborer,Detail::None),(2,Space::ClayPit,Detail::None),
            (0,Space::Farmland,Detail::Plow {cell:field}),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
            (0,Space::GrainSeeds,Detail::None),
            (1,Space::DayLaborer,Detail::None),(2,Space::ClayPit,Detail::None),
            (0,Space::GrainUtilization,Detail::Sow {plantings:vec![Plant {cell:field,crop:Crop::Grain,extra:false}],bake:0}),
            (1,Space::Fishing,Detail::None),(2,Space::Forest,Detail::None),
            (0,Space::DayLaborer,Detail::None),
            (1,Space::ClayPit,Detail::None),(2,Space::Hollow,Detail::None),
        ] {
            assert_eq!(game.public.active_player,seat);
            let round=game.public.round;
            game.apply(Action {space,detail}).unwrap_or_else(|err|panic!("round {round}, seat {seat}, {space:?}: {err}"));
        }
        assert_eq!(game.public.round,4);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        assert_eq!(game.public.players[0].farm[field].tile,Tile::Field {crop:Some(Crop::Grain),remaining:3});
        let action=FreeAction::CardAnytime {card_id:"C069".into(),effect_index:0,
            payload:AnytimePayload::FieldGrainToVegetable {field}};
        let workers=game.public.workers_placed.clone();
        let mut accepted=game.clone();
        assert!(accepted.legal_anytime_actions(0).contains(&action));
        accepted.apply_free(0,action.clone()).unwrap();
        assert_eq!(accepted.public.workers_placed,workers);
        assert_eq!(accepted.public.players[0].farm[field].tile,Tile::Field {crop:Some(Crop::Vegetable),remaining:1});
        assert_eq!(accepted.public.players[0].work_phase_farmyard_goods_placed,1);
        assert!(accepted.apply_free(0,action).is_err());
        assert_eq!(accepted.public.players[0].work_phase_farmyard_goods_placed,1);
        for branch in [&mut game,&mut accepted] {
            for (seat,space) in [(0,Space::DayLaborer),(1,Space::Forest),(2,Space::ReedBank),(0,Space::Fishing),(1,Space::ClayPit),(2,Space::Hollow)] {
                assert_eq!(branch.public.active_player,seat);
                branch.apply(Action {space,detail:Detail::None}).unwrap();
            }
            assert_eq!(branch.public.round,5);
            assert_eq!(branch.public.players[0].work_phase_farmyard_goods_placed,0);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
        }
        assert_eq!(accepted.public.players[0].supply.food,game.public.players[0].supply.food+2);
    }


    #[test]
    fn b140_counts_b083_actual_card_stack_animal_not_food() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail, FreeAction, AnytimePayload};
        let mut set=card_set_for_game(3,true);
        if set.definition("B140").is_none() { set.definitions.push(card_definition()); }
        assert!(set.definition("B083").is_some());
        let featured=["B140","B083"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:3,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let work=|g:&mut Game,seat,space,detail| {
            assert_eq!(g.public.active_player,seat);
            let round=g.public.round;
            g.apply(Action {space,detail}).unwrap_or_else(|err|panic!("round {round}, seat {seat}, {space:?}: {err}"));
        };
        for (seat,space,detail) in [
            (0,Space::Lessons,Detail::PlayOccupation {card_id:"B140".into()}),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
            (0,Space::ClayPit,Detail::None),
            (1,Space::DayLaborer,Detail::None),(2,Space::Grove,Detail::None),
            (0,Space::ClayPit,Detail::None),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
            (0,Space::MeetingPlace,Detail::PlayMinor {card_id:"B083".into()}),
            (1,Space::DayLaborer,Detail::None),(2,Space::Grove,Detail::None),
            (0,Space::ClayPit,Detail::None),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
        ] {work(&mut game,seat,space,detail);}
        assert_eq!(game.public.round,3);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        let action=FreeAction::CardAnytime {card_id:"B083".into(),effect_index:1,payload:AnytimePayload::Simple};
        let workers=game.public.workers_placed.clone();
        let food=game.public.players[0].supply.food;
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0,action.clone()).unwrap();
        assert_eq!(game.public.workers_placed,workers);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep),1);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,1);
        work(&mut game,0,Space::DayLaborer,Detail::None);
        work(&mut game,1,Space::ReedBank,Detail::None);
        work(&mut game,2,Space::Grove,Detail::None);
        assert_eq!(game.public.round,4);
        assert_eq!(game.public.players[0].supply.food,food+2+2);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        work(&mut game,0,Space::ClayPit,Detail::None);
        work(&mut game,1,Space::Forest,Detail::None);
        work(&mut game,2,Space::Fishing,Detail::None);
        let food=game.public.players[0].supply.food;
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0,action).unwrap();
        assert_eq!(game.public.players[0].supply.food,food+1);
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        work(&mut game,0,Space::DayLaborer,Detail::None);
        work(&mut game,1,Space::ReedBank,Detail::None);
        work(&mut game,2,Space::Grove,Detail::None);
        assert_eq!(game.public.round,5);
        assert_eq!(game.public.players[0].supply.food,food+1+2-4);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep),1);
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }


    #[test]
    fn b140_counts_b104_new_boar_not_vegetable_payment_outcome() {
        use crate::action_timing_ops::FarmAnimalExchangeChoice;
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail, FreeAction, AnytimePayload, AnimalLocation, AnimalPlan};
        let mut set=card_set_for_game(3,true);
        if set.definition("B140").is_none() { set.definitions.push(card_definition()); }
        assert!(set.definition("B104").is_some());
        let featured=["B140","B104"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:3,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let work=|g:&mut Game,seat,space,detail| {
            assert_eq!(g.public.active_player,seat);
            let round=g.public.round;
            g.apply(Action {space,detail}).unwrap_or_else(|err|panic!("round {round}, seat {seat}, {space:?}: {err}"));
        };
        for (seat,space,detail) in [
            (0,Space::Lessons,Detail::PlayOccupation {card_id:"B140".into()}),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
            (0,Space::DayLaborer,Detail::None),
            (1,Space::ClayPit,Detail::None),(2,Space::Grove,Detail::None),
            (0,Space::Lessons,Detail::PlayOccupation {card_id:"B104".into()}),
            (1,Space::Forest,Detail::None),(2,Space::Fishing,Detail::None),
            (0,Space::DayLaborer,Detail::None),
            (1,Space::ClayPit,Detail::None),(2,Space::Grove,Detail::None),
            (0,Space::DayLaborer,Detail::None),
            (1,Space::Forest,Detail::None),(2,Space::ClayPit,Detail::None),
            (0,Space::Fishing,Detail::None),
            (1,Space::Grove,Detail::None),(2,Space::Hollow,Detail::None),
        ] {work(&mut game,seat,space,detail);}
        assert_eq!(game.public.round,4);
        let sheep=game.public.animal_accumulations[&Space::SheepMarket];
        assert!(sheep>=1);
        let mut plan=AnimalPlan::discard_all(Animal::Sheep,sheep-1);
        plan.pet=true;
        work(&mut game,0,Space::SheepMarket,Detail::Animals(plan));
        work(&mut game,1,Space::Forest,Detail::None);
        work(&mut game,2,Space::Fishing,Detail::None);
        work(&mut game,0,Space::DayLaborer,Detail::None);
        work(&mut game,1,Space::ClayPit,Detail::None);
        work(&mut game,2,Space::Grove,Detail::None);
        assert_eq!(game.public.round,5);
        assert_eq!(game.public.players[0].pet,Some(Animal::Sheep));
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        let food=game.public.players[0].supply.food;
        for animal in [false,true] {
            let mut branch=game.clone();
            let action=FreeAction::CardAnytime {card_id:"B104".into(),effect_index:0,
                payload:AnytimePayload::FarmAnimalExchange(FarmAnimalExchangeChoice {
                    source:AnimalLocation::Pet,option:if animal {0}else{1},
                    destination:animal.then_some(AnimalLocation::Pet),
                })};
            assert!(branch.legal_anytime_actions(0).contains(&action));
            branch.apply_free(0,action).unwrap();
            assert_eq!(branch.public.players[0].pet,animal.then_some(Animal::Boar));
            assert_eq!(branch.public.players[0].work_phase_farmyard_goods_placed,u32::from(animal));
            work(&mut branch,0,Space::DayLaborer,Detail::None);
            work(&mut branch,1,Space::Forest,Detail::None);
            work(&mut branch,2,Space::Hollow,Detail::None);
            let catch=branch.public.accumulations[&Space::Fishing];
            work(&mut branch,0,Space::Fishing,Detail::None);
            work(&mut branch,1,Space::ClayPit,Detail::None);
            work(&mut branch,2,Space::Grove,Detail::None);
            assert_eq!(branch.public.players[0].supply.food,food+2+catch+2*u32::from(animal));
            assert_eq!(branch.public.round,6);
            assert_eq!(branch.public.players[0].work_phase_farmyard_goods_placed,0);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
        }
    }


    #[test]
    fn b140_counts_c050_actual_cattle_after_two_animals_paid() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail, FreeAction, AnytimePayload, AnimalLocation, AnimalPlan};
        let mut set=card_set_for_game(3,true);
        if set.definition("B140").is_none() { set.definitions.push(card_definition()); }
        assert!(set.definition("C050").is_some());
        let featured=["B140","C050"];
        let mut hands=vec![featured.map(str::to_owned).to_vec(),Vec::new(),Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:3,seed:19,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let work=|g:&mut Game,seat,space,detail| {
            assert_eq!(g.public.active_player,seat);
            let round=g.public.round;
            g.apply(Action {space,detail}).unwrap_or_else(|err|panic!("round {round}, seat {seat}, {space:?}: {err}"));
        };
        let round=|g:&mut Game,first:(Space,Detail),second:(Space,Detail)| {
            work(g,0,first.0,first.1);
            work(g,1,Space::Fishing,Detail::None);
            work(g,2,Space::ClayPit,Detail::None);
            work(g,0,second.0,second.1);
            work(g,1,Space::Grove,Detail::None);
            work(g,2,Space::Hollow,Detail::None);
        };
        round(&mut game,(Space::Lessons,Detail::PlayOccupation{card_id:"B140".into()}),(Space::Forest,Detail::None));
        round(&mut game,(Space::Forest,Detail::None),(Space::DayLaborer,Detail::None));
        round(&mut game,(Space::Forest,Detail::None),(Space::FarmExpansion,Detail::Build {rooms:vec![],stables:vec![2,3,4]}));
        assert_eq!(game.public.round,4);
        let sheep=game.public.animal_accumulations[&Space::SheepMarket];
        let mut plan=AnimalPlan::discard_all(Animal::Sheep,sheep-1);
        plan.pet=true;
        round(&mut game,(Space::Forest,Detail::None),(Space::SheepMarket,Detail::Animals(plan)));
        round(&mut game,(Space::Forest,Detail::None),(Space::DayLaborer,Detail::None));
        round(&mut game,(Space::Forest,Detail::None),(Space::Fencing,Detail::Fence {pastures:vec![vec![6],vec![7],vec![8]]}));
        round(&mut game,(Space::MeetingPlace,Detail::PlayMinor {card_id:"C050".into()}),(Space::DayLaborer,Detail::None));
        while !game.public.animal_accumulations.contains_key(&Space::PigMarket) {
            assert!(game.public.round<=9);
            round(&mut game,(Space::Forest,Detail::None),(Space::DayLaborer,Detail::None));
        }
        let boar=game.public.animal_accumulations[&Space::PigMarket];
        let mut plan=AnimalPlan::discard_all(Animal::Boar,boar-1);
        plan.to_stables=vec![2];
        round(&mut game,(Space::PigMarket,Detail::Animals(plan)),(Space::DayLaborer,Detail::None));
        assert_eq!(game.public.players[0].pet,Some(Animal::Sheep));
        assert_eq!(game.public.players[0].farm[2].stable_animal,Some(Animal::Boar));
        assert_eq!(game.public.players[0].work_phase_farmyard_goods_placed,0);
        let food=game.public.players[0].supply.food;
        let action=game.legal_anytime_actions(0).into_iter().find(|a|matches!(a,
            FreeAction::CardAnytime {card_id,payload:AnytimePayload::StableYard {sheep_trade,..},..}
                if card_id=="C050" && sheep_trade.destination==Some(AnimalLocation::Pet)
        )).expect("native sheep+boar exchange");
        let mut accepted=game.clone();
        accepted.apply_free(0,action.clone()).unwrap();
        assert_eq!(accepted.public.players[0].pet,Some(Animal::Cattle));
        assert_eq!(accepted.public.players[0].animal_count(Animal::Sheep),0);
        assert_eq!(accepted.public.players[0].animal_count(Animal::Boar),0);
        assert_eq!(accepted.public.players[0].work_phase_farmyard_goods_placed,1);
        assert!(accepted.apply_free(0,action).is_err());
        for branch in [&mut game,&mut accepted] {
            round(branch,(Space::Forest,Detail::None),(Space::DayLaborer,Detail::None));
            assert_eq!(branch.public.players[0].work_phase_farmyard_goods_placed,0);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public,branch.public);
        }
        assert!(game.public.players[0].supply.food<=food+2);
        assert_eq!(accepted.public.players[0].supply.food,game.public.players[0].supply.food+2);
    }

    #[test]
    fn b140_counts_only_actual_c104_collector_farm_animal() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        let mut set = card_set_for_game(4, true);
        if set.definition("B140").is_none() {
            set.definitions.push(card_definition());
        }
        let featured = ["B140", "C104"];
        assert!(featured.iter().all(|id| set.definition(id).is_some()));
        let mut hands = vec![
            featured.map(str::to_owned).to_vec(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for hand in &mut hands {
                let have = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(pool.by_ref().take(7 - have).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3722,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |g: &mut Game, seat, space, detail| {
            assert_eq!(g.public.active_player, seat);
            g.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=2 {
            work(
                &mut game,
                0,
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: (if round == 1 { "B140" } else { "C104" }).into(),
                },
            );
            for (seat, space) in [(1, Space::Forest), (2, Space::Grove), (3, Space::Copse)] {
                work(&mut game, seat, space, Detail::None);
            }
            if round == 2 {
                break;
            }
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            for (seat, space) in [(1, Space::Fishing), (2, Space::ClayPit), (3, Space::Hollow)] {
                work(&mut game, seat, space, Detail::None);
            }
        }
        let before = &game.public.players[0];
        assert_eq!(game.public.round, 2);
        assert_eq!(before.work_phase_farmyard_goods_placed, 0);
        assert_eq!(before.pet, None);
        let food = before.supply.food;
        for animal in [false, true] {
            let mut branch = game.clone();
            // Both selections gain food and the same four construction
            // resources. The sixth good is grain or a farmyard sheep.
            let mask = if animal { 159 } else { 63 };
            let option = (0..210)
                .find(|&index| {
                    crate::cards::per_card_generated::c104::selection(0, index).ok() == Some(mask)
                })
                .unwrap();
            work(
                &mut branch,
                0,
                Space::Collector,
                Detail::CardActionSpaceChoice { option },
            );
            assert_eq!(branch.public.players[0].pet, animal.then_some(Animal::Sheep));
            assert_eq!(
                branch.public.players[0].work_phase_farmyard_goods_placed,
                u32::from(animal)
            );
            assert_eq!(branch.public.players[0].supply.food, food + 1);
            for (seat, space) in [(1, Space::Fishing), (2, Space::ClayPit), (3, Space::Hollow)] {
                work(&mut branch, seat, space, Detail::None);
            }
            assert_eq!(branch.public.round, 3);
            assert_eq!(
                branch.public.players[0].supply.food,
                food + 1 + 2 * u32::from(animal)
            );
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap()).unwrap().public,
                branch.public
            );
        }
    }

}
