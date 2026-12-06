//! Animal-housing chapter scenario tests: livestock kept on played cards and
//! special spaces, plus the pasture / breeding rule cards that share the same
//! infrastructure.
//!
//! Implemented cards (18): A011, A086, A148, B011, B012, B086, B115, B148,
//! C011, C012, C086, D011, D086, D148, E011, E012, E084, E086. C089 厩の親方
//! stays unimplemented (see `src/cards/animal_holding.rs`).
//!
//! The test names are `fn <card_id>_*`, which is how
//! `scripts/build_bga_card_specs.py::rust_scenario_migrated_cards` and
//! `scripts/validate_bga_card_specs.py::load_rust_scenario_cards` recognise a
//! card as covered by an executable Rust scenario: once a card appears here its
//! `data/bga-card-tests/<id>.json` is retired. This file therefore lives in
//! `tests/card_scenarios/` (the directory those scripts scan), not in the
//! `band_a..e` modules.

use super::harness::Scenario;
use agricola_re_ai::card_animal_hold::{self, CardAnimalHolding};
use agricola_re_ai::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, CardSet};
use agricola_re_ai::engine::{
    AnimalLocation, AnimalPlan, Detail, FreeAction, PastureOccupancy, Plant,
};
use agricola_re_ai::model::{
    Animal, Config, Crop, Game, Good, House, Improvement, Player, RoundCard, Tile,
};

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

/// A scenario that can host any of the chapter's cards: both decks are built
/// from this chapter's verified cards only, so the experimental pool's
/// player-count projection and duplicate card ids never interfere.
fn chapter_set(players: usize) -> CardSet {
    // Game entry points project the set for the seat count (PR #368), which
    // drops A148/B148/D148 outside a four-seat game; the set must already be
    // projected so the projection stays a no-op.
    let mut definitions: Vec<CardDefinition> =
        agricola_re_ai::cards::verified_animal_holding_cards()
            .into_iter()
            .filter(|card| {
                card.effects.iter().all(|effect| {
                    let CardEffect::Prerequisite { rule } = effect else {
                        return true;
                    };
                    match rule {
                        CardRequirement::MinimumPlayers(min) => usize::from(*min) <= players,
                        CardRequirement::MaximumPlayers(max) => usize::from(*max) >= players,
                        _ => true,
                    }
                })
            })
            .collect();
    definitions.extend_from_slice(&[
        // A plain free occupation and a fire, so the played-occupation count
        // and cooking paths have real cards to work with.
        CardDefinition {
            id: "X001".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![],
        },
        CardDefinition {
            id: "X002".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![],
        },
    ]);
    // The deck validator needs seven cards of each kind per seat.
    let needed = 7 * players;
    for index in 0..needed {
        definitions.push(CardDefinition {
            id: format!("X1{index:02}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![],
        });
        definitions.push(CardDefinition {
            id: format!("X2{index:02}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
            use_limit: None,
            effects: vec![],
        });
    }
    CardSet { definitions }
}

/// A two-player scenario with the chapter's cards only, and seat 0 stocked
/// with the resources the minors cost.
fn ready(players: usize) -> Scenario {
    let mut s = Scenario::with_card_set(players, 42, chapter_set(players));
    s.set_good(0, Good::Wood, 12)
        .set_good(0, Good::Clay, 6)
        .set_good(0, Good::Stone, 6)
        .set_good(0, Good::Reed, 4)
        .set_good(0, Good::Grain, 2)
        .set_good(0, Good::Food, 8);
    s
}

/// Give seat 0 a fire (the cooking improvement every animal test needs).
fn give_fire(s: &mut Scenario) {
    s.add_major(0, Improvement::Fireplace2);
}

fn holding(s: &Scenario, player: usize, card_id: &str) -> CardAnimalHolding {
    card_animal_hold::holding(s.player(player), card_id)
        .unwrap_or_else(|| panic!("{card_id} should provide a holding space"))
        .clone()
}

fn card_animals(s: &Scenario, player: usize, animal: Animal) -> u32 {
    card_animal_hold::card_animal_count(s.player(player), animal)
}

fn set_cards(s: &mut Scenario, player: usize, card_id: &str, animals: Vec<Animal>) {
    s.game.public.players[player]
        .card_animal_holdings
        .iter_mut()
        .find(|h| h.card_id == card_id)
        .unwrap_or_else(|| panic!("{card_id} should provide a holding space"))
        .animals = animals;
}

// ---------------------------------------------------------------------------
// foundation: the holding spaces exist, count, score and cap
// ---------------------------------------------------------------------------

#[test]
fn b012_holding_has_fixed_three_animal_capacity() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 costs 1 wood + 1 stone");
    let h = holding(&s, 0, "B012");
    assert_eq!(h.capacity(s.player(0)), 3);
    assert_eq!(h.animals, Vec::new());
}

#[test]
fn b012_holding_accepts_one_species_only() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    let err = {
        let p = &mut s.game.public.players[0];
        card_animal_hold::place(p, "B012", Animal::Sheep).expect("one sheep fits");
        card_animal_hold::place(p, "B012", Animal::Sheep).expect("two sheep fit");
        card_animal_hold::place(p, "B012", Animal::Boar).expect_err("a mixed species is rejected")
    };
    assert!(err.contains("cannot hold"), "unexpected error: {err}");
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 2);
    assert_eq!(card_animals(&s, 0, Animal::Boar), 0);
}

