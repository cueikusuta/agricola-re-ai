// E053 ボアスピア (Boar Spear) - per-card definition (Issue #3364).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::{Animal, Good, Player};

/// Returns the CardDefinition for E053 ボアスピア (Boar Spear).
///
/// Printed contract, in own words: a minor improvement costing one wood and
/// one stone, requiring nothing, and printing one point. Each time the owner
/// gains one or more wild boars outside the breeding phase of a harvest, the
/// owner may immediately convert any subset (0..=gained) of the newly gained
/// boars into 4 food each; the converted boars bypass pasture/house
/// capacity. Authority for the wording is the spec JSON
/// (`data/bga-card-specs/E053.json`, checked against the third-party BGA
/// wiki card page and the BGA bug reports #168416 / #198628 — see the spec's
/// `bga.references`).
///
/// The card carries no typed `CardEffect`: the trigger is not a goods gain
/// (the `AfterGoodGain` vocabulary is goods-only), so the engine implements
/// the printed semantics directly. `engine::place_animals` records every boar
/// that stays a boar into `Player::boars_gained_pending_convert` (cleared at
/// the start of every work action; breeding-phase births never reach that
/// funnel), and the FinishPlacement hook in `engine/card_hooks.rs`
/// (`e053_boar_spear_offer`) offers the optional conversion once per work
/// action. The resolution (`apply_e053_boar_spear_convert` in
/// `model/pending_resume.rs`) removes the chosen boars from the owner's
/// livestock directly and pays 4 food each, so the conversion never needs
/// accommodation capacity.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E053".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
        points: 1,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// E053 ボアスピア conversion: remove `count` of the owner's wild boars from
