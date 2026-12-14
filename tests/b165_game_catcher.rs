//! Integration and scenario tests for B165 獲物調達人 (Game Provider).
//!
//! Spec (`data/bga-card-specs/B165.json`):
//! - Occupation, cost none, printed points 0, 4-player eligible only (`MinimumPlayers(4)`).
//! - Immediately before each harvest (`before_harvest`, optional, permanent):
//!   discard 1/3/4 grain from separate standing grain fields (1 grain per field)
//!   to gain 1/2/3 wild boars.

use agricola_re_ai::cards::{
    card_set_for_game, verified_band_b_cards, verified_basic_card_set, CardEffect, CardKind,
    CardRequirement, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Observation, Space, Tile, FARM_CELLS};
use std::collections::BTreeSet;

fn b165_card_set() -> CardSet {
    let set = card_set_for_game(4, true);
    assert!(
        set.definition("B165").is_some(),
        "B165 must be registered in the 4-player experimental card set"
    );
    set
}

/// 4-player round-4 harvest fixture one worker short of harvest.
/// Player 0 owns B165 (when `with_b165 == true`) and has 4 unfenced stables
/// (cells 11..=14) so gained/bred boars can be accommodated cleanly.
fn b165_harvest_fixture(with_b165: bool) -> Game {
    let config = Config {
        players: 4,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, b165_card_set()).expect("4p B165 fixture must start");
    while game.public.round < 4 {
        game.start_round().expect("advance to round 4");
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    for p in &mut game.public.players {
        p.supply.food = 10;
    }
    for cell in &mut game.public.players[0].farm[11..=14] {
        cell.stable = true;
    }
    if with_b165 {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "B165");
        }
        game.cards.undealt.retain(|id| id != "B165");
        game.public.players[0].played_cards.push("B165".to_string());
    }
    game
}

fn seed_grain_fields(game: &mut Game, cells_and_counts: &[(usize, u8)]) {
    for &(cell, remaining) in cells_and_counts {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining,
        };
    }
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

struct B165HarvestPolicy {
    p0_fields: Vec<usize>,
}

impl HarvestDetailPolicy for B165HarvestPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.player_id == 0 {
            plan.b165_grain_fields = self.p0_fields.clone();
        }
        plan
    }
}

#[test]
fn b165_registered_in_band_b_and_requires_four_players() {
    let band_b = CardSet {
        definitions: verified_band_b_cards(),
    };
    let card = band_b
        .definition("B165")
        .expect("B165 definition present in verified_band_b_cards");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::MinimumPlayers(4),
    }));
    assert!(card
        .effects
        .contains(&CardEffect::BeforeHarvestDiscardFieldGrainForBoars {
            tiers: vec![(1, 1), (3, 2), (4, 3)],
        }));

    // Absent from the 2-player basic preset and 2p/3p experimental pools;
    // projecting B165 alone for 2 or 3 players is rejected because it is 4p-only.
    let preset_2p = verified_basic_card_set(2).expect("2p preset");
    assert!(preset_2p.definition("B165").is_none());
    assert!(card_set_for_game(2, true).definition("B165").is_none());
    assert!(card_set_for_game(3, true).definition("B165").is_none());
    assert!(card_set_for_game(4, true).definition("B165").is_some());

    let b165_only = CardSet {
        definitions: vec![card.clone()],
    };
    assert!(b165_only.projected_for_players(2).is_err());
    assert!(b165_only.projected_for_players(3).is_err());
    let projected_4p = b165_only.projected_for_players(4).expect("4p projection");
    assert!(projected_4p.definition("B165").is_some());
}

/// Spec case `B165-discard-1`: discard 1 grain from 1 field before harvest => +1 boar.
/// Also verifies `before_harvest` timing: a 1-grain field becomes empty before the
/// field phase (yielding 0 grain), whereas a 2-grain field still yields 1 grain.
#[test]
fn b165_discard_1_grain_before_harvest_gains_1_boar() {
    let mut game = b165_harvest_fixture(true);
    seed_grain_fields(&mut game, &[(1, 1), (2, 2)]);
    let policy = B165HarvestPolicy { p0_fields: vec![1] };

    game.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("B165 1-grain discard must succeed");
    game.validate().expect("game invariants hold after harvest");

    let p0 = &game.public.players[0];
    assert_eq!(p0.animal_count(Animal::Boar), 1, "1 grain -> 1 boar");
    assert_eq!(
        p0.farm[1].tile,
        Tile::Field {
            crop: None,
            remaining: 0,
        },
        "cell 1 grain discarded before field phase -> empty field"
    );
    assert_eq!(
        p0.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        },
        "cell 2 untouched by B165 -> harvested 1 grain in field phase"
    );
    assert_eq!(
        p0.supply.grain, 1,
        "only cell 2 yielded 1 grain in field phase"
    );
}

/// Spec case `B165-discard-3`: discard 3 grain from 3 separate fields before harvest
/// => gain 2 boars. Because B165 fires BEFORE harvest, those 2 boars form a breeding
/// pair and breed a 3rd boar during the same harvest's breeding phase!
#[test]
fn b165_discard_3_grain_from_separate_fields_gains_2_boars_and_breeds() {
    let mut game = b165_harvest_fixture(true);
    seed_grain_fields(&mut game, &[(1, 2), (2, 2), (3, 1)]);
    let policy = B165HarvestPolicy {
        p0_fields: vec![1, 2, 3],
    };

    game.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("B165 3-grain discard must succeed");
    game.validate().expect("game invariants hold after harvest");

    let p0 = &game.public.players[0];
    // 2 boars gained before harvest + 1 boar bred in the same harvest's breeding phase.
    assert_eq!(
        p0.animal_count(Animal::Boar),
        3,
        "3 grain -> 2 boars before harvest, which breed to 3 boars"
    );
    // Cell 1 (2 -> 1 before harvest -> 0 after field phase), cell 2 (2 -> 1 -> 0),
    // cell 3 (1 -> 0 before harvest -> 0 yielded). Total harvested = 2 grain.
    assert_eq!(p0.supply.grain, 2);
    for cell in [1, 2, 3] {
        assert_eq!(
            p0.farm[cell].tile,
            Tile::Field {
                crop: None,
                remaining: 0,
            }
        );
    }
}