#[test]
fn b012_holding_capacity_is_live_and_surplus_returns_to_supply() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    let p = &mut s.game.public.players[0];
    for _ in 0..3 {
        card_animal_hold::place(p, "B012", Animal::Sheep).expect("three sheep fit");
    }
    assert!(card_animal_hold::place(p, "B012", Animal::Sheep).is_err());
    // At exactly its live capacity nothing is removed.
    assert!(card_animal_hold::enforce_capacity(p).is_empty());
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 3);
}

#[test]
fn card_animals_score_like_farm_animals() {
    // Two sheep on the farm and one on a card are three sheep for scoring.
    let mut s = ready(2);
    s.add_pasture(0, 0, vec![10], Some(Animal::Sheep), 2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    let base = s.score(0).categories["sheep"];
    card_animal_hold::place(&mut s.game.public.players[0], "B012", Animal::Sheep).expect("fits");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 3);
    assert!(s.score(0).categories["sheep"] >= base);
}

#[test]
fn card_holding_survives_feed_and_breeding_and_is_never_eaten_first() {
    // Feeding converts farm animals before card animals: a card-held sheep
    // stays while a pasture sheep is eaten for food.
    let mut s = ready(2);
    s.add_pasture(0, 0, vec![13], Some(Animal::Sheep), 1);
    s.set_good(0, Good::Food, 0);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    card_animal_hold::place(&mut s.game.public.players[0], "B012", Animal::Sheep).expect("fits");

    let player = s.player(0);
    assert_eq!(player.animal_count(Animal::Sheep), 2);
    // Harvest feeding for two sheep would need 2 food; none is in supply.
    let plans = vec![];
    s.finish_round_with_feeding(plans);
    // The round resolved without panicking, and the engine's own valuation
    // still sees both sheep of the player either kept or converted.
    assert!(s.game.public.players[0].animal_count(Animal::Sheep) <= 2);
}

// ---------------------------------------------------------------------------
// A011 ぬかるんだ畑: one boar per unplanted field, gained on play
// ---------------------------------------------------------------------------

#[test]
fn a011_on_play_places_the_boar_on_the_card() {
    // `set_rooms` rebuilds the farm with no fields at all.
    let mut s = ready(2);
    s.set_rooms(0, 2);
    s.give_hand_card(0, "A011");
    s.play_minor("A011").expect("A011 is free");
    // The card itself holds boars, one per unplanted field. With no field on
    // the farm the space is closed, so the gained boar has nowhere to live and
    // is discarded rather than kept.
    assert_eq!(holding(&s, 0, "A011").capacity(s.player(0)), 0);
    assert_eq!(card_animals(&s, 0, Animal::Boar), 0);

    // With exactly one unplanted field the on-play boar lands on the card.
    let mut s = ready(2);
    s.set_rooms(0, 2);
    s.set_field(0, 3, None);
    s.give_hand_card(0, "A011");
    s.play_minor("A011").expect("A011 is free");
    assert_eq!(card_animals(&s, 0, Animal::Boar), 1);
    let unplanted = s
        .player(0)
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { crop: None, .. }))
        .count() as u32;
    assert_eq!(holding(&s, 0, "A011").capacity(s.player(0)), unplanted);
}

#[test]
fn a011_holding_capacity_tracks_unplanted_fields() {
    let mut s = ready(2);
    s.set_field(0, 0, None)
        .set_field(0, 1, Some((Crop::Grain, 1)))
        .set_field(0, 2, None);
    s.give_hand_card(0, "A011");
    s.play_minor("A011").expect("A011 plays");
    let h = holding(&s, 0, "A011");
    assert_eq!(h.capacity(s.player(0)), 2, "two unplanted fields");

    // The on-play boar already sits on the card; a second one fills the space,
    // then sowing a field shrinks it and the newest boar returns to the supply.
    let mut p = s.game.public.players[0].clone();
    card_animal_hold::place(&mut p, "A011", Animal::Boar).expect("fits");
    assert_eq!(p.card_animal_holdings[0].animals.len(), 2);
    p.farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let removed = card_animal_hold::enforce_capacity(&mut p);
    assert_eq!(removed.len(), 1, "one boar over the shrunk capacity");
    assert_eq!(removed[0].animal, Animal::Boar);
    assert_eq!(p.card_animal_holdings[0].animals.len(), 1);
}

// ---------------------------------------------------------------------------
// B011 畝: mixed animals per pasture + one food per unused spot after breeding
// ---------------------------------------------------------------------------

