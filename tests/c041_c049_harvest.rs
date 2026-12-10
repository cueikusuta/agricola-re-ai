//! C041 農産店 (Farm Store) and C049 ビール屋台 (Beer Stall) driven through the
//! real harvest.
//!
//! Both cards live in the feeding phase, so these tests reuse the shared
//! harvest fixture shape from `tests/harvest_feeding.rs`: a fixed-seed game
//! advanced to round 4 by the real `start_round`, the card teleported into
//! player 0's played area, and one DayLaborer placement (always legal,
//! `Detail::None`) committing the whole harvest through
//! `apply_with_harvest_policy`.
//!
//! Printed cards:
//! - C041 (agricola.cloudfree.jp ?p=3048): after each harvest's feeding phase,
//!   optionally pay 1 food for two DIFFERENT resources or 1 vegetable.
//! - C049 (agricola.cloudfree.jp ?p=3040): during each harvest's feeding
//!   phase, optionally 1 grain -> 5 food per empty stable NOT enclosed by
//!   fences.

use agricola_re_ai::breeding::BreedingPlan;
use agricola_re_ai::cards::{verified_band_c_cards, verified_basic_card_set};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
use agricola_re_ai::model::{Config, Game, Good, Observation, Space, Tile};
use std::collections::BTreeSet;

/// The band-C pool, minus the cards printed for 3+ players only: the two-seat
/// projection rejects a set whose only effects are player-count guarded (C142).
fn two_player_band_c() -> Vec<agricola_re_ai::cards::CardDefinition> {
    verified_band_c_cards()
        .into_iter()
        .filter(|card| {
            !card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    agricola_re_ai::cards::CardEffect::Prerequisite {
                        rule: agricola_re_ai::cards::CardRequirement::MinimumPlayers(min),
                    } if *min > 2
                )
            })
        })
        .collect()
}

fn harvest_fixture() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut set = verified_basic_card_set(2).expect("two-player preset");
    // The band-C pool is intentionally outside the A/B preset, so the cards
    // under test are appended just for this sandbox set.
    for card in two_player_band_c() {
        if ["C041", "C049"].contains(&card.id.as_str())
            && !set.definitions.iter().any(|other| other.id == card.id)
        {
            set.definitions.push(card);
        }
    }
    // C041/C049 must already be in the set BEFORE the deal: `validate()`
    // requires every implemented card to occupy exactly one zone, so a
    // definition appended after `with_cards` would be an orphan.
    let mut game = Game::with_cards(config, set).expect("card game");
    while game.public.round < 4 {
        game.start_round().expect("advance to round 4");
    }
    // One worker short of the harvest for the active seat, the shared
    // `harvest_feeding` fixture shape. This intermediate position is NOT
    // `Game::validate`-clean by design (its `used` set is a placeholder), and
    // it never needs to be: the engine validates the POST-action state, which
    // is a fresh round after the harvest.
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game.public.players[0].supply.food = 10;
    game
}

/// Move each card from wherever the deal put it into player 0's played area.
/// The move is a real zone change: the id is removed from every hand and from
/// `undealt` first, so the "every implemented card has exactly one location"
/// invariant (and therefore the committed `apply` validation) still holds.
fn teleport_into_play(game: &mut Game, ids: &[&str]) {
    for id in ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|h| h != id);
        }
        game.cards.undealt.retain(|h| h != id);
        let points = game
            .card_set
            .definition(id)
            .unwrap_or_else(|| panic!("{id} must be in the set before the deal"))
            .points;
        game.public.players[0].played_cards.push(id.to_string());
        game.public.players[0].card_points += points;
    }
    // The zone partition and the card score ARE invariants the post-harvest
    // validation checks, so prove them here without the worker-placeholder
    // part of `Game::validate`.
    game.cards
        .validate_in_game(&game.card_set, &game.public.players)
        .expect("the card move keeps the card partition and score valid");
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

/// A harvest policy that hands player 0 `plan` and every other seat the
/// default feeding plan.
struct FixedFeeding {
    plan: FeedingPlan,
}

impl HarvestDetailPolicy for FixedFeeding {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == 0 {
            self.plan.clone()
        } else {
            FeedingPlan::default()
        }
    }
    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        BreedingPlan::simple(&obs.public.players[obs.player_id])
    }
}

// ---------------------------- C041 農産店 ----------------------------

