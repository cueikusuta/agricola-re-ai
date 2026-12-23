//! B082 資産価値 (Asset Value) scenario tests against the printed definition
//! (`data/bga-card-specs/B082.json`, spec review notes) and the
//! 収穫後任意購入トリガー vocabulary (`crate::harvest_and_trigger_ops`).
//! `tests/` is a protected path in this change, so the suite sits with the
//! other card-event scenario suites.
//!
//! Printed text (BGA reference ?p=3175, summarised): after each harvest, you
//! may buy exactly one building resource — 1 food -> 1 wood, 1 food -> 1 clay,
//! 2 food -> 1 reed, or 2 food -> 1 stone.
//!
//! The ordinary end-of-harvest tail no longer buys on the player's behalf.
//! A dedicated resumable purchase precedes final harvest exchanges.

use super::*;
use crate::cards::{verified_band_b_cards, verified_band_d_cards, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest_and_trigger_ops::{AssetValuePurchase, PostHarvestPurchaseChoice};
use crate::model::{Config, Game, Good, Player, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const SPEC: &str = include_str!("../../data/bga-card-specs/B082.json");

/// The registered B082 definition from the band-B catalog.
fn b082() -> crate::cards::CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B082")
        .expect("B082 must be defined in verified_band_b_cards")
}

/// One seat holding B082 with `food` food, and the dispatcher storages.
struct Tail {
    set: CardSet,
    players: Vec<Player>,
    cards: crate::cards::CardState,
    budget: u32,
    uses: BTreeMap<String, u32>,
    limits: BTreeMap<String, u32>,
}

impl Tail {
    fn new(food: u32) -> Self {
        let mut player = Player::new(0, food);
        player.played_cards = vec!["B082".into()];
        Self {
            set: CardSet {
                definitions: verified_band_b_cards(),
            },
            players: vec![player],
            cards: crate::cards::CardState::default(),
            budget: 64,
            uses: BTreeMap::new(),
            limits: BTreeMap::new(),
        }
    }

    /// Fire the harvest-tail dispatcher for the owner at `round`.
    fn fire(&mut self, round: u8) {
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &self.set,
            0,
            &mut self.cards,
            &mut self.players,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut self.budget,
            &mut self.uses,
            &self.limits,
            &mut pending,
            false,
        )
        .expect("harvest-tail dispatch resolves");
        assert!(pending.is_none(), "the harvest tail never pauses");
    }

    fn supply(&self) -> &crate::model::Supply {
        &self.players[0].supply
    }
}

/// The registered card and the structured spec both match the printed text:
/// minor improvement, cost none, 0 points, no use limit, stays in the played
/// area, and carries exactly the after-harvest optional purchase effect.
#[test]
fn b082_definition_matches_printed_text_and_spec() {
    let card = b082();
    assert_eq!(card.kind, CardKind::MinorImprovement, "minor improvement");
    assert!(card.cost.is_empty(), "the printed cost is none");
    assert_eq!(card.points, 0, "the printed points are 0");
    assert!(card.use_limit.is_none(), "no printed use limit");
    assert_eq!(
        card.post_play,
        crate::cards::PostPlayDestination::PlayedArea,
        "the card stays in the played area"
    );
    assert_eq!(
        card.effects,
        vec![CardEffect::AfterHarvestOptionalPurchase],
        "exactly one after-harvest optional purchase effect"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B082 spec parses");
    assert_eq!(spec["card_id"], "B082", "spec names the card");
    assert_eq!(
        spec["identity"]["name_ja"], "資産価値",
        "spec keeps the printed name"
    );
    assert_eq!(
        spec["play"]["cost"].as_array().map(Vec::len),
        Some(0),
        "spec records no play cost"
    );
    assert_eq!(
        spec["play"]["printed_points"], 0,
        "spec records 0 printed points"
    );
    assert_eq!(
        spec["effects"][0]["trigger"], "harvest_end",
        "spec trigger is the end of each harvest"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["max_total"], 1,
        "spec allows at most one purchase per harvest"
    );
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["offers"]
            .as_array()
            .map(Vec::len),
        Some(4),
        "spec records the four printed purchase options"
    );
    assert_eq!(
        spec["post_play"]["destination"], "played_area",
        "spec destination is the played area"
    );
}