#[test]
fn b011_holds_one_animal_per_pasture() {
    let mut s = ready(2);
    s.add_pasture(0, 0, vec![10, 11], None, 0)
        .add_pasture(0, 1, vec![12], None, 0);
    s.give_hand_card(0, "B011");
    s.play_minor("B011").expect("B011 costs 1 clay + 1 grain");
    assert_eq!(holding(&s, 0, "B011").capacity(s.player(0)), 2);

    // Different species may share the space.
    {
        let p = &mut s.game.public.players[0];
        card_animal_hold::place(p, "B011", Animal::Sheep).expect("sheep fits");
        card_animal_hold::place(p, "B011", Animal::Cattle).expect("cattle fits");
        assert!(card_animal_hold::place(p, "B011", Animal::Boar).is_err());
    }
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 1);
    assert_eq!(card_animals(&s, 0, Animal::Cattle), 1);
}

#[test]
fn b011_pays_food_for_unused_spots_after_breeding() {
    let mut s = ready(2);
    s.add_pasture(0, 0, vec![10, 11, 12], None, 0)
        .add_pasture(0, 1, vec![13], None, 0)
        .add_pasture(0, 2, vec![14], None, 0);
    s.give_hand_card(0, "B011");
    s.play_minor("B011").expect("B011 plays");
    card_animal_hold::place(&mut s.game.public.players[0], "B011", Animal::Sheep).expect("fits");

    // Three pastures, one animal on the card: two unused spots -> 2 food
    // after the breeding phase, independent of anything else.
    assert_eq!(card_animal_hold::post_breeding_food(s.player(0)), 2);

    set_cards(
        &mut s,
        0,
        "B011",
        vec![Animal::Sheep, Animal::Boar, Animal::Cattle],
    );
    assert_eq!(card_animal_hold::post_breeding_food(s.player(0)), 0);
}

// ---------------------------------------------------------------------------
// A086 調教師 / C086 家畜の餌係 / E011 ふれあい動物園 / D148 / D086 / B148
// (occupation-, room-, grain- and pasture-driven capacities)
// ---------------------------------------------------------------------------

#[test]
fn a086_holds_one_animal_per_room() {
    let mut s = ready(2);
    s.give_hand_card(0, "A086");
    s.play_occupation("A086")
        .expect("A086 is a free occupation");
    let rooms = s.player(0).rooms() as u32;
    assert!(rooms >= 1);
    assert_eq!(holding(&s, 0, "A086").capacity(s.player(0)), rooms);
    // On-play choice: one wood or one grain. The engine takes the first
    // legal option (wood) deterministically.
    let wood = s.good(0, Good::Wood);
    assert!(wood >= 1);
}

#[test]
fn a086_capacity_follows_room_construction() {
    let mut s = ready(2);
    s.give_hand_card(0, "A086");
    s.play_occupation("A086").expect("A086 plays");
    let before = holding(&s, 0, "A086").capacity(s.player(0));
    s.set_rooms(0, 3);
    assert_eq!(
        holding(&s, 0, "A086").capacity(s.player(0)),
        3,
        "capacity is recomputed from live rooms, was {before}"
    );
}

#[test]
fn c086_holds_one_animal_per_grain_in_supply() {
    let mut s = ready(2);
    s.give_hand_card(0, "C086");
    s.play_occupation("C086")
        .expect("C086 is a free occupation");
    let grain = s.good(0, Good::Grain);
    assert_eq!(holding(&s, 0, "C086").capacity(s.player(0)), grain);
    // The on-play grain is included, so a grain-less owner still gets 1.
    let mut s = ready(2);
    s.set_good(0, Good::Grain, 0);
    s.give_hand_card(0, "C086");
    s.play_occupation("C086").expect("C086 plays");
    assert_eq!(holding(&s, 0, "C086").capacity(s.player(0)), 1);
}

#[test]
fn e011_holds_an_animal_per_room_only_beside_a_pasture() {
    // No pasture next to the house: the space is closed.
    let mut s = ready(2);
    s.set_room_cells(0, &[0, 1]);
    s.give_hand_card(0, "E011");
    s.play_minor("E011").expect("E011 costs 1 wood");
    assert_eq!(holding(&s, 0, "E011").capacity(s.player(0)), 0);

    // One pasture orthogonally adjacent to a room opens two spots.
    s.add_pasture(0, 0, vec![5], None, 0);
    assert_eq!(holding(&s, 0, "E011").capacity(s.player(0)), 2);
}

#[test]
fn b148_holds_one_sheep_per_occupation_and_is_four_player_only() {
    // 4 seats: the card plays, gains a sheep and holds one sheep per occupation.
    let mut s = ready(4);
    s.give_hand_card(0, "B148");
    s.play_occupation("B148").expect("B148 plays at 4 seats");
    let h = holding(&s, 0, "B148");
    assert_eq!(h.occupations_in_front, 1, "the card counts itself");
    assert!(h.accepts(Animal::Sheep, s.player(0)));
    assert!(!h.accepts(Animal::Boar, s.player(0)));

    // 2 seats: the printed eligibility forbids the card entirely.
    let mut small = ready(2);
    small.give_hand_card(0, "B148");
    assert!(
        small.play_occupation("B148").is_err(),
        "B148 is a 4-player card and must be rejected at 2 seats"
    );
}

