//! E091 畑作り (Plow Builder) scenario tests.
//!
//! Printed text (BGA Agricola card wiki ?p=2662):
//! 大きい進歩の家具製作所を「小さい進歩」アクションでも建設できる。
//! 収穫の間に家具製作所(またはその改良進歩)を使うとき、食料1を支払って畑1を耕せる。
//!
//! First half — the Joinery (家具製作所) major becomes buildable through a
//! Minor Improvement (MeetingPlace) action, restricted to Joinery alone. This
//! reuses the D026/E024 `AllowMajorViaMinor` purchase path with the narrower
//! `PassiveRule::JoineryViaMinor` scope, so the tests below assert the engine
//! gate (`Detail::Buy` on MeetingPlace) plus the policy's deterministic buy.
//!
//! Second half — during the harvest field phase the owner may pay 1 food to
//! plow 1 field. Executed plan-driven by `FeedingPlan::e091_plow_buys`.

use agricola_re_ai::cards::{verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Config, Game, Improvement, Space, Tile};
use std::collections::BTreeSet;

/// The E091 definition lives in the E-band module; pull it into a fixture set
/// so a card game can deal it (the E deck is not part of the A/B preset).
fn set_with_e091() -> CardSet {
    let mut set = verified_basic_card_set(2).unwrap();
    let definition = agricola_re_ai::cards::verified_band_e_cards()
        .into_iter()
        .find(|c| c.id == "E091")
        .expect("E091 must be defined in the E band");
    set.definitions.push(definition);
    set
}

fn definition() -> agricola_re_ai::cards::CardDefinition {
    agricola_re_ai::cards::verified_band_e_cards()
        .into_iter()
        .find(|c| c.id == "E091")
        .expect("E091 must be defined in the E band")
}

#[test]
fn e091_is_a_costless_zero_point_occupation_with_both_halves() {
    let card = definition();
    assert_eq!(
        card.kind,
        agricola_re_ai::cards::CardKind::Occupation,
        "E091 is an occupation"
    );
    assert!(card.cost.is_empty(), "the printed card has no cost");
    assert_eq!(card.points, 0, "the printed card scores 0");
    let tags: Vec<&str> = card.effects.iter().map(|e| e.public_tag()).collect();
    assert!(
        tags.contains(&"harvest_field_pay_food_to_plow"),
        "the harvest purchase must be represented, got {tags:?}"
    );
    assert!(
        tags.contains(&"passive"),
        "the Joinery-as-minor half must be represented, got {tags:?}"
    );
    // The card must not be in the A/B two-player preset (E deck).
    let preset = verified_basic_card_set(2).unwrap();
    assert!(preset.definition("E091").is_none());
    // But it must be part of the full E band so the registry serves it.
    assert!(set_with_e091().definition("E091").is_some());
}

/// First half, positive: an E091 holder with the Joinery still in the market
/// and enough wood may buy it with the MeetingPlace (Minor Improvement) action.
/// MeetingPlace costs 1 food to enter in the 2-player game, so the fixture
/// stocks food and wood and asserts the purchase lands.
#[test]
fn e091_builds_joinery_with_a_minor_improvement_action() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    let p = &mut g.public.players[0];
    p.supply.food = 5;
    p.supply.wood = 10;
    p.supply.stone = 10;
    p.supply.clay = 5;
    p.supply.reed = 5;
    g.public.active_player = 0;
    assert!(
        g.public.improvement_market.contains(&Improvement::Joinery),
        "fixture precondition: Joinery must be in the market"
    );

    g.apply_with_harvest_policy(
        Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        },
        &SimpleHarvestDetails,
    )
    .expect("E091 must allow buying Joinery on MeetingPlace");

    assert!(
        g.public.players[0]
            .improvements
            .contains(&Improvement::Joinery),
        "Joinery must be built"
    );
    assert!(
        !g.public.improvement_market.contains(&Improvement::Joinery),
        "Joinery must leave the market"
    );
}

/// First half, scope: E091 names the Joinery only, so the same action must
/// still reject another major (Pottery) — the passive is not a general
/// `AllowMajorViaMinor`.
#[test]
fn e091_does_not_allow_other_majors_on_the_minor_action() {
    let mut g = neutral_game();
    teleport_into_play(&mut g, &["E091"]);
    let p = &mut g.public.players[0];
    p.supply.food = 5;
    p.supply.wood = 10;
    p.supply.stone = 10;
    p.supply.clay = 5;
    p.supply.reed = 5;
    g.public.active_player = 0;
    assert!(g.public.improvement_market.contains(&Improvement::Pottery));

    let err = g
        .apply_with_harvest_policy(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::Buy {
                    improvement: Improvement::Pottery,
                    instant_bake: 0,
                },
            },
            &SimpleHarvestDetails,
        )
        .expect_err("E091 must not permit a non-Joinery major");
    assert!(
        err.contains("not allowed on MeetingPlace"),
        "unexpected error: {err}"
    );
}