fn b082_dealt_game() -> Game {
    b082_dealt_game_with_owner(0)
}

fn b082_dealt_game_with_owner(owner: usize) -> Game {
    let mut definitions = vec![
        b082(),
        verified_band_d_cards()
            .into_iter()
            .find(|card| card.id == "D099")
            .unwrap(),
    ];
    let mut hands = vec![Vec::new(); 4];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            if seat == owner {
                hand.push(
                    match kind {
                        CardKind::Occupation => "D099",
                        CardKind::MinorImprovement => "B082",
                        // The fixture loop deals the two deck kinds only.
                        CardKind::MultiType => {
                            unreachable!("fixture deals occupation/minor kinds only")
                        }
                    }
                    .to_string(),
                );
            }
            for n in 0..if seat == owner { 6 } else { 7 } {
                let id = format!("B082_FIXTURE_{seat}_{kind:?}_{n}");
                hand.push(id.clone());
                definitions.push(crate::cards::CardDefinition {
                    id,
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 42,
            additional_action_space_enabled: true,
        },
        CardSet { definitions },
        hands,
        owner,
    )
    .unwrap()
}

fn b082_round(game: &mut Game, extra_food: bool) -> Transition {
    let last = b082_up_to_last_worker(game, extra_food);
    game.apply_with_decisions(last).unwrap()
}

pub(crate) fn b082_before_r4_web_final_worker(owner: usize) -> (Game, Action) {
    let mut game = b082_dealt_game_with_owner(owner);
    for _ in 1..4 {
        assert_eq!(b082_round(&mut game, true), Transition::Completed);
    }
    let last = b082_up_to_last_worker(&mut game, true);
    assert_eq!(game.public.round, 4);
    assert!(game.will_harvest_after_work());
    (game, last)
}

fn b082_up_to_last_worker(game: &mut Game, extra_food: bool) -> Action {
    let round = game.public.round;
    let (first, detail) = match round {
        1 => (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "B082".into(),
            },
        ),
        2 => (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "D099".into(),
            },
        ),
        3 => (Space::ResourceMarket, Detail::None),
        _ => (
            if round >= 5 {
                Space::ResourceMarket
            } else {
                Space::Grove
            },
            Detail::None,
        ),
    };
    let second = if round == 1 || round == 4 && extra_food || round >= 5 {
        Space::DayLaborer
    } else {
        Space::Copse
    };
    for (space, detail) in [
        (first, detail),
        (Space::ClayPit, Detail::None),
        (Space::ReedBank, Detail::None),
        (Space::GrainSeeds, Detail::None),
        (second, Detail::None),
        (Space::Fishing, Detail::None),
        (Space::TravelingPlayers, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    Action {
        space: Space::Forest,
        detail: Detail::None,
    }
}

fn buy(game: &mut Game, good: Option<Good>) -> Result<Transition, String> {
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: json!({"purchase":good}),
    })
}

#[test]
fn b082_no_implicit_buy_in_the_harvest_tail() {
    let mut tail = Tail::new(5);
    let before = tail.supply().clone();
    tail.fire(4);
    tail.fire(5);
    assert_eq!(tail.supply(), &before);
}

