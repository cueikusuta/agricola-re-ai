//! E016 茨の垣根 (Briar Hedge) — engine-level verification tests.
//!
//! Spec: `data/bga-card-specs/E016.json` — Minor Improvement, cost none,
//! printed points 0, prerequisite `all_animal_types` (羊・猪・牛をそれぞれ
//! 1匹以上), passive `free_outer_edge_fences` (農場ボードの外周に建てる柵は
//! 木材を支払わない). Test contract: `data/bga-card-tests/E016.json`
//! (`E016-normal`, `E016-inner`, `E016-not-triggered`).
//!
//! E016 lives in `new_mechanism_card_definitions` and is NOT part of the
//! default registry pool (`LIVE_MECHANISM_CARD_IDS` in `src/registry.rs`), so
//! each fixture adds that single definition to the verified two-player preset
//! — the same arrangement as the E033/E096 scenario tests.

use agricola_re_ai::cards::{
    can_play, new_mechanism_card_definitions, play, verified_basic_card_set, CardDefinition,
    CardEffect, CardKind, CardRequirement, CardSet, PassiveRule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    pasture_border, Animal, Config, Game, Pasture, Player, RoundCard, Space, Tile,
};
use std::collections::BTreeSet;

const CARD: &str = "E016";

fn e016_definition() -> CardDefinition {
    new_mechanism_card_definitions(2)
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("E016 must exist in new_mechanism_card_definitions(2)")
}

fn e016_set() -> CardSet {
    CardSet {
        definitions: vec![e016_definition()],
    }
}

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut BTreeSet<String>,
    first: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = first {
        out.push(id.to_owned());
        used.insert(id.to_owned());
        if let Some(pos) = pool.iter().position(|c| c == id) {
            pool.remove(pos);
        }
    }
    let mut index = 0;
    while out.len() < 7 {
        assert!(index < pool.len(), "card pool ran out of cards");
        let id = pool[index].clone();
        index += 1;
        if used.contains(&id) {
            continue;
        }
        out.push(id.clone());
        used.insert(id);
    }
    *pool = pool[index..].to_vec();
    out
}

/// Two-player game whose seat 0 hand carries the real E016 definition.
fn game_with_e016_in_seat0_hand() -> Game {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            new_mechanism_card_definitions(2)
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut used = BTreeSet::new();
    let mut hands = Vec::new();
    for seat in 0..2 {
        let first_minor = if seat == 0 { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, None);
        let minor = take_seven(&mut minors, &mut used, first_minor);
        hands.push([occ, minor].concat());
    }
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 16,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed")
}

/// Three separate one-cell pastures — sheep at 10, boar at 11, cattle at 12 —
/// so every animal type is present (E016's printed prerequisite).
fn give_one_of_each_animal(p: &mut Player) {
    for (id, animal, cell) in [
        (0u8, Animal::Sheep, 10usize),
        (1, Animal::Boar, 11),
        (2, Animal::Cattle, 12),
    ] {
        p.farm[cell].tile = Tile::Pasture { id };
        p.fences.extend(pasture_border(&[cell]));
        p.pastures.push(Pasture {
            id,
            cells: vec![cell],
            animal: Some(animal),
            quantity: 1,
        });
    }
}

fn give_two_animal_types(p: &mut Player) {
    for (id, animal, cell) in [(0u8, Animal::Sheep, 10usize), (1, Animal::Boar, 11)] {
        p.farm[cell].tile = Tile::Pasture { id };
        p.fences.extend(pasture_border(&[cell]));
        p.pastures.push(Pasture {
            id,
            cells: vec![cell],
            animal: Some(animal),
            quantity: 1,
        });
    }
}

/// Three unfenced stables holding one animal each: all animal types are
/// present with no pasture on the board yet, so a first fencing action can
/// measure the pure E016 outer-edge discount.
fn game_with_three_animal_stables() -> Game {
    let mut g = game_with_e016_in_seat0_hand();
    g.public.active_player = 0;
    for (cell, animal) in [
        (1usize, Animal::Sheep),
        (2, Animal::Boar),
        (3, Animal::Cattle),
    ] {
        g.public.players[0].farm[cell].stable = true;
        g.public.players[0].farm[cell].stable_animal = Some(animal);
    }
    g
}

/// Put `RoundCard::Fencing` into `public.revealed` while keeping the
/// revealed/hidden partition (14 distinct round cards) valid for
/// `Game::validate`.
fn reveal_fencing(g: &mut Game) {
    if g.public.revealed.contains(&RoundCard::Fencing) {
        return;
    }
    let at = g
        .hidden_round_deck
        .iter()
        .position(|&card| card == RoundCard::Fencing)
        .expect("Fencing must remain in the hidden round deck");
    let replaced = g.public.revealed[0];
    g.public.revealed[0] = RoundCard::Fencing;
    g.hidden_round_deck[at] = replaced;
}