#[test]
fn c041_post_feeding_exchange_grants_two_different_resources() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C041"]);
    // Feeding costs 4 food for two family members; the exchange then costs 1.
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c041_receive: Some(vec![Good::Wood, Good::Clay]),
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("C041 harvest applies");
    let p = &g.public.players[0];
    // 10 (fixture food) + 2 (DayLaborer) - 4 (feeding two family members)
    // - 1 (the printed price).
    assert_eq!(p.supply.food, 7, "10 + 2 - 4 - 1");
    assert_eq!(p.supply.wood, 1);
    assert_eq!(p.supply.clay, 1);
    assert_eq!(p.supply.vegetable, 0);
}

#[test]
fn c041_post_feeding_exchange_grants_one_vegetable() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C041"]);
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c041_receive: Some(vec![Good::Vegetable]),
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("C041 harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.supply.food, 7, "10 + 2 - 4 - 1");
    assert_eq!(p.supply.vegetable, 1);
    assert_eq!(p.supply.wood, 0);
}

#[test]
fn c041_is_optional() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C041"]);
    g.apply_with_harvest_policy(place_day_laborer(), &SimpleHarvestDetails)
        .expect("C041 harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.supply.food, 8, "10 + 2 - 4; declining spends nothing");
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.vegetable, 0);
}

/// The exchange is printed AFTER feeding, so it can never pay this harvest's
/// food: an owner with exactly the feeding cost cannot afford it and must
/// resolve to nothing instead of going into debt.
#[test]
fn c041_exchange_runs_after_feeding_not_before() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C041"]);
    // 2 food + the DayLaborer's 2 is exactly the 4 the family owes, leaving
    // nothing for the exchange.
    g.public.players[0].supply.food = 2;
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c041_receive: Some(vec![Good::Wood, Good::Stone]),
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("C041 harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.begging, 0, "the family is fed before the exchange runs");
    assert_eq!(p.supply.food, 0, "the exchange cannot pay, so it declines");
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.stone, 0);
}

/// `preview_harvest` promises the exact post-feeding state, so the C041
/// exchange must appear there too — otherwise the browser would show different
/// goods than the committed harvest grants.
#[test]
fn c041_post_feeding_exchange_shows_up_in_the_preview() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C041"]);
    let plan = FeedingPlan {
        c041_receive: Some(vec![Good::Wood, Good::Stone]),
        ..Default::default()
    };
    let preview = g
        .preview_harvest(
            &place_day_laborer(),
            Some(&[plan.clone(), FeedingPlan::default()]),
        )
        .expect("preview runs the field and feeding phases");
    // Committed harvest from the same position.
    let mut committed = g.clone();
    committed
        .apply_with_harvest_policy(place_day_laborer(), &FixedFeeding { plan: plan.clone() })
        .expect("the same choices commit");
    assert_eq!(
        preview.players[0].supply.wood, committed.public.players[0].supply.wood,
        "preview and commit agree on the received wood"
    );
    assert_eq!(
        preview.players[0].supply.stone, committed.public.players[0].supply.stone,
        "preview and commit agree on the received stone"
    );
    assert_eq!(
        preview.players[0].supply.food, committed.public.players[0].supply.food,
        "preview and commit agree on the food paid"
    );
    assert_eq!(preview.players[0].supply.wood, 1, "the exchange really ran");
}

#[test]
fn c041_without_the_card_changes_nothing() {
    let mut g = harvest_fixture();
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c041_receive: Some(vec![Good::Wood, Good::Clay]),
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.supply.food, 8);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
}

// ---------------------------- C049 ビール屋台 ----------------------------

/// Give player 0 `stables` empty unfenced stables on empty farmyard cells.
fn add_empty_unfenced_stables(g: &mut Game, cells: &[usize]) {
    for i in cells {
        g.public.players[0].farm[*i].tile = Tile::Empty;
        g.public.players[0].farm[*i].stable = true;
        g.public.players[0].farm[*i].stable_animal = None;
    }
}

#[test]
fn c049_feeding_exchange_trades_one_grain_per_empty_unfenced_stable() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C049"]);
    add_empty_unfenced_stables(&mut g, &[9, 10]);
    g.public.players[0].supply.grain = 2;
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c049_buys: 2,
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("C049 harvest applies");
    let p = &g.public.players[0];
    // 2 grain paid for 10 food, which also covers the 4 food feeding cost.
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, 18, "10 + 2 + 10 - 4");
    assert_eq!(p.begging, 0);
}

#[test]
fn c049_is_capped_by_the_qualifying_stable_count() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C049"]);
    add_empty_unfenced_stables(&mut g, &[9]);
    g.public.players[0].supply.grain = 3;
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c049_buys: 3,
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("C049 harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.supply.grain, 2, "only one qualifying stable");
    assert_eq!(p.supply.food, 13, "10 + 2 + 5 - 4");
}