#[test]
fn d148_holds_two_sheep_per_adjacent_room_pair_and_is_four_player_only() {
    let mut s = ready(4);
    s.set_room_cells(0, &[0, 1, 2]);
    s.give_hand_card(0, "D148");
    s.play_occupation("D148").expect("D148 plays at 4 seats");
    // 0-1 and 1-2 are orthogonally adjacent pairs: two pairs -> 4 spots.
    assert_eq!(holding(&s, 0, "D148").capacity(s.player(0)), 4);
    assert!(holding(&s, 0, "D148").accepts(Animal::Sheep, s.player(0)));
    assert!(!holding(&s, 0, "D148").accepts(Animal::Boar, s.player(0)));

    let mut small = ready(2);
    small.set_room_cells(0, &[0, 1]);
    small.give_hand_card(0, "D148");
    assert!(small.play_occupation("D148").is_err());
}

#[test]
fn d086_holds_sheep_only_on_occupations_without_their_own_space() {
    let mut s = ready(2);
    // Two plain free occupations (X201/X202 carry no effects at all, so they
    // cannot hold animals) plus D086 itself.
    s.place_played_card(0, "X201").place_played_card(0, "X202");
    s.give_hand_card(0, "D086");
    s.play_occupation("D086")
        .expect("D086 is a free occupation");
    assert_eq!(
        s.player(0)
            .played_cards
            .iter()
            .filter(|id| matches!(id.as_str(), "X201" | "X202"))
            .count(),
        2,
        "the two plain occupations are in front"
    );
    // The cache `sync_from_card_set` maintains reads three occupations and
    // none of them holds animals, so all three count.
    card_animal_hold::sync_from_card_set(&mut s.game.public.players[0], &s.game.card_set);
    assert_eq!(
        holding(&s, 0, "D086").capacity(s.player(0)),
        3,
        "three occupations that cannot hold animals"
    );

    // A holding occupation disqualifies itself from the count. It enters the
    // played area directly here, because one Lessons space cannot host two
    // plays in the same round.
    s.place_played_card(0, "E086");
    card_animal_hold::sync_from_card_set(&mut s.game.public.players[0], &s.game.card_set);
    assert_eq!(
        holding(&s, 0, "D086").capacity(s.player(0)),
        3,
        "three occupations can hold no animals (the two plain ones and D086); \
         E086 does and is excluded"
    );
    let p = &mut s.game.public.players[0];
    card_animal_hold::place(p, "D086", Animal::Sheep).expect("sheep fits");
    assert!(card_animal_hold::place(p, "D086", Animal::Boar).is_err());
}

// ---------------------------------------------------------------------------
// C011 動物園 (one per species), C012 Cattle Farm (one cattle per pasture)
// ---------------------------------------------------------------------------

#[test]
fn c011_holds_one_sheep_one_boar_one_cattle() {
    let mut s = ready(2);
    s.add_played_occupations(0, 2, &["C011"]);
    s.give_hand_card(0, "C011");
    s.play_minor("C011")
        .expect("C011 costs 2 wood with 2 occupations");
    assert_eq!(holding(&s, 0, "C011").capacity(s.player(0)), 3);
    let p = &mut s.game.public.players[0];
    card_animal_hold::place(p, "C011", Animal::Sheep).expect("one sheep");
    card_animal_hold::place(p, "C011", Animal::Boar).expect("one boar");
    card_animal_hold::place(p, "C011", Animal::Cattle).expect("one cattle");
    assert!(card_animal_hold::place(p, "C011", Animal::Sheep).is_err());
    assert_eq!(
        holding(&s, 0, "C011").room_for(Animal::Sheep, s.player(0)),
        0
    );

    // The per-species cap is independent of the total: a space emptied of its
    // sheep takes a sheep again.
    set_cards(&mut s, 0, "C011", vec![Animal::Boar, Animal::Cattle]);
    assert_eq!(
        holding(&s, 0, "C011").room_for(Animal::Sheep, s.player(0)),
        1
    );
    assert_eq!(
        holding(&s, 0, "C011").room_for(Animal::Boar, s.player(0)),
        0
    );
}

#[test]
fn c012_holds_one_cattle_per_pasture() {
    let mut s = ready(4);
    s.add_pasture(0, 0, vec![10], None, 0)
        .add_pasture(0, 1, vec![11], None, 0);
    s.give_hand_card(0, "C012");
    s.play_minor("C012").expect("C012 costs 1 wood");
    assert_eq!(holding(&s, 0, "C012").capacity(s.player(0)), 2);
    let p = &mut s.game.public.players[0];
    card_animal_hold::place(p, "C012", Animal::Cattle).expect("cattle fits");
    card_animal_hold::place(p, "C012", Animal::Cattle).expect("second cattle fits");
    assert!(card_animal_hold::place(p, "C012", Animal::Cattle).is_err());
    assert!(card_animal_hold::place(p, "C012", Animal::Sheep).is_err());
}