fn play_minor_at_meeting_place(g: &mut Game) {
    g.public.active_player = 0;
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    })
    .expect("E016 play through the Meeting Place");
}

/// Seat 0 plays E016 and seat 1 takes one filler placement, so seat 0 is
/// active again for the fencing action.
fn play_e016_and_pass_turn(g: &mut Game) {
    play_minor_at_meeting_place(g);
    assert!(g.public.players[0].free_outer_edge_fences);
    g.public.active_player = 1;
    g.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("seat 1 filler placement");
    g.public.active_player = 0;
}

fn fence(g: &mut Game, cells: Vec<usize>) {
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![cells],
        },
    })
    .expect("fencing action must succeed");
}

// ---------------- definition and prerequisite ----------------

#[test]
fn e016_definition_carries_prerequisite_and_passive() {
    let card = e016_definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty(), "E016 has no play cost");
    assert_eq!(card.points, 0, "E016 has no printed points");
    assert_eq!(
        card.effects.len(),
        2,
        "E016 carries its prerequisite and its passive"
    );
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::AllAnimalTypes,
    }));
    assert!(card.effects.contains(&CardEffect::Passive {
        rule: PassiveRule::FreeOuterEdgeFences,
    }));
}

#[test]
fn e016_is_defined_outside_the_two_player_preset() {
    let preset = verified_basic_card_set(2).expect("2p basic preset");
    assert!(
        !preset.definitions.iter().any(|card| card.id == CARD),
        "E016 is not part of verified_basic_card_set(2)"
    );
}

#[test]
fn e016_play_is_rejected_without_all_animal_types() {
    let set = e016_set();
    let card = e016_definition();
    let mut player = Player::new(0, 0);
    give_two_animal_types(&mut player);
    assert!(
        !can_play(&set, &card, &player, 1, 0),
        "E016 is rejected without cattle"
    );
    let mut hand = vec![CARD.to_owned()];
    assert!(play(
        &set,
        &mut hand,
        &mut player,
        CARD,
        CardKind::MinorImprovement,
        1,
        0
    )
    .is_err());
    assert!(!player.played_cards.iter().any(|id| id == CARD));
    assert!(!player.free_outer_edge_fences);

    let mut complete = Player::new(0, 0);
    give_one_of_each_animal(&mut complete);
    assert!(
        can_play(&set, &card, &complete, 1, 0),
        "E016 is playable with sheep, boar and cattle"
    );
    let mut hand2 = vec![CARD.to_owned()];
    play(
        &set,
        &mut hand2,
        &mut complete,
        CARD,
        CardKind::MinorImprovement,
        1,
        0,
    )
    .expect("E016 plays with all three animal types");
    assert!(complete.free_outer_edge_fences);
    assert!(complete.played_cards.iter().any(|id| id == CARD));
}

#[test]
fn e016_not_triggered_engine_play_is_rejected_with_two_animal_types() {
    let mut g = game_with_e016_in_seat0_hand();
    g.public.active_player = 0;
    give_two_animal_types(&mut g.public.players[0]);
    let before_played = g.public.players[0].played_cards.clone();

    let err = g
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect_err("E016 must be rejected with only two animal types");
    assert!(
        err.contains("prerequisite") || err.contains("cannot pay"),
        "rejection must come from the prerequisite gate, got: {err}"
    );
    assert_eq!(g.public.players[0].played_cards, before_played);
    assert!(!g.public.players[0].free_outer_edge_fences);
    assert!(g.cards.hands[0].iter().any(|id| id == CARD));
    assert_eq!(
        g.public.active_player, 0,
        "a rejected play must not consume the turn"
    );
    g.validate().expect("rejected play leaves a valid state");
}

// ---------------- effect: free outer-edge fences ----------------

#[test]
fn e016_normal_outer_edge_fences_cost_no_wood() {
    let mut g = game_with_three_animal_stables();
    play_e016_and_pass_turn(&mut g);
    reveal_fencing(&mut g);
    g.public.players[0].supply.wood = 10;

    // Cells 13 and 14 form a two-cell pasture on the bottom-right corner.
    // Its border has six edges, three of which lie on the farm's outer
    // perimeter; only the three interior edges cost wood.
    fence(&mut g, vec![13, 14]);
    let p = &g.public.players[0];
    assert_eq!(p.pastures.len(), 1, "the new pasture is added");
    assert_eq!(p.fences.len(), 6, "the two-cell outer pasture has 6 edges");
    assert_eq!(
        p.supply.wood, 7,
        "6 border edges minus 3 outer-perimeter edges leaves 3 wood"
    );
    g.validate().expect("state stays valid after E016 fencing");
}

