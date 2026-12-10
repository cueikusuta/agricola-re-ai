//! D155 黒檀細工職人 (Ebonist) and D133 ビール露店経営者 (Beer Tent Operator):
//! the two feeding-phase conversions, driven through the same one-shot harvest
//! path as the other feeding-plan cards (`tests/harvest_feeding.rs`).
//!
//! Printed texts:
//! - D155: each harvest the owner may turn exactly 1 wood into 1 food and
//!   1 grain (agricola.cloudfree.jp ?p=2766).
//! - D133: during the harvest feeding phase the owner may turn 1 wood + 1
//!   grain into 1 bonus point and 2 food (agricola.cloudfree.jp ?p=2788).
//!
//! D155/D133 are 4-player-only / 3+-player cards, so the fixture builds a real
//! four-player catalog that actually carries them instead of a two-player
//! preset plus a teleported definition.

use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Observation, Space};
use std::collections::BTreeSet;

/// A four-player game at round 4, one worker short of the harvest, with `id`
/// already played by player 0.
fn harvest_fixture(id: &str) -> Game {
    let config = Config {
        players: 4,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let set = agricola_re_ai::cards::card_set_for_game(4, true);
    assert!(
        set.definition(id).is_some(),
        "the 4-player catalog must carry {id}"
    );
    let mut game = Game::with_cards(config, set).expect("four-player game");
    while game.public.round < 4 {
        game.start_round().expect("round start");
    }
    // The card is already in play for player 0: remove it from whichever hand
    // or from the undealt pile so the card partition stays valid.
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|h| h != id);
    }
    game.cards.undealt.retain(|h| h != id);
    game.public.players[0].played_cards.push(id.to_string());

    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game.public.players[0].supply.food = 10;
    game
}

fn place_day_laborer() -> Action {
    Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    }
}

/// A policy that opts player 0 into the D155 exchange when they hold the card.
struct OptInD155;
impl HarvestDetailPolicy for OptInD155 {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.public.players[obs.player_id]
            .played_cards
            .iter()
            .any(|c| c == "D155")
        {
            plan.d155_wood = true;
        }
        plan
    }
}

/// A policy that opts player 0 into the D133 exchange when they hold the card.
struct OptInD133;
impl HarvestDetailPolicy for OptInD133 {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        if obs.public.players[obs.player_id]
            .played_cards
            .iter()
            .any(|c| c == "D133")
        {
            plan.d133_brew = true;
        }
        plan
    }
}

#[test]
fn d155_turns_one_wood_into_one_food_and_one_grain() {
    let mut g = harvest_fixture("D155");
    g.public.players[0].supply.wood = 1;
    g.apply_with_harvest_policy(place_day_laborer(), &OptInD155)
        .expect("the D155 exchange must complete the harvest");
    let p = &g.public.players[0];
    assert_eq!(p.supply.wood, 0, "the exchange spends exactly 1 wood");
    assert_eq!(
        p.supply.grain, 1,
        "the exchange yields 1 grain on top of the field yield"
    );
    assert_eq!(
        p.supply.food, 9,
        "food 10 - 2 (two family members) + 1 (exchange) = 9"
    );
}

#[test]
fn d155_is_optional_and_needs_the_wood() {
    // A plan that declines leaves the wood alone; a plan that opts in without
    // the wood in supply resolves to nothing (never a partial exchange).
    let mut declined = harvest_fixture("D155");
    declined.public.players[0].supply.wood = 1;
    struct Decline;
    impl HarvestDetailPolicy for Decline {
        fn plan_feeding(&self, _: &Observation) -> FeedingPlan {
            FeedingPlan::default()
        }
    }
    declined
        .apply_with_harvest_policy(place_day_laborer(), &Decline)
        .expect("declining must complete the harvest");
    assert_eq!(
        declined.public.players[0].supply.wood, 1,
        "declining keeps the wood"
    );
    assert_eq!(declined.public.players[0].supply.grain, 0);

    let mut poor = harvest_fixture("D155");
    poor.public.players[0].supply.wood = 0;
    poor.apply_with_harvest_policy(place_day_laborer(), &OptInD155)
        .expect("opting in without wood must still complete the harvest");
    assert_eq!(
        poor.public.players[0].supply.grain, 0,
        "no wood, no exchange"
    );
    assert_eq!(
        poor.public.players[0].supply.food, 8,
        "only the cost of feeding"
    );
}

#[test]
fn d133_turns_wood_and_grain_into_a_point_and_two_food() {
    let mut g = harvest_fixture("D133");
    g.public.players[0].supply.wood = 1;
    g.public.players[0].supply.grain = 1;
    let points_before = g.public.players[0].bonus_points;
    g.apply_with_harvest_policy(place_day_laborer(), &OptInD133)
        .expect("the D133 exchange must complete the harvest");
    let p = &g.public.players[0];
    assert_eq!(p.supply.wood, 0, "the exchange spends 1 wood");
    assert_eq!(p.supply.grain, 0, "the exchange spends 1 grain");
    assert_eq!(
        p.bonus_points,
        points_before + 1,
        "the printed reward includes 1 bonus point"
    );
    assert_eq!(
        p.supply.food, 10,
        "food 10 - 2 (two family members) + 2 (exchange) = 10"
    );
}

#[test]
fn d133_is_optional_and_needs_both_goods() {
    let mut poor = harvest_fixture("D133");
    poor.public.players[0].supply.wood = 1;
    poor.public.players[0].supply.grain = 0;
    let points_before = poor.public.players[0].bonus_points;
    poor.apply_with_harvest_policy(place_day_laborer(), &OptInD133)
        .expect("opting in without grain must still complete the harvest");
    assert_eq!(
        poor.public.players[0].supply.wood, 1,
        "a half-available exchange spends nothing"
    );
    assert_eq!(poor.public.players[0].bonus_points, points_before);
}

#[test]
fn the_exchange_fields_are_defaulted_for_existing_replays() {
    // `#[serde(default)]` keeps older recorded plans deserializable: a plan
    // recorded before these fields existed must decode as "declined".
    let plan: FeedingPlan = serde_json::from_str(
        r#"{"priorities":["stored_food","grain","vegetables","sheep","boar","cattle"],"preserve_pairs_first":true}"#,
    )
    .expect("a legacy feeding plan must still decode");
    assert!(!plan.d155_wood, "legacy plans decline the Ebonist exchange");
    assert!(
        !plan.d133_brew,
        "legacy plans decline the Beer Tent exchange"
    );
}