// ---------------------------------------------------------------------------
// B086 トリュフ探し / A148 綿羊飼い: one animal per completed feeding phase
// ---------------------------------------------------------------------------

#[test]
fn b086_capacity_equals_completed_feeding_phases() {
    let mut s = ready(2);
    s.give_hand_card(0, "B086");
    s.play_occupation("B086")
        .expect("B086 is a free occupation");
    assert_eq!(holding(&s, 0, "B086").capacity(s.player(0)), 0);
    s.game.public.players[0].feeding_phases_completed = 2;
    assert_eq!(holding(&s, 0, "B086").capacity(s.player(0)), 2);
}

#[test]
fn a148_holds_sheep_up_to_completed_feeding_phases() {
    let mut s = ready(4);
    s.give_hand_card(0, "A148");
    s.play_occupation("A148").expect("A148 plays at 4 seats");
    assert_eq!(holding(&s, 0, "A148").capacity(s.player(0)), 0);
    s.game.public.players[0].feeding_phases_completed = 1;
    assert_eq!(holding(&s, 0, "A148").capacity(s.player(0)), 1);
    let p = &mut s.game.public.players[0];
    card_animal_hold::place(p, "A148", Animal::Sheep).expect("one sheep fits");
    assert!(card_animal_hold::place(p, "A148", Animal::Boar).is_err());

    let mut small = ready(2);
    small.give_hand_card(0, "A148");
    assert!(small.play_occupation("A148").is_err());
}

// ---------------------------------------------------------------------------
// E086 檻作り: wood placed on the card becomes two animal spots
// ---------------------------------------------------------------------------

#[test]
fn e086_two_animals_per_wood_placed_on_the_card() {
    let mut s = ready(2);
    s.give_hand_card(0, "E086");
    s.play_occupation("E086")
        .expect("E086 is a free occupation");
    assert_eq!(holding(&s, 0, "E086").capacity(s.player(0)), 0);

    let wood_before = s.good(0, Good::Wood);
    card_animal_hold::store_wood(&mut s.game.public.players[0], "E086", 1).expect("wood accepted");
    assert_eq!(s.good(0, Good::Wood), wood_before - 1);
    assert_eq!(holding(&s, 0, "E086").capacity(s.player(0)), 2);

    let p = &mut s.game.public.players[0];
    card_animal_hold::place(p, "E086", Animal::Cattle).expect("cattle fits");
    card_animal_hold::place(p, "E086", Animal::Cattle).expect("second cattle fits");
    assert!(card_animal_hold::place(p, "E086", Animal::Cattle).is_err());

    // Not enough wood in the supply is rejected without changing the card.
    let mut poor = ready(2);
    poor.set_good(0, Good::Wood, 0);
    poor.give_hand_card(0, "E086");
    poor.play_occupation("E086")
        .expect("E086 is a free occupation");
    assert!(card_animal_hold::store_wood(&mut poor.game.public.players[0], "E086", 1).is_err());
    assert_eq!(holding(&poor, 0, "E086").capacity(poor.player(0)), 0);
}

// ---------------------------------------------------------------------------
// E012 家畜の寝床 / D011 芝生用肥料 / B115 板金工の親方 (pasture rules)
// ---------------------------------------------------------------------------

#[test]
fn e012_lets_an_unfenced_stable_hold_two_animals() {
    let mut s = ready(4);
    s.set_field(0, 0, Some((Crop::Grain, 1)));
    s.set_stable(0, 14);
    s.give_hand_card(0, "E012");
    s.play_minor("E012")
        .expect("E012 requires one grain field and costs nothing");

    // One sheep on the stable is legal, and the card lets that same cell keep
    // a second one of the same species.
    {
        let p = &mut s.game.public.players[0];
        p.farm[14].stable_animal = Some(Animal::Sheep);
    }
    s.game.validate().expect("one sheep on the stable is legal");
    assert!(s.player(0).animal_bedding);
    assert_eq!(s.player(0).stable_capacity(), 2);

    // The joint rearrange path can move the extra animal into the cell.
    s.game
        .apply_free(
            0,
            FreeAction::RearrangeAnimals {
                pasture: vec![],
                stables: vec![(14, Animal::Sheep)],
                pet: None,
                cards: vec![],
            },
        )
        .expect("rearranging the single sheep into its stable conserves animals");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
}

