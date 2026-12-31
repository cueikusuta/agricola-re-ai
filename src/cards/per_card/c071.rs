// C071 Slurry - per-card definition (Issue #3365).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C071 `card_text`, the
// authoritative transcription):
//   In the breeding phase of each harvest, if you breed 2 or more kinds of
//   livestock, gain the "Sow" action.
//
// Identity (ledger row + data/bga-card-specs/C071.json): minor improvement,
// no cost, no prerequisites, 0 printed points, `post_play = played_area`,
// eligible at 2/3/4 players.
//
// Rule reading (recorded in docs/rule-decisions.md section 4, C071): the Sow
// executes immediately in that breeding phase (not deferred), is legal in the
// Round 14 final harvest for scoring, and only newborns actually accommodated
// count - a newborn that cannot be placed (returned to the general supply)
// does not count, and there is no cooking during the breeding phase. Sources
// are secondary (Revised Edition Unofficial Compendium v4.1 + BGA wiki);
// the printed text is the primary source and they agree with it.
//
// Vocabulary: the effect is judged inside the harvest's breeding phase, so -
// exactly like E090/E133 in this directory - the definition carries no
// CardEffect and the printed rule is resolved by the harvest engine
// (`src/harvest.rs`): after the breeding plans apply, an owner who played
// C071 and kept newborns of >=2 distinct types while a standard Sow is
// performable gets a BreedingPhase harvest-window offer with
// `HarvestFollowUpAction::Sow`; accepting sows the chosen plantings through
// the canonical `engine::sow` (see `apply_c071_sow_offer` in
// src/model/pending_resume/harvest_offers.rs).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains, so
// the definition reaches the default registry without a second `id:` literal.

use crate::breeding::{BirthDestination, BreedingPlan};
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use std::collections::BTreeSet;

/// Returns the CardDefinition for C071 (Slurry).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C071".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        // Harvest-breeding rule, resolved by the harvest engine (see the file
        // header). No CardEffect keeps the play/dispatch chain inert.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Distinct animal types among the newborns this breeding phase actually
/// keeps on the farm (pasture, unfenced stable, pet slot, card holding
/// space). A newborn returned to the general supply can never count, so the
/// phase in which only one type's newborn is accommodated does not trigger.
pub fn kept_newborn_types(plan: &BreedingPlan) -> usize {
    let types: BTreeSet<crate::model::Animal> = plan
        .births
        .iter()
        .filter(|birth| !matches!(birth.destination, BirthDestination::Discard))
        .map(|birth| birth.species)
        .collect();
    types.len()
}

/// Standard Sow also reaches the owner's eligible virtual card fields.
/// Reuse the same canonical sow validator for every quoted Plant; never
/// treat wood as grain or as a physical farmyard field.
pub(crate) fn sow_options(player: &crate::model::Player) -> Vec<crate::engine::Plant> {
    use crate::card_field::CardFieldCrop;
    use crate::engine::{card_field_sow_cell, Plant};
    let mut options=crate::on_play_real_actions::furrows_sow_options(player);
    for (index,field) in player.card_fields.iter().enumerate() {
        for (slot,existing) in field.slots.iter().enumerate() {
            if existing.is_some() {continue;}
            let cell=card_field_sow_cell(index,slot);
            for crop in &field.spec.allowed_crops {
                let Some(base)= (match crop {
                    CardFieldCrop::Grain => Some(Plant {cell,crop:crate::model::Crop::Grain,extra:false}),
                    CardFieldCrop::Vegetable => Some(Plant {cell,crop:crate::model::Crop::Vegetable,extra:false}),
                    CardFieldCrop::Wood => Plant::wood(cell),
                    CardFieldCrop::Stone => Plant::stone(cell),
                }) else {continue;};
                for extra in [false,true] {
                    if extra && player.extra_sow_crop_per_field==0 {continue;}
                    let mut planting=base.clone();
                    planting.extra=extra;
                    if crate::engine::sow(&mut player.clone(),std::slice::from_ref(&planting)).is_ok() {
                        options.push(planting);
                    }
                }
            }
        }
    }
    options
}

#[cfg(test)]
mod tests {
    use super::{card_definition, kept_newborn_types};
    use crate::breeding::{BirthChoice, BirthDestination, BreedingPlan};
    use crate::cards::{all_per_card_definitions, can_play, card_set_for_game, CardKind, CardSet, PostPlayDestination};
    use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
    use crate::model::{Animal, Config, Crop, Game, Pasture, Player, Tile};
    use crate::pending::{PendingKind, PendingResolution};