/// their housing (pastures first, then unfenced stables, the pet slot, and
/// card-held animals) and add 4 food per removed boar. The boars were
/// already placed by the acquisition funnel, so removing them directly is
/// the printed capacity bypass — no re-placement or capacity check happens
/// here. A shortage (fewer boars on the board than `count`) is an error and
/// leaves all livestock and food unchanged.
pub(crate) fn convert_boars_to_food(player: &mut Player, count: u32) -> Result<(), String> {
    if count == 0 {
        return Ok(());
    }
    // The offer is normally resolved on a cloned game, but keep the helper's
    // own atomic-error contract even when called outside that path.
    let food = count
        .checked_mul(4)
        .and_then(|gain| player.supply.food.checked_add(gain))
        .ok_or("food count overflow")?;
    if player.animal_count(Animal::Boar) < count {
        return Err("E053 has no boar left to convert".into());
    }
    let mut next = player.clone();
    let mut remaining = count;
    // Pastures first: the ordinary acquisition plan houses gained boars there.
    for pasture in &mut next.pastures {
        if remaining == 0 {
            break;
        }
        if pasture.animal != Some(Animal::Boar) {
            continue;
        }
        let take = remaining.min(pasture.quantity);
        pasture.quantity -= take;
        remaining -= take;
        if pasture.quantity == 0 {
            pasture.animal = None;
        }
    }
    // Unfenced stables: one animal per stable cell, plus any extras.
    for cell in next.farm.iter_mut() {
        if remaining == 0 {
            break;
        }
        if cell.stable_animal != Some(Animal::Boar) {
            continue;
        }
        let take = remaining.min(cell.stable_extra);
        cell.stable_extra -= take;
        remaining -= take;
        if remaining > 0 {
            cell.stable_animal = None;
            remaining -= 1;
        }
    }
    // The pet slot keeps at most one animal.
    if remaining > 0 && next.pet == Some(Animal::Boar) {
        next.pet = None;
        remaining -= 1;
    }
    // Card-held boars last.
    while remaining > 0 {
        let Some(card_id) = next
            .card_animal_holdings
            .iter()
            .find(|holding| holding.animals.contains(&Animal::Boar))
            .map(|holding| holding.card_id.clone())
        else {
            break;
        };
        crate::card_animal_hold::remove_one(&mut next, &card_id, Animal::Boar)?;
        remaining -= 1;
    }
    if remaining > 0 {
        return Err("E053 has no boar left to convert".into());
    }
    next.supply.food = food;
    *player = next;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, card_definition as registered_definition, card_set_for_game,
        CardDefinition, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, AnimalPlan, Detail};
    use crate::model::{Config, Game, Pasture, Space, Tile};
    use crate::pending::{PendingResolution, Transition};
    use crate::registry::build_default_registry;
    use serde_json::json;

    const ID: &str = "E053";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E053.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E053.json"
    ));

    fn config(players: usize, seed: u64) -> Config {
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        }
    }

    /// Two-player game with E053 already in seat 0's played area (the
    /// contract's `card_played: true`), a 2-cell pasture on cells 1-2 for the
    /// gained boars, and the Pig Market round card revealed.
    fn game_with_e053(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "E053 must be registered in the 2-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            config(2, seed),
            set,
            hands,
            0,
        )
        .expect("valid card game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let owner = &mut game.public.players[0];
        owner.played_cards.retain(|id| id != ID);
        owner.played_cards.push(ID.to_owned());
        owner.card_points += card_definition().points;
        // Pasture id 0 on farm cells 1-2 (capacity 4, no stables), fenced
        // along its whole border so the farm invariants hold.
        let owner = &mut game.public.players[0];
        owner.farm[1].tile = Tile::Pasture { id: 0 };
        owner.farm[2].tile = Tile::Pasture { id: 0 };
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: None,
            quantity: 0,
        });
        owner.fences.extend(crate::model::pasture_border(&[1, 2]));
        // Revealing Pig Market must keep Game::validate's invariants
        // (revealed.len() == round and an exact revealed/hidden partition of
        // the 14 round cards), or validate rejects the setup with
        // "round/revealed count mismatch" (E130 fixture pattern).
        if !game.public.revealed.contains(&crate::model::RoundCard::PigMarket) {
            game.public.revealed.push(crate::model::RoundCard::PigMarket);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
        game
    }

    /// A boar-market plan that houses `n` boars in pasture 0.
    fn boar_plan(n: u32) -> AnimalPlan {
        AnimalPlan {
            animal: Animal::Boar,
            to_pastures: vec![(0, n)],
            to_stables: vec![],
            pet: false,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        }
    }

    fn pig_market_action(n: u32) -> Action {
        Action {
            space: Space::PigMarket,
            detail: Detail::Animals(boar_plan(n)),
        }
    }

    fn assert_e053_offer(transition: &Transition) -> serde_json::Value {
        let Transition::Paused(offer) = transition else {
            panic!("the E053 owner should be offered the boar conversion");
        };
        assert_eq!(offer.player, 0);
        assert!(
            offer.is_e053_boar_spear_offer(),
            "unexpected pending kind {:?}",
            offer.kind
        );
        let crate::pending::PendingKind::Custom { payload, .. } = &offer.kind else {
            panic!("E053 offers a Custom optional decision");
        };
        payload.get("max_boars").cloned().expect("max_boars")
    }

    /// E053-convert: gain 1 wild boar from the Boar Market and convert it.
    #[test]
    fn e053_convert_gained_boar_to_four_food() {
        let mut game = game_with_e053(0xE053);
        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        let food_before = game.public.players[0].supply.food;

        let transition = game
            .apply_with_decisions(pig_market_action(1))
            .expect("the pig market use must be legal");
        assert_eq!(assert_e053_offer(&transition), json!(1));
        assert_eq!(
            game.public.players[0].animal_count(Animal::Boar),
            1,
            "the gained boar is housed before the conversion"
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"count": 1}),
            })
            .expect("converting one boar must resume");
        assert!(matches!(transition, Transition::Completed));
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before + 4, "4 food per boar");
        assert_eq!(owner.animal_count(Animal::Boar), 0, "the boar is gone");
        assert!(owner.pastures[0].animal.is_none());
        assert!(!game.has_pending());
        game.validate().unwrap();
    }

    #[test]
    fn e053_c089_stable_conversion_can_remove_all_new_boars() {
        let set = card_set_for_game(2, true);
        let mut hands = vec![vec!["C089".to_owned(), ID.to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID && card.id != "C089");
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
                players: 2,
                seed: 0xE0533,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, space, detail| {
            game.apply(Action { space, detail }).unwrap();
        };
        // R1: get the wood for C089's real on-play stable construction.
        work(&mut game, Space::Forest, Detail::None);
        work(&mut game, Space::ClayPit, Detail::None);
        work(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C089".into(),
            },
        );
        work(&mut game, Space::ReedBank, Detail::None);
        assert_eq!(game.public.round, 2);
        let cell = game.public.players[0]
            .c089_chosen_stable_cell()
            .expect("the actual Lessons play built a stable");
        assert_eq!(game.public.players[0].unfenced_stable_cell_capacity(cell), 3);

        // R2: ResourceMarket provides the stone, and remaining Forest wood
        // pays for E053. MeetingPlace keeps seat 0 as the next start player.
        work(&mut game, Space::ResourceMarket, Detail::None);
        work(&mut game, Space::DayLaborer, Detail::None);
        work(
            &mut game,
            Space::MeetingPlace,
            Detail::PlayMinor { card_id: ID.into() },
        );
        work(&mut game, Space::Fishing, Detail::None);
        assert!(game.public.players[0].played_cards.iter().any(|id| id == ID));

        // Wait for three naturally accumulated boars, without taking animals
        // or editing the round deck, supply, or worker ledger.
        while game
            .public
            .animal_accumulations
            .get(&Space::PigMarket)
            .copied()
            .unwrap_or(0)
            < 3
        {
            assert!(game.public.round < 14);
            assert_eq!(game.public.active_player, 0);
            work(&mut game, Space::DayLaborer, Detail::None);
            work(&mut game, Space::Forest, Detail::None);
            work(&mut game, Space::Fishing, Detail::None);
            work(&mut game, Space::ClayPit, Detail::None);
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.animal_accumulations[&Space::PigMarket], 3);
        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::PigMarket,
                detail: Detail::Animals(AnimalPlan {
                    animal: Animal::Boar,
                    to_pastures: vec![],
                    to_stables: vec![cell, cell, cell],
                    pet: false,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            })
            .expect("the C089 stable can house three boars");
        assert_eq!(assert_e053_offer(&transition), json!(3));
        assert_eq!(game.public.players[0].farm[cell].stable_extra, 2);
        for count in 0..=3u32 {
            let mut branch = game.clone();
            let result = branch.resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"count": count}),
            });
            assert!(matches!(result, Ok(Transition::Completed)));
            let owner = &branch.public.players[0];
            assert_eq!(owner.animal_count(Animal::Boar), 3 - count);
            assert_eq!(owner.supply.food, food_before + count * 4);
            assert_eq!(owner.farm[cell].stable_extra, (3 - count).saturating_sub(1));
            assert_eq!(
                owner.farm[cell].stable_animal,
                (count < 3).then_some(Animal::Boar)
            );
            branch.validate().unwrap();
            let loaded = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(loaded.public, branch.public);
        }
    }

    #[test]
    fn e053_conversion_helper_rejects_shortage_and_food_overflow_atomically() {
        let mut owner = Player::new(0, 0);
        owner.farm[1].stable = true;
        owner.farm[1].stable_animal = Some(Animal::Boar);
        let before = owner.clone();
        assert!(convert_boars_to_food(&mut owner, 2).is_err());
        assert_eq!(owner, before);
        owner.supply.food = u32::MAX;
        let before = owner.clone();
        assert!(convert_boars_to_food(&mut owner, 1).is_err());
        assert_eq!(owner, before);
    }

    /// E053-multi-boar-partial: gain 2 boars, convert 1, keep 1.
    #[test]
    fn e053_multi_boar_partial_conversion() {
        let mut game = game_with_e053(0xE0531);
        game.public.animal_accumulations.insert(Space::PigMarket, 2);
        let food_before = game.public.players[0].supply.food;

        let transition = game
            .apply_with_decisions(pig_market_action(2))
            .expect("the pig market use must be legal");
        assert_eq!(assert_e053_offer(&transition), json!(2));
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 2);

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"count": 1}),
            })
            .expect("the partial conversion must resume");
        assert!(matches!(transition, Transition::Completed));
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before + 4);
        assert_eq!(owner.animal_count(Animal::Boar), 1, "one boar stays");
        assert_eq!(owner.pastures[0].quantity, 1);
        assert!(!game.has_pending());
        game.validate().unwrap();
    }

    /// E053-card-source-boar: a boar granted by a card effect (OnPlayGainAnimal,
    /// the C083 vocabulary) is convertible too.
    #[test]
    fn e053_card_effect_boar_is_convertible() {
        let mut set = card_set_for_game(2, true);
        let synth = CardDefinition {
            use_limit: None,
            id: "SYNTH_BOAR".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayGainAnimal {
                animal: Animal::Boar,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        };
        set.definitions.push(synth);
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        // Seat 0 must start with exactly seven minor improvements: the fill
        // loop above already gave it seven, so swap one pool minor for the
        // synthetic boar-granting card instead of adding an eighth.
        hands[0].pop();
        hands[0].push("SYNTH_BOAR".to_owned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            config(2, 0xE0532),
            set,
            hands,
            0,
        )
        .expect("valid card game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let owner = &mut game.public.players[0];
        owner.played_cards.retain(|id| id != ID);
        owner.played_cards.push(ID.to_owned());
        owner.card_points += card_definition().points;
        owner.farm[1].tile = Tile::Pasture { id: 0 };
        owner.farm[2].tile = Tile::Pasture { id: 0 };
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![1, 2],
            animal: None,
            quantity: 0,
        });
        owner.fences.extend(crate::model::pasture_border(&[1, 2]));

        let food_before = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "SYNTH_BOAR".to_owned(),
                },
            })
            .expect("playing the synthetic boar-granting minor must be legal");
        assert_eq!(assert_e053_offer(&transition), json!(1));
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 1);

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"count": 1}),
            })
            .expect("the conversion must resume");
        assert!(matches!(transition, Transition::Completed));
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before + 4);
        assert_eq!(owner.animal_count(Animal::Boar), 0);
        assert!(!game.has_pending());
        game.validate().unwrap();
    }

    /// E053-harvest-breeding: a boar born during the harvest breeding phase
    /// cannot be converted — no offer opens and nothing changes.
    #[test]
    fn e053_harvest_breeding_birth_is_not_convertible() {
        use crate::breeding::BreedingPlan;
        use crate::harvest::FeedingPlan;

        let mut game = game_with_e053(0xE0533);
        game.public.round = 4;
        let owner = &mut game.public.players[0];
        owner.pastures[0].animal = Some(Animal::Boar);
        owner.pastures[0].quantity = 2; // boar breeding threshold
        owner.supply.food = 4;
        for other in game.public.players.iter_mut().skip(1) {
            other.supply.food = 4;
        }

        let feeding = vec![FeedingPlan::default(); 2];
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        assert_eq!(breeding[0].births.len(), 1, "the pair breeds one boar");
        let food_before = game.public.players[0].supply.food;

        game.harvest(&feeding, &breeding).expect("harvest with breeding");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.animal_count(Animal::Boar),
            3,
            "the breeding birth adds one boar"
        );
        assert_eq!(
            owner.supply.food,
            food_before - 4,
            "only the feeding cost (2 adults x 2 food); no E053 conversion"
        );
        assert_eq!(owner.boars_gained_pending_convert, 0);
        assert!(!game.has_pending(), "no conversion offer during breeding");
    }

    /// The printed 「〜してもよい」 conversion may be declined (count 0).
    #[test]
    fn e053_declined_conversion_keeps_the_boars() {
        let mut game = game_with_e053(0xE0534);
        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        let food_before = game.public.players[0].supply.food;

        let transition = game
            .apply_with_decisions(pig_market_action(1))
            .expect("the pig market use must be legal");
        assert_eq!(assert_e053_offer(&transition), json!(1));

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"count": 0}),
            })
            .expect("declining the conversion must resume");
        assert!(matches!(transition, Transition::Completed));
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before, "no food from a decline");
        assert_eq!(owner.animal_count(Animal::Boar), 1, "the boar stays");
        assert!(!game.has_pending());
        game.validate().unwrap();
    }

    #[test]
    fn e053_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1), (Good::Stone, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects, Vec::<crate::cards::CardEffect>::new());

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E053 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "ボアスピア");
        assert_eq!(spec["identity"]["name_en"], "Boar Spear");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                { "good": "wood", "amount": 1 },
                { "good": "stone", "amount": 1 }
            ])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E053 contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids);
        assert_eq!(
            case_ids,
            vec![
                "E053-convert",
                "E053-multi-boar-partial",
                "E053-card-source-boar",
                "E053-harvest-breeding"
            ]
        );
        assert_eq!(contract["cases"][0]["expected"]["food_delta"], 4);
        assert_eq!(contract["cases"][0]["expected"]["boar_delta"], -1);
        assert_eq!(contract["cases"][1]["expected"]["food_delta"], 4);
        assert_eq!(contract["cases"][1]["expected"]["boar_delta"], -1);
        assert_eq!(contract["cases"][2]["expected"]["food_delta"], 4);
        assert_eq!(contract["cases"][2]["expected"]["boar_delta"], -1);
        assert_eq!(contract["cases"][3]["expected"]["food_delta"], 0);
        assert_eq!(contract["cases"][3]["expected"]["boar_delta"], 0);
    }

    #[test]
    fn e053_is_collected_and_registered_by_the_per_card_chain() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert_eq!(
            card_set_for_game(2, true).definition(ID),
            Some(&card_definition())
        );

        let registry = build_default_registry().expect("default registry builds");
        let card_id = registry.card_id(ID).expect("E053 has a CardId");
        assert!(card_id.is_valid(), "E053's CardId is a valid card id");
        let card = registry.get_by_external(ID).expect("E053 is registered");
        assert_eq!(card.to_card_definition(), card_definition());
        assert_eq!(registered_definition(ID).as_ref(), Some(&card_definition()));
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E053 must join the {players}-player deal pool"
            );
        }
    }
}