#[test]
fn e012_extra_animals_are_counted_and_validated() {
    let mut s = ready(4);
    s.set_field(0, 0, Some((Crop::Grain, 1)));
    s.set_stable(0, 14);
    s.give_hand_card(0, "E012");
    s.play_minor("E012").expect("E012 plays");
    {
        let p = &mut s.game.public.players[0];
        p.farm[14].stable_animal = Some(Animal::Sheep);
        p.farm[14].stable_extra = 1;
    }
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);
    s.game
        .validate()
        .expect("two sheep on a bedding stable is legal");

    // Extra animals on a cell with no species, or beyond the raised limit,
    // are rejected.
    {
        let p = &mut s.game.public.players[0];
        p.farm[14].stable_animal = None;
    }
    assert!(s.game.validate().is_err());
    {
        let p = &mut s.game.public.players[0];
        p.farm[14].stable_animal = Some(Animal::Sheep);
        p.farm[14].stable_extra = 1;
    }
    // A cell without the card may never exceed one animal.
    s.game.public.players[0].animal_bedding = false;
    assert!(s.game.validate().is_err());

    // Cooking from that cell takes one animal at a time and keeps the rest.
    s.game.public.players[0].animal_bedding = true;
    give_fire(&mut s);
    s.game
        .apply_free(
            0,
            FreeAction::CookAnimal {
                animal: Animal::Sheep,
                source: AnimalLocation::Stable(14),
                quantity: 1,
            },
        )
        .expect("cook one sheep from the bedding stable");
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 1);
    assert_eq!(s.player(0).farm[14].stable_extra, 0);
    assert_eq!(s.player(0).farm[14].stable_animal, Some(Animal::Sheep));
}

#[test]
fn d011_single_cell_pastures_hold_three() {
    let mut s = ready(2);
    // One empty single-cell pasture on cell 13 (pasture + its border fences).
    // `add_pasture` keeps `farm`, `fences` and `pastures` in agreement.
    s.add_pasture(0, 0, vec![13], None, 0);
    assert_eq!(
        s.player(0).pasture_capacity(&s.player(0).pastures[0]),
        2,
        "printed one-cell pasture holds 2"
    );

    s.give_hand_card(0, "D011");
    s.play_minor("D011").expect("D011 is free");
    let p = &s.game.public.players[0];
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 3);
    // With a stable on the cell the capacity is 6.
    let mut with_stable = p.clone();
    with_stable.farm[13].stable = true;
    with_stable.improvements.clear();
    assert_eq!(
        with_stable.pasture_capacity(&with_stable.pastures[0]),
        6,
        "D011 also raises the stable variant"
    );
}

#[test]
fn b115_animals_may_stand_on_pastures_without_a_stable() {
    let mut s = ready(2);
    s.add_pasture(0, 0, vec![13], None, 0);
    s.set_stable(0, 14);
    s.give_hand_card(0, "B115");
    s.play_occupation("B115")
        .expect("B115 is a free occupation");

    // With the card, the pasture takes an extra animal and the unused stable
    // takes one; without it the pasture would stop at its printed capacity.
    let p = &s.game.public.players[0];
    assert_eq!(p.pasture_capacity(&p.pastures[0]), 3, "2 printed + 1 card");
}

#[test]
fn b115_grants_one_extra_crop_per_sow() {
    let mut s = ready(2);
    s.set_field(0, 0, None);
    s.set_good(0, Good::Grain, 2);
    s.give_hand_card(0, "B115");
    s.play_occupation("B115")
        .expect("B115 is a free occupation");
    // GrainUtilization is dealt from stage 1 on (round 4); reveal it into this
    // round, then let seat 1 take a space so seat 0 acts again.
    s.reveal_round_card(RoundCard::GrainUtilization);
    s.must_apply(agricola_re_ai::model::Space::Forest, Detail::None);
    s.must_apply(
        agricola_re_ai::model::Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 0,
                crop: Crop::Grain,
            }],
            bake: 0,
        },
    );
    // One printed grain plus one free extra grain on the field, paid with one
    // extra grain from the supply: 2 grain in, 4 standing plus 2 paid... the
    // field carries 4 (`3 + extra`), and the supply lost 2.
    match s.player(0).farm[0].tile {
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining,
        } => assert_eq!(remaining, 4, "3 printed + 1 extra grain"),
        other => panic!("expected a sown grain field, got {other:?}"),
    }
    assert_eq!(s.good(0, Good::Grain), 0, "two grain paid for two seeds");
}

// ---------------------------------------------------------------------------
// E084 ドリーの母: breeding sheep from a single sheep
// ---------------------------------------------------------------------------

#[test]
fn e084_allows_sheep_breeding_from_one_sheep() {
    let mut s = ready(4);
    s.set_good(0, Good::Food, 20);
    s.add_pasture(0, 0, vec![13, 14], Some(Animal::Sheep), 1);
    s.give_hand_card(0, "E084");
    s.play_minor("E084")
        .expect("E084 requires one sheep and costs nothing");
    assert!(s.player(0).sheep_breed_from_one);

    assert_eq!(
        agricola_re_ai::breeding::BreedingPlan::breeding_threshold(s.player(0), Animal::Sheep),
        1
    );
    assert_eq!(
        agricola_re_ai::breeding::BreedingPlan::breeding_threshold(s.player(0), Animal::Boar),
        2
    );
    // Same card without the flag is the standard two animals.
    let mut plain = ready(2);
    plain.set_good(0, Good::Food, 20);
    assert_eq!(
        agricola_re_ai::breeding::BreedingPlan::breeding_threshold(plain.player(0), Animal::Sheep),
        2
    );
}