#[test]
fn c049_ignores_stables_enclosed_by_fences() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C049"]);
    // A stable standing on a pasture cell is fenced by construction: the
    // engine models a fenced region as `Tile::Pasture` plus a `Pasture` entry,
    // and `validate_player_state` requires `fences` to be EXACTLY the region's
    // border, so the fence set comes from the same canonical helper the engine
    // uses (`ScoreBonusRule::UnfencedStables` is the same complement).
    let cells = vec![8, 9];
    for cell in &cells {
        g.public.players[0].farm[*cell].tile = Tile::Pasture { id: 0 };
    }
    g.public.players[0].farm[8].stable = true;
    g.public.players[0].fences = agricola_re_ai::model::pasture_border(&cells);
    g.public.players[0]
        .pastures
        .push(agricola_re_ai::model::Pasture {
            id: 0,
            cells,
            animal: None,
            quantity: 0,
        });
    g.public.players[0].supply.grain = 2;
    let policy = FixedFeeding {
        plan: FeedingPlan {
            c049_buys: 1,
            ..Default::default()
        },
    };
    g.apply_with_harvest_policy(place_day_laborer(), &policy)
        .expect("C049 harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.supply.grain, 2, "a fenced stable never qualifies");
    assert_eq!(p.supply.food, 8, "10 + 2 - 4; no exchange happened");
}

#[test]
fn c049_is_optional() {
    let mut g = harvest_fixture();
    teleport_into_play(&mut g, &["C049"]);
    add_empty_unfenced_stables(&mut g, &[9]);
    g.public.players[0].supply.grain = 2;
    g.apply_with_harvest_policy(place_day_laborer(), &SimpleHarvestDetails)
        .expect("C049 harvest applies");
    let p = &g.public.players[0];
    assert_eq!(p.supply.grain, 2, "declining keeps the grain");
    assert_eq!(p.supply.food, 8);
}

/// The plan must round-trip through the JSON the web/API layers hand the
/// engine, or a browser-committed harvest would silently drop the choice.
#[test]
fn c049_and_c041_plans_round_trip_through_json() {
    let plan = FeedingPlan {
        c049_buys: 2,
        c041_receive: Some(vec![Good::Wood, Good::Clay]),
        ..Default::default()
    };
    let json = serde_json::to_value(&plan).expect("serialize plan");
    let back: FeedingPlan = serde_json::from_value(json).expect("deserialize plan");
    assert_eq!(back.c049_buys, 2);
    assert_eq!(back.c041_receive, Some(vec![Good::Wood, Good::Clay]));
    // A pre-C041/C049 client payload stays loadable and means "decline": the
    // two new fields are serde-defaulted, so the older keys are enough.
    let legacy: FeedingPlan = serde_json::from_value(serde_json::json!({
        "priorities": [
            "stored_food", "joinery", "pottery", "basketry",
            "vegetables", "grain", "sheep", "boar", "cattle"
        ],
        "preserve_pairs_first": true
    }))
    .expect("legacy payload");
    assert_eq!(legacy.c049_buys, 0);
    assert_eq!(legacy.c041_receive, None);
}

#[test]
fn c041_and_c049_plans_validate() {
    FeedingPlan {
        c049_buys: 4,
        c041_receive: Some(vec![Good::Reed, Good::Stone]),
        ..Default::default()
    }
    .validate()
    .expect("both printed choices are legal");

    // Above the printed stable count.
    assert!(FeedingPlan {
        c049_buys: 5,
        ..Default::default()
    }
    .validate()
    .is_err());
    // Two identical goods are not "two different resources".
    assert!(FeedingPlan {
        c041_receive: Some(vec![Good::Wood, Good::Wood]),
        ..Default::default()
    }
    .validate()
    .is_err());
    // Food is paid, never received.
    assert!(FeedingPlan {
        c041_receive: Some(vec![Good::Food]),
        ..Default::default()
    }
    .validate()
    .is_err());
    // Three goods are not a printed option.
    assert!(FeedingPlan {
        c041_receive: Some(vec![Good::Wood, Good::Clay, Good::Reed]),
        ..Default::default()
    }
    .validate()
    .is_err());
    // An empty receive set is not a choice.
    assert!(FeedingPlan {
        c041_receive: Some(vec![]),
        ..Default::default()
    }
    .validate()
    .is_err());
}