/// Spec case `B165-discard-4`: discard 4 grain from 4 separate fields before harvest
/// => gain 3 boars (plus 1 bred in breeding phase => 4 boars total in 4 stables).
#[test]
fn b165_discard_4_grain_from_separate_fields_gains_3_boars() {
    let mut game = b165_harvest_fixture(true);
    seed_grain_fields(&mut game, &[(1, 1), (2, 1), (3, 1), (4, 1)]);
    let policy = B165HarvestPolicy {
        p0_fields: vec![1, 2, 3, 4],
    };

    game.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("B165 4-grain discard must succeed");
    game.validate().expect("game invariants hold after harvest");

    let p0 = &game.public.players[0];
    // 3 boars gained before harvest + 1 boar bred in breeding phase = 4 boars.
    assert_eq!(p0.animal_count(Animal::Boar), 4);
    assert_eq!(
        p0.supply.grain, 0,
        "all 4 single-grain fields were emptied before field phase"
    );
}

#[test]
fn b165_decline_empty_plan_leaves_fields_untouched() {
    let mut game = b165_harvest_fixture(true);
    seed_grain_fields(&mut game, &[(1, 1), (2, 1), (3, 1)]);
    let policy = B165HarvestPolicy { p0_fields: vec![] };

    game.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("declining B165 must succeed");

    let p0 = &game.public.players[0];
    assert_eq!(p0.animal_count(Animal::Boar), 0);
    assert_eq!(p0.supply.grain, 3);
}

#[test]
fn b165_rejects_invalid_counts_duplicates_and_out_of_bounds() {
    // Count 2 is not a printed tier (only 0, 1, 3, 4).
    let plan_two = FeedingPlan {
        b165_grain_fields: vec![1, 2],
        ..Default::default()
    };
    assert!(plan_two.validate().is_err());

    // Count 5 exceeds maximum tier.
    let plan_five = FeedingPlan {
        b165_grain_fields: vec![1, 2, 3, 4, 6],
        ..Default::default()
    };
    assert!(plan_five.validate().is_err());

    // Duplicate field index violates "from separate fields" (別々の畑から).
    let plan_dup = FeedingPlan {
        b165_grain_fields: vec![1, 1, 2],
        ..Default::default()
    };
    assert!(plan_dup.validate().is_err());

    // Out-of-bounds farm cell index.
    let plan_oob = FeedingPlan {
        b165_grain_fields: vec![FARM_CELLS],
        ..Default::default()
    };
    assert!(plan_oob.validate().is_err());
}

#[test]
fn b165_rejects_non_grain_fields_atomically_and_requires_card() {
    // Missing B165 card in played_cards.
    let mut no_card = b165_harvest_fixture(false);
    seed_grain_fields(&mut no_card, &[(1, 2)]);
    let err = no_card.apply_with_harvest_policy(
        place_day_laborer(),
        &B165HarvestPolicy { p0_fields: vec![1] },
    );
    assert!(err.is_err(), "cannot invoke B165 without owning B165");

    // Vegetable field listed alongside valid grain fields -> rejected atomically.
    let mut veg_game = b165_harvest_fixture(true);
    seed_grain_fields(&mut veg_game, &[(1, 2), (2, 2)]);
    veg_game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    let err = veg_game.apply_with_harvest_policy(
        place_day_laborer(),
        &B165HarvestPolicy {
            p0_fields: vec![1, 2, 3],
        },
    );
    assert!(err.is_err(), "vegetable field must be rejected");
    // Atomic rollback: cell 1 still has 2 grain and 0 boars were added.
    assert_eq!(
        veg_game.public.players[0].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        }
    );
    assert_eq!(veg_game.public.players[0].animal_count(Animal::Boar), 0);

    // Empty field rejected.
    let mut empty_field = b165_harvest_fixture(true);
    empty_field.public.players[0].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(empty_field
        .apply_with_harvest_policy(
            place_day_laborer(),
            &B165HarvestPolicy { p0_fields: vec![1] },
        )
        .is_err());
}

#[test]
fn b165_default_feeding_plan_serde_omits_empty_field_and_round_trips() {
    let default_plan = FeedingPlan::default();
    let json = serde_json::to_string(&default_plan).expect("serialize default FeedingPlan");
    assert!(
        !json.contains("b165_grain_fields"),
        "empty b165_grain_fields must be omitted for log/snapshot compatibility"
    );
    let back: FeedingPlan = serde_json::from_str(&json).expect("deserialize default FeedingPlan");
    assert_eq!(back, default_plan);

    let active_plan = FeedingPlan {
        b165_grain_fields: vec![1, 2, 3],
        ..Default::default()
    };
    let active_json = serde_json::to_string(&active_plan).expect("serialize active FeedingPlan");
    let active_back: FeedingPlan =
        serde_json::from_str(&active_json).expect("deserialize active FeedingPlan");
    assert_eq!(active_back, active_plan);
}