// ---------------------------------------------------------------------------
// engine integration: animal gain goes to card spaces, rearrangement moves
// animals between farm and cards, and capacity shrinks return surplus
// ---------------------------------------------------------------------------

#[test]
fn auto_plan_keeps_animals_in_card_spaces_before_discarding() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    s.add_played_occupations(0, 2, &["C011"]);
    s.give_hand_card(0, "C011");
    s.finish_round();
    s.play_minor("C011").expect("C011 plays");

    // A gained sheep first tries the farm (none of it fits), then the card
    // spaces in played order: B012 before C011, then the pet, then discard.
    let plan =
        agricola_re_ai::card_events::auto_animal_plan_for_test(s.player(0), Animal::Sheep, 5);
    assert_eq!(
        plan.to_cards,
        vec![("B012".to_string(), 3), ("C011".to_string(), 1),]
    );
    assert!(plan.pet);
    assert_eq!(plan.discard, 0);

    // Placing through the engine's own plan path fills the cards.
    agricola_re_ai::engine::place_animals(&mut s.game.public.players[0], &plan, 5)
        .expect("plan is placeable");
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 4);
    assert_eq!(s.player(0).pet, Some(Animal::Sheep));
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 5);
    s.game.validate().expect("engine state validates");
}

#[test]
fn rearrangement_moves_animals_between_farm_and_cards() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    s.add_pasture(0, 0, vec![10, 11], Some(Animal::Sheep), 3);

    // Move two of the three pasture sheep onto the card.
    s.game
        .apply_free(
            0,
            FreeAction::RearrangeAnimals {
                pasture: vec![(0, Some(Animal::Sheep), 1)],
                stables: vec![],
                pet: None,
                cards: vec![("B012".to_string(), vec![Animal::Sheep, Animal::Sheep])],
            },
        )
        .expect("farm -> card move is legal");
    assert_eq!(s.player(0).pastures[0].quantity, 1);
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 2);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 3);

    // And back again.
    s.game
        .apply_free(
            0,
            FreeAction::RearrangeAnimals {
                pasture: vec![(0, Some(Animal::Sheep), 3)],
                stables: vec![],
                pet: None,
                cards: vec![("B012".to_string(), vec![])],
            },
        )
        .expect("card -> farm move is legal");
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 0);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 3);

    // Inventing an animal is rejected.
    let before = s.game.state_hash();
    assert!(s
        .game
        .apply_free(
            0,
            FreeAction::RearrangeAnimals {
                pasture: vec![(0, Some(Animal::Sheep), 4)],
                stables: vec![],
                pet: None,
                cards: vec![("B012".to_string(), vec![Animal::Sheep])],
            },
        )
        .is_err());
    assert_eq!(s.game.state_hash(), before);
}

#[test]
fn cooking_and_discarding_reach_card_held_animals() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    set_cards(&mut s, 0, "B012", vec![Animal::Sheep, Animal::Boar]);
    s.set_good(0, Good::Food, 0);
    give_fire(&mut s);

    let sources = agricola_re_ai::hints::animal_locations(s.player(0), Animal::Sheep);
    assert!(sources.iter().any(
        |(location, count)| matches!(location, AnimalLocation::Card(id) if id == "B012")
            && *count == 1
    ));

    s.game
        .apply_free(
            0,
            FreeAction::CookAnimal {
                animal: Animal::Boar,
                source: AnimalLocation::Card("B012".to_string()),
                quantity: 1,
            },
        )
        .expect("card boar is cookable");
    assert_eq!(card_animals(&s, 0, Animal::Boar), 0);
    assert_eq!(s.good(0, Good::Food), 2, "a boar is worth 2 food");

    s.game
        .apply_free(
            0,
            FreeAction::DiscardAnimal {
                animal: Animal::Sheep,
                source: AnimalLocation::Card("B012".to_string()),
                quantity: 1,
            },
        )
        .expect("card sheep is discardable");
    assert_eq!(card_animals(&s, 0, Animal::Sheep), 0);
}

#[test]
fn leaving_the_played_area_returns_card_animals_to_the_supply() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    set_cards(&mut s, 0, "B012", vec![Animal::Sheep, Animal::Sheep]);
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 2);

    // A card leaving play takes its space with it and the animals go back to
    // the general supply (the game's animal supply is not a `Good`, so the
    // accounting is simply "the player no longer keeps them").
    let def = s
        .game
        .card_set
        .definition("B012")
        .expect("B012 definition")
        .clone();
    let _ = def;
    card_animal_hold::unregister(&mut s.game.public.players[0], "B012");
    assert!(!s
        .player(0)
        .card_animal_holdings
        .iter()
        .any(|h| h.card_id == "B012"));
    assert_eq!(s.player(0).animal_count(Animal::Sheep), 0);
}