/// First half, negative control: without E091 the same Joinery purchase on
/// MeetingPlace stays illegal, so the allowance above really comes from the
/// card.
#[test]
fn joinery_is_not_buyable_on_meeting_place_without_e091() {
    let mut g = neutral_game();
    let p = &mut g.public.players[0];
    p.supply.food = 5;
    p.supply.wood = 10;
    p.supply.stone = 10;
    p.supply.clay = 5;
    p.supply.reed = 5;
    g.public.active_player = 0;

    let err = g
        .apply_with_harvest_policy(
            Action {
                space: Space::MeetingPlace,
                detail: Detail::Buy {
                    improvement: Improvement::Joinery,
                    instant_bake: 0,
                },
            },
            &SimpleHarvestDetails,
        )
        .expect_err("without the card, MeetingPlace cannot buy a major");
    assert!(
        err.contains("not allowed on MeetingPlace"),
        "unexpected error: {err}"
    );
}

/// Second half: during the harvest field phase the owner pays 1 food and
/// plows 1 field. Food 2 -> 1, fields 1 -> 2 (spec case E091-harvest-plow).
#[test]
fn e091_pays_one_food_to_plow_one_field_at_the_harvest() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    give_joinery(&mut g);
    {
        let p = &mut g.public.players[0];
        p.supply.food = 2;
        p.supply.grain = 6;
    }
    let fields_before = g.public.players[0].fields();
    assert_eq!(fields_before, 1, "fixture precondition: exactly one field");

    // Feed from grain first so the 1 food spent on the plow is observable
    // (the default order eats stored food first).
    let plan = agricola_re_ai::harvest::FeedingPlan {
        priorities: grain_first(),
        e091_plow_buys: 1,
        ..Default::default()
    };
    let policy = FixedFeeding::new(plan);
    g.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &policy,
    )
    .expect("E091 purchase must resolve");

    let p = &g.public.players[0];
    assert_eq!(p.supply.food, 1, "the purchase spends exactly 1 food");
    assert_eq!(p.fields(), 2, "the purchase plows exactly 1 field");
    assert_eq!(p.begging, 0);
}

/// Second half, declining: leaving `e091_plow_buys` at 0 keeps the food and
/// the field count unchanged even though the owner could have bought.
#[test]
fn e091_purchase_is_optional() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    give_joinery(&mut g);
    // Spare food beyond the meal, then an explicit zero-purchase plan.
    g.public.players[0].supply.food = 5;
    g.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &FixedFeeding::new(Default::default()),
    )
    .expect("a declined purchase must not fail the harvest");
    let p = &g.public.players[0];
    assert_eq!(p.supply.food, 1, "only the 4-food meal is eaten");
    assert_eq!(p.fields(), 1, "no field is plowed when the plan declines");
}

/// Second half, requirement: without the Joinery the purchase is rejected
/// rather than silently ignored (the printed condition is using the Joinery).
#[test]
fn e091_purchase_requires_the_joinery() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    g.public.players[0].supply.food = 2;
    let plan = agricola_re_ai::harvest::FeedingPlan {
        e091_plow_buys: 1,
        ..Default::default()
    };
    let policy = FixedFeeding::new(plan);
    let err = g
        .apply_with_harvest_policy(day_laborer(), &policy)
        .expect_err("the Joinery is a printed condition");
    assert!(err.contains("Joinery"), "unexpected error: {err}");
}

/// Second half, requirement: without the card the plan may not buy the plow.
#[test]
fn e091_purchase_requires_the_card() {
    let mut g = harvest_ready_game();
    {
        let p = &mut g.public.players[0];
        p.supply.food = 2;
    }
    let plan = agricola_re_ai::harvest::FeedingPlan {
        e091_plow_buys: 1,
        ..Default::default()
    };
    let policy = FixedFeeding::new(plan);
    let err = g
        .apply_with_harvest_policy(day_laborer(), &policy)
        .expect_err("the printed card is required");
    assert!(err.contains("e091"), "unexpected error: {err}");
}

/// Second half, cap: the printed text allows one purchase per harvest.
#[test]
fn e091_plan_rejects_more_than_one_purchase() {
    let plan = agricola_re_ai::harvest::FeedingPlan {
        e091_plow_buys: 2,
        ..Default::default()
    };
    let err = plan
        .validate()
        .expect_err("two purchases exceed the printed cap");
    assert!(err.contains("e091"), "unexpected error: {err}");
}