#[test]
fn e016_without_the_card_the_same_outer_pasture_costs_full_wood() {
    let mut control = game_with_three_animal_stables();
    reveal_fencing(&mut control);
    control.public.players[0].supply.wood = 10;
    fence(&mut control, vec![13, 14]);
    let p = &control.public.players[0];
    assert!(!p.free_outer_edge_fences);
    assert_eq!(
        p.supply.wood, 4,
        "without E016 all six border edges cost one wood each"
    );
    control
        .validate()
        .expect("control state stays valid after fencing");
}

#[test]
fn e016_inner_fences_still_cost_wood() {
    let mut g = game_with_three_animal_stables();
    play_e016_and_pass_turn(&mut g);
    reveal_fencing(&mut g);
    g.public.players[0].supply.wood = 10;

    // Cell 6 sits inside the farm (row 2, column 2): all four edges are
    // interior, so E016's discount must not apply.
    fence(&mut g, vec![6]);
    assert_eq!(
        g.public.players[0].supply.wood, 6,
        "cell 6 has four interior edges, all paid"
    );
    g.validate()
        .expect("state stays valid after E016 interior fencing");
}

#[test]
fn e016_adjacent_new_pasture_charges_only_new_edges() {
    let mut g = game_with_e016_in_seat0_hand();
    give_one_of_each_animal(&mut g.public.players[0]);
    play_e016_and_pass_turn(&mut g);
    reveal_fencing(&mut g);
    g.public.players[0].supply.wood = 10;
    let before_fences = g.public.players[0].fences.len();

    // Cell 13 is next to the existing cattle pasture at cell 12, so it can be
    // fenced as an additional one-cell pasture. Of its four border edges, the
    // one shared with the cell 12 pasture already exists, so three edges are
    // new: the bottom outer-perimeter edge is free and two are interior.
    fence(&mut g, vec![13]);
    let p = &g.public.players[0];
    assert_eq!(p.pastures.len(), 4, "the new pasture is added");
    assert_eq!(
        p.fences.len(),
        before_fences + 3,
        "only the three absent edges of cell 13 are built"
    );
    assert_eq!(
        p.supply.wood, 8,
        "three new edges: one perimeter free, two interior at 1 wood"
    );
    let cattle = p
        .pastures
        .iter()
        .find(|pasture| pasture.cells.contains(&12))
        .expect("the cattle pasture keeps cell 12");
    assert_eq!(cattle.animal, Some(Animal::Cattle));
    assert_eq!(cattle.quantity, 1);
    g.validate()
        .expect("state stays valid after E016 adjacent fencing");
}

// ---------------- canonical play route / save round-trip ----------------

#[test]
fn e016_play_through_meeting_place_survives_a_save_round_trip() {
    let mut g = game_with_three_animal_stables();
    g.public.active_player = 0;
    play_minor_at_meeting_place(&mut g);
    let played = g.public.players[0].clone();
    assert!(played.played_cards.iter().any(|id| id == CARD));
    assert!(played.free_outer_edge_fences);
    assert!(
        !g.cards.hands[0].iter().any(|id| id == CARD),
        "E016 leaves the hand when played"
    );
    assert_eq!(played.supply.wood, 0, "E016 has no play cost");

    let saved = g.save_json().expect("save");
    let restored: Game = serde_json::from_str(&saved).expect("load");
    assert_eq!(restored.state_hash(), g.state_hash());
    assert!(restored.public.players[0].free_outer_edge_fences);
    assert!(restored.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
}


#[test]
fn e016_outer_discount_is_used_by_legal_space_and_fence_hints() {
    let mut discounted = game_with_three_animal_stables();
    play_e016_and_pass_turn(&mut discounted);
    reveal_fencing(&mut discounted);
    discounted.public.players[0].supply.wood = 2;
    assert!(discounted.legal_spaces().contains(&Space::Fencing));
    let hints = discounted.fence_hints();
    assert!(hints\n        .proposals\n        .iter()\n        .any(|p| p.pastures == vec![vec![14]] && p.cost_wood == 2));
    assert!(!hints\n        .proposals\n        .iter()\n        .any(|p| p.pastures == vec![vec![6]]));
    fence(&mut discounted, vec![14]);
    assert_eq!(discounted.public.players[0].supply.wood, 0);
    assert_eq!(discounted.public.players[0].fences.len(), 4);
    assert_eq!(discounted.public.players[0].pastures[0].cells, vec![14]);
    discounted.validate().unwrap();

    let mut control = game_with_three_animal_stables();
    reveal_fencing(&mut control);
    control.public.players[0].supply.wood = 2;
    assert!(!control.legal_spaces().contains(&Space::Fencing));
    assert!(!control\n        .fence_hints()\n        .proposals\n        .iter()\n        .any(|p| p.pastures == vec![vec![14]]));
}