    const CARD: &str = "C071";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C071.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C071.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn c071_definition_matches_the_ledger_row() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.effects.is_empty());
    }

    #[test]
    fn c071_spec_and_contract_describe_the_same_reading() {
        assert!(SPEC.contains("\"card_id\": \"C071\""));
        assert!(SPEC.contains("\"kind\": \"minor_improvement\""));
        assert!(SPEC.contains("\"printed_points\": 0"));
        assert!(SPEC.contains("\"destination\": \"played_area\""));
        assert!(SPEC.contains("animal_types_bred_at_least"));
        assert!(TESTS.contains("\"C071-normal\""));
        assert!(TESTS.contains("\"sow_action_granted\": true"));
        assert!(TESTS.contains("\"C071-one-type-only\""));
        assert!(TESTS.contains("\"C071-no-capacity-second-type\""));
        assert!(TESTS.contains("\"sow_action_granted\": false"));
    }

    #[test]
    fn c071_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn c071_is_collected_into_the_game_card_set_at_every_count() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("C071 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    #[test]
    fn c071_needs_no_cost_and_no_round_gate() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition(CARD).expect("C071 in set");
        assert!(can_play(&set, card, &Player::new(0, 0), 1, 0), "round 1");
        assert!(can_play(&set, card, &Player::new(0, 0), 14, 0), "round 14");
    }

    // ---------------- kept-newborn type counting ----------------

    fn birth(species: Animal, destination: BirthDestination) -> BirthChoice {
        BirthChoice { species, destination }
    }

    fn plan(births: Vec<BirthChoice>) -> BreedingPlan {
        BreedingPlan {
            births,
            before_birth: None,
            e090_plows: 0,
        }
    }

    #[test]
    fn c071_counts_only_distinct_kept_newborn_types() {
        assert_eq!(kept_newborn_types(&plan(vec![])), 0);
        assert_eq!(
            kept_newborn_types(&plan(vec![birth(Animal::Sheep, BirthDestination::Pasture(0))])),
            1
        );
        assert_eq!(
            kept_newborn_types(&plan(vec![
                birth(Animal::Sheep, BirthDestination::Pasture(0)),
                birth(Animal::Boar, BirthDestination::Stable(7)),
            ])),
            2
        );
        // A discarded second type does not count (no capacity to accommodate it).
        assert_eq!(
            kept_newborn_types(&plan(vec![
                birth(Animal::Sheep, BirthDestination::Pasture(0)),
                birth(Animal::Boar, BirthDestination::Discard),
            ])),
            1
        );
        // Two newborns of the same type are still one type.
        assert_eq!(
            kept_newborn_types(&plan(vec![
                birth(Animal::Sheep, BirthDestination::Pasture(0)),
                birth(Animal::Sheep, BirthDestination::Pet),
            ])),
            1
        );
    }

    // ---------------- engine wiring ----------------

    fn game_with_c071() -> Game {
        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(
            (CardSet {
                definitions: vec![card_definition()],
            })
            .into(),
        );
        game
    }

    /// Owner with C071 in play, an empty field (cell 1) with grain in supply,
    /// and two pastures holding 2 sheep / 2 boar, so the simple breeding plan
    /// places one kept newborn of each species.
    fn owner_ready(owner: &mut Player) {
        owner.played_cards.push(CARD.to_owned());
        // Feed the family from stored food so the Grain source is never
        // consumed and both breeding pairs survive to breed.
        owner.supply.food = 4;
        owner.supply.grain = 1;
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        // Capacity 3 per pasture so each kept newborn fits in its species
        // pasture (quantity 2 + newborn). With capacity 2 the second
        // species' newborn would be returned to supply and not count.
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![6, 7, 10],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![8, 9, 11],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        for cell in [6usize, 7, 10] {
            owner.farm[cell].tile = Tile::Pasture { id: 0 };
        }
        for cell in [8usize, 9, 11] {
            owner.farm[cell].tile = Tile::Pasture { id: 1 };
        }
    }

    /// Runs the harvest. Returns true when a C071-offer decision is paused.
    fn run_harvest_paused(game: &mut Game) -> bool {
        let feeding: Vec<crate::harvest::FeedingPlan> =
            vec![Default::default(), Default::default()];
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.run_harvest_from_stage(HarvestSubStage::FieldPhase, &feeding, &breeding, None, false)
            .expect("harvest");
        matches!(
            game.pending(),
            Some(p) if matches!(&p.kind, PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id == CARD && payload.offer.stage == HarvestSubStage::BreedingPhase)
        )
    }

    fn accept_c071_sow(game: &mut Game) {
        game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Accept,
            chosen_follow_up: None,
            sites: vec![1],
        })
        .expect("C071 sow accept must resolve");
    }

    fn decline_c071_sow(game: &mut Game) {
        game.resolve_pending_and_resume(PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Decline,
            chosen_follow_up: None,
            sites: vec![],
        })
        .expect("C071 sow decline must resolve");
    }

    #[test]
    fn c071_two_kept_types_grant_and_resolve_the_sow() {
        let mut game = game_with_c071();
        owner_ready(&mut game.public.players[0]);
        assert!(run_harvest_paused(&mut game), "offer must pause");
        accept_c071_sow(&mut game);
        let owner = &game.public.players[0];
        // Both species bred and kept.
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        assert_eq!(owner.animal_count(Animal::Boar), 3);
        // The granted Sow planted the empty field with the paid grain.
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(owner.supply.grain, 0);
        assert!(game.pending().is_none(), "harvest must finish");
    }

    #[test]
    fn c071_does_not_sow_when_e058_skips_actual_breeding() {
        let mut game = game_with_c071();
        game.card_set = std::sync::Arc::new(
            (CardSet {
                definitions: vec![
                    card_definition(),
                    crate::cards::per_card_generated::e058::card_definition(),
                ],
            })
            .into(),
        );
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].played_cards.push("E058".into());
        let mut feeding = vec![crate::harvest::FeedingPlan::default(); 2];
        feeding[0].e058_skip_field_and_breeding = true;
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        assert_eq!(kept_newborn_types(&breeding[0]), 2);
        game.run_harvest_from_stage(HarvestSubStage::FieldPhase, &feeding, &breeding, None, false)
            .unwrap();
        assert!(game.pending().is_none());
        let owner = &game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 2);
        assert_eq!(owner.animal_count(Animal::Boar), 2);
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn c071_declining_the_granted_sow_plants_nothing() {
        let mut game = game_with_c071();
        owner_ready(&mut game.public.players[0]);
        assert!(run_harvest_paused(&mut game), "offer must pause");
        decline_c071_sow(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        assert_eq!(owner.animal_count(Animal::Boar), 3);
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(owner.supply.grain, 1);
        assert!(game.pending().is_none(), "harvest must finish");
    }

    #[test]
    fn c071_one_type_only_does_not_grant_the_sow() {
        let mut game = game_with_c071();
        let owner = &mut game.public.players[0];
        owner_ready(owner);
        // Remove the boar pasture so only sheep breed.
        owner.pastures.retain(|p| p.id == 0);
        owner.farm[8].tile = Tile::Empty;
        owner.farm[9].tile = Tile::Empty;
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        let owner = &game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn c071_unaccommodated_second_type_does_not_trigger() {
        // Two sheep in unfenced stables and the pet slot taken: the boar
        // cannot breed (only 1 boar) and the sheep newborn has nowhere to go,
        // so no second type is kept and no offer opens.
        let mut game = game_with_c071();
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        owner.supply.grain = 1;
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        owner.farm[6].stable = true;
        owner.farm[6].stable_animal = Some(Animal::Sheep);
        owner.farm[7].stable = true;
        owner.farm[7].stable_animal = Some(Animal::Sheep);
        owner.pet = Some(Animal::Cattle);
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        let owner = &game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 2);
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn c071_without_the_card_does_not_grant_the_sow() {
        let mut game = game_with_c071();
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].played_cards.clear();
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        let owner = &game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        assert_eq!(owner.animal_count(Animal::Boar), 3);
        assert_eq!(
            owner.farm[1].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
    }

    #[test]
    fn c071_without_a_legal_sow_does_not_open_the_offer() {
        let mut game = game_with_c071();
        owner_ready(&mut game.public.players[0]);
        // No seed in supply: a standard Sow is not performable.
        game.public.players[0].supply.grain = 0;
        assert!(!run_harvest_paused(&mut game), "no offer may pause");
        let owner = &game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 3);
        assert_eq!(owner.animal_count(Animal::Boar), 3);
    }
    #[test]
    fn c071_explicit_crop_is_not_replaced_by_first_grain_option() {
        use crate::engine::Plant;
        let mut game=game_with_c071();
        owner_ready(&mut game.public.players[0]);
        game.public.players[0].supply.vegetable=1;
        assert!(run_harvest_paused(&mut game));
        let choice=Plant {cell:1,crop:Crop::Vegetable,extra:false};
        assert!(game.pending().unwrap().c071_sow_options().unwrap().contains(&choice));
        let before=game.save_json().unwrap();
        for bad in [vec![Plant {cell:0,crop:Crop::Vegetable,extra:false}],vec![choice.clone(),choice.clone()]] {
            assert!(game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"plantings":bad})}).is_err());
            assert_eq!(game.save_json().unwrap(),before);
        }
        game.resolve_pending_and_resume(PendingResolution::Custom {payload:serde_json::json!({"plantings":[choice]})}).unwrap();
        let owner=&game.public.players[0];
        assert_eq!(owner.supply.grain,1);
        assert_eq!(owner.supply.vegetable,0);
        assert_eq!(owner.farm[1].tile,Tile::Field {crop:Some(Crop::Vegetable),remaining:2});
    }
}