/// Second half, affordability: a holder with no food cannot buy the plow.
#[test]
fn e091_purchase_requires_the_food() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    give_joinery(&mut g);
    g.public.players[0].supply.food = 0;
    let plan = agricola_re_ai::harvest::FeedingPlan {
        e091_plow_buys: 1,
        ..Default::default()
    };
    let policy = FixedFeeding::new(plan);
    // The harvest transaction rolls back on error, so the committed game must
    // be untouched after the rejection.
    let before = g.state_hash();
    let err = g
        .apply_with_harvest_policy(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            &policy,
        )
        .expect_err("no food means no purchase");
    assert!(err.contains("food"), "unexpected error: {err}");
    assert_eq!(g.state_hash(), before, "a rejected purchase must roll back");
}

// --- fixtures -------------------------------------------------------------

/// A feeding policy that always returns the same plan for the given player
/// and a default plan for everyone else (the harvest plans every seat).
struct FixedFeeding {
    player: usize,
    plan: agricola_re_ai::harvest::FeedingPlan,
}

impl FixedFeeding {
    fn new(plan: agricola_re_ai::harvest::FeedingPlan) -> Self {
        Self { player: 0, plan }
    }
}

impl agricola_re_ai::harvest::HarvestDetailPolicy for FixedFeeding {
    fn plan_feeding(
        &self,
        obs: &agricola_re_ai::model::Observation,
    ) -> agricola_re_ai::harvest::FeedingPlan {
        if obs.player_id == self.player {
            self.plan.clone()
        } else {
            agricola_re_ai::harvest::FeedingPlan::default()
        }
    }
}

/// The default feeding order, rotated so grain covers the meal before the
/// stored food that E091 spends.
fn grain_first() -> Vec<agricola_re_ai::harvest::FeedSource> {
    use agricola_re_ai::harvest::FeedSource;
    let mut order = vec![FeedSource::Grain, FeedSource::StoredFood];
    order.extend(
        FeedSource::ALL
            .into_iter()
            .filter(|s| !matches!(s, FeedSource::Grain | FeedSource::StoredFood)),
    );
    order
}

fn day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

/// A two-player fixed-seed game sitting in round 4, one worker short of the
/// harvest, with one plowed field and no crops standing. Mirrors the fixture
/// shape `tests/harvest_feeding.rs` uses for harvest-timing scenarios.
fn harvest_ready_game() -> Game {
    let mut game = neutral_game();
    while game.public.round < 4 {
        game.start_round().unwrap();
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game.public.players[0].supply.food = 0;
    // One empty plowed field so a purchase has somewhere to go.
    game.public.players[0].farm[0].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game
}

/// Round-1 state used by the MeetingPlace tests: nothing pending, no harvest.
fn neutral_game() -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    Game::with_cards(config, set_with_e091()).unwrap()
}

/// Move the Joinery major from the market to player 0. The game invariant
/// (\`model::validate\`) requires market + owned improvements to be exactly
/// \`Improvement::ALL\`, so the card is moved rather than cloned.
fn give_joinery(game: &mut Game) {
    game.public
        .improvement_market
        .retain(|i| *i != Improvement::Joinery);
    game.public.players[0]
        .improvements
        .push(Improvement::Joinery);
}

fn teleport_into_play(game: &mut Game, ids: &[&str]) {
    for id in ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|h| h != id);
        }
        game.cards.undealt.retain(|h| h != id);
        game.public.players[0].played_cards.push(id.to_string());
    }
}

/// Default-policy behaviour: with food to spare the engine's default harvest
/// plan (`SimpleHarvestDetails`) buys the plow without any explicit plan, so a
/// card game that never supplies a custom policy still gets the printed
/// effect. With only enough food for the meal it declines.
#[test]
fn default_policy_buys_the_plow_when_food_is_spare() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    give_joinery(&mut g);
    g.public.players[0].supply.food = 5; // 4 for the 2-adult meal, 1 spare

    g.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("the default plan must complete the harvest");
    let p = &g.public.players[0];
    assert_eq!(p.fields(), 2, "the spare food buys a field");
    assert_eq!(p.supply.food, 0, "4 fed the family, 1 bought the field");
    assert_eq!(p.begging, 0);
}

#[test]
fn default_policy_declines_when_food_only_covers_the_meal() {
    let mut g = harvest_ready_game();
    teleport_into_play(&mut g, &["E091"]);
    give_joinery(&mut g);
    g.public.players[0].supply.food = 4; // exactly the 2-adult meal

    g.apply_with_harvest_policy(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .expect("the default plan must complete the harvest");
    let p = &g.public.players[0];
    assert_eq!(p.fields(), 1, "no spare food, so no field");
    assert_eq!(p.supply.food, 0);
    assert_eq!(p.begging, 0);
}