#[test]
fn b082_four_choices_decline_and_actual_save_replay() {
    let mut game = b082_dealt_game();
    for _ in 1..4 {
        assert!(matches!(b082_round(&mut game, true), Transition::Completed));
    }
    assert!(matches!(b082_round(&mut game, true), Transition::Paused(_)));
    let pending = game.pending().unwrap();
    assert_eq!(pending.player, 0);
    assert_eq!(
        pending
            .asset_value_options()
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        4
    );
    let saved = game.save_json().unwrap();
    for purchase in [
        Some(Good::Wood),
        Some(Good::Clay),
        Some(Good::Reed),
        Some(Good::Stone),
        None,
    ] {
        let mut branch = Game::load_json(&saved).unwrap();
        let before = branch.public.players[0].supply.clone();
        let expected_choice = AssetValuePurchase::ALL
            .into_iter()
            .find(|item| Some(item.good()) == purchase);
        assert!(matches!(
            buy(&mut branch, purchase).unwrap(),
            Transition::Completed
        ));
        assert_eq!(branch.public.round, 5);
        let mut expected = before;
        if let Some(choice) = expected_choice {
            crate::harvest_and_trigger_ops::apply_asset_value_purchase(&mut expected, choice)
                .unwrap();
        }
        assert_eq!(branch.public.players[0].supply, expected);
        let replay = Game::load_json(&branch.save_json().unwrap()).unwrap();
        assert_eq!(replay.public, branch.public);
    }
}

#[test]
fn b082_failed_purchase_leaves_same_offer_before_eligible_retry() {
    let mut game = b082_dealt_game();
    for _ in 1..4 {
        b082_round(&mut game, false);
    }
    assert!(matches!(
        b082_round(&mut game, false),
        Transition::Paused(_)
    ));
    assert_eq!(game.public.players[0].supply.food, 1);
    let before = game.save_json().unwrap();
    assert!(buy(&mut game, Some(Good::Stone)).is_err());
    assert_eq!(game.save_json().unwrap(), before);
    let clone = Game::load_json(&before).unwrap();
    assert_eq!(clone.pending(), game.pending());
    let mut decline = clone;
    buy(&mut decline, None).unwrap();
    assert_eq!(decline.public.round, 5);
    buy(&mut game, Some(Good::Clay)).unwrap();
    assert_eq!(game.public.players[0].supply.clay, 1);
}

#[test]
fn b082_last_harvest_clay_purchase_can_unlock_d099_and_replays() {
    let mut game = b082_dealt_game();
    for round in 1..14 {
        if let Transition::Paused(_) = b082_round(&mut game, true) {
            assert!(
                game.pending().unwrap().asset_value_options().is_some(),
                "round {round}"
            );
            buy(&mut game, None).unwrap();
        }
    }
    assert_eq!(game.public.round, 14);
    assert!(matches!(b082_round(&mut game, true), Transition::Paused(_)));
    assert_eq!(game.public.players[0].supply.clay, 0);
    let before = game.save_json().unwrap();
    let mut declined = Game::load_json(&before).unwrap();
    buy(&mut declined, None).unwrap();
    assert!(declined.public.finished && !declined.has_pending());
    let mut bought = Game::load_json(&before).unwrap();
    assert!(matches!(
        buy(&mut bought, Some(Good::Clay)).unwrap(),
        Transition::Paused(_)
    ));
    assert!(matches!(bought.pending().map(|p| &p.kind),
        Some(PendingKind::FinalHarvestBonus { card_id, maximum: 1 }) if card_id == "D099"));
    assert_ne!(bought.pending().unwrap().id, game.pending().unwrap().id);
    bought
        .resolve_pending_and_resume(PendingResolution::FinalHarvestBonus { count: 1 })
        .unwrap();
    assert!(bought.public.finished);
    assert_eq!(bought.public.players[0].supply.clay, 0);
    assert_eq!(
        bought.public.players[0].bonus_points,
        declined.public.players[0].bonus_points + 1
    );
    assert_eq!(
        Game::load_json(&bought.save_json().unwrap())
            .unwrap()
            .public,
        bought.public
    );
}

#[test]
fn b082_vocabulary_keeps_the_explicit_owner_decision() {
    use crate::harvest_and_trigger_ops::PostHarvestPurchaseTrigger;
    let mut supply = crate::model::Supply::default();
    supply.set(Good::Food, 4);
    let mut trigger = PostHarvestPurchaseTrigger::new();
    let bought = trigger
        .offer(
            &mut supply,
            PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Clay),
        )
        .expect("purchase resolves")
        .expect("purchase gains");
    assert_eq!(bought, Good::Clay);
    assert_eq!(supply.get(Good::Food), 3, "clay costs 1 food");
    assert_eq!(supply.get(Good::Clay), 1, "clay is gained");
}