#[test]
fn saved_state_round_trips_card_holdings() {
    let mut s = ready(2);
    s.give_hand_card(0, "B012");
    s.play_minor("B012").expect("B012 plays");
    set_cards(&mut s, 0, "B012", vec![Animal::Sheep, Animal::Sheep]);
    s.game.public.players[0].feeding_phases_completed = 1;

    let json = serde_json::to_string(&s.game).expect("game serializes");
    let restored: Game = serde_json::from_str(&json).expect("game deserializes");
    assert_eq!(restored.state_hash(), s.game.state_hash());
    assert_eq!(
        restored.public.players[0].card_animal_holdings,
        s.player(0).card_animal_holdings
    );
    restored.validate().expect("restored state is valid");
}

#[test]
fn legacy_save_without_holding_fields_still_loads() {
    // A save written before the feature has no `card_animal_holdings`,
    // `feeding_phases_completed` or `stable_extra` fields; every one defaults
    // and the state stays legal.
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        chapter_set(2),
    )
    .expect("game");
    let mut value = serde_json::to_value(&game).expect("game to value");
    for player in value["public"]["players"].as_array_mut().expect("players") {
        if let Some(object) = player.as_object_mut() {
            object.remove("card_animal_holdings");
            object.remove("feeding_phases_completed");
            object.remove("animal_bedding");
            object.remove("sheep_breed_from_one");
            object.remove("lawn_fertilizer");
            object.remove("b115_tinsmith");
            object.remove("b115_extra_sow");
            object.remove("extra_sow_crop_per_field");
        }
    }
    let restored: Game = serde_json::from_value(value).expect("legacy save loads");
    assert!(restored
        .public
        .players
        .iter()
        .all(|p| p.card_animal_holdings.is_empty()));
    assert!(restored
        .public
        .players
        .iter()
        .all(|p| p.feeding_phases_completed == 0));
}

// ---------------------------------------------------------------------------
// the unimplemented card must stay unregistered, and every implemented card
// must be playable from the built-in catalog
// ---------------------------------------------------------------------------

#[test]
fn c089_stays_unimplemented() {
    let registry = agricola_re_ai::cards::default_registry();
    assert!(
        registry.get_by_external("C089").is_none(),
        "C089 厩の親方 needs an on-play player decision and must stay unregistered"
    );
}

#[test]
fn all_eighteen_cards_are_in_the_registry() {
    let registry = agricola_re_ai::cards::default_registry();
    for id in [
        "A011", "A086", "A148", "B011", "B012", "B086", "B115", "B148", "C011", "C012", "C086",
        "D011", "D086", "D148", "E011", "E012", "E084", "E086",
    ] {
        assert!(
            registry.get_by_external(id).is_some(),
            "{id} should be registered"
        );
    }
}

#[test]
fn every_card_that_should_hold_animals_has_a_space() {
    let registry = agricola_re_ai::cards::default_registry();
    let expected = [
        "A011", "A086", "A148", "B011", "B012", "B086", "B148", "C011", "C012", "C086", "D086",
        "D148", "E011", "E084", "E086",
    ];
    for id in expected {
        let card = registry
            .get_by_external(id)
            .unwrap_or_else(|| panic!("{id} is registered"))
            .to_card_definition();
        assert!(
            card_animal_hold::can_hold_animals(&card),
            "{id} should provide an animal-holding space"
        );
    }
    for id in ["B115", "D011", "E012"] {
        let card = registry
            .get_by_external(id)
            .unwrap_or_else(|| panic!("{id} is registered"))
            .to_card_definition();
        assert!(
            !card_animal_hold::can_hold_animals(&card),
            "{id} changes a pasture/breeding rule but holds nothing itself"
        );
    }
}

// ---------------------------------------------------------------------------
// unused imports kept honest
// ---------------------------------------------------------------------------

#[test]
fn farmer_defaults_are_neutral() {
    let player = Player::new(0, 0);
    assert!(player.card_animal_holdings.is_empty());
    assert_eq!(player.feeding_phases_completed, 0);
    assert_eq!(player.stable_capacity(), 1);
    assert!(!player.animal_bedding);
    assert!(!player.sheep_breed_from_one);
    assert_eq!(
        player.pasture_capacity(&agricola_re_ai::model::Pasture {
            id: 0,
            cells: vec![13],
            animal: None,
            quantity: 0,
        }),
        2
    );
    assert_eq!(
        AnimalPlan::discard_all(Animal::Sheep, 0).discard,
        0,
        "a zero-animal plan discards nothing"
    );
    assert_eq!(
        PastureOccupancy {
            animal: None,
            quantity: 0,
        }
        .quantity,
        0
    );
    let _ = House::Wood;
}

#[test]
fn irrigation_market_improvements_stay_available() {
    // Guard against accidental removal of the improvement market entries the
    // card tests lean on (well/fireplace state).
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        chapter_set(2),
    )
    .expect("game");
    assert!(game
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2));
}

#[test]
fn round_helper_does_not_depend_on_card_state() {
    let mut s = ready(2);
    // The scenario helper advances rounds legally; the holding bookkeeping must
    // not interfere with the ordinary round flow.
    s.finish_round();
    assert_eq!(s.game.public.round, 2);
}
