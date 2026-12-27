// D107 釣鐘鋳造師 (Bellfounder) - per-card definition (Issue #3154).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D107 釣鐘鋳造師 (Bellfounder).
///
/// Occupation, no cost, no prerequisite, 0 printed points, eligible at
/// every player count (ledger `data/bga-card-base-ledger.csv` row D107;
/// printed body, the authoritative source for this task:
/// 「毎ラウンドの帰宅フェイズで、レンガ1以上を持っているなら、レンガ全てを
/// 破棄して食料3かボーナス1点を得てもよい。」).
///
/// At each round the owner MAY discard all of their clay (レンガ) for
/// either 3 food or 1 bonus point; with no clay the card does nothing.
/// The effect rides the dedicated variant
/// `CardEffect::ReturningHomeDiscardAllClayChoice`, collected by
/// `returning_home::scheduled_round_end_effects` into a
/// `ReturningHomeOp::Choice` at the `RoundEnd` stage (once per round,
/// decline allowed) — the same optional-decision stage A029/D010 use,
/// because pausing an optional choice inside the pre-harvest
/// returning-home stages is not yet wired. The discard amount is frozen
/// from the owner's supply clay count at scheduling: the queue executes
/// immediately afterwards, no RoundEnd sibling spends or grants clay,
/// and the pending decision blocks further supply changes before the
/// owner answers, so the resolution pays exactly that amount. The
/// one-shot headless path declines the printed 「may」
/// (`is_returning_home_choice_offer`), so simulations never discard clay
/// without a decision (the A029 precedent).
///
/// 「レンガ全て」 follows the official Appendix holding principle: clay in
/// the personal supply and clay on the owner's played cards (bag, bank,
/// stack, unique set, or pair storage) all count and are all discarded.
/// The live engine path uses
/// `PublicState::count_owned_good_including_card_storage` at scheduling and
/// `PublicState::discard_all_owned_good_including_card_storage` at
/// resolution. The standalone `hard_cluster_5_ops::d107_discard_all_clay`
/// helper remains a supply-only primitive and is not the engine path.
///
/// Registration: build.rs auto-collects this file into
/// `all_per_card_definitions()`, which `verified_band_a_cards()` chains,
/// so D107 reaches the default registry for 2-4 players.
///
/// Spec: data/bga-card-specs/D107.json, test contract:
/// data/bga-card-tests/D107.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D107".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::ReturningHomeDiscardAllClayChoice {
            food_amount: 3,
            bonus_points: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, verified_band_a_cards,
        verified_basic_card_set, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::{
        is_returning_home_choice_offer, scheduled_round_end_effects, ReturningHomeOp,
        ReturningHomeResolution, ReturningHomeStage,
    };
    use std::collections::BTreeMap;

    const CARD: &str = "D107";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D107.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D107.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d107_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "D107");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::ReturningHomeDiscardAllClayChoice {
                food_amount: 3,
                bonus_points: 1,
            }]
        );
    }

    #[test]
    fn d107_spec_and_contract_describe_the_discard_all_choice() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D107 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "釣鐘鋳造師");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "returning_home_phase");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "resource_greater_than"
        );
        assert_eq!(
            effect["conditions"][0]["params"],
            serde_json::json!({ "good": "clay", "than": 0 })
        );
        let choice = &effect["steps"][0];
        assert_eq!(choice["operation"], "other");
        assert_eq!(choice["params"]["kind"], "choice");
        let options = choice["params"]["options"].as_array().expect("options");
        assert_eq!(options.len(), 2);
        for option in options {
            let spend = &option["steps"][0];
            assert_eq!(spend["operation"], "spend_resource");
            assert_eq!(spend["params"]["good"], "clay");
            assert_eq!(
                spend["params"]["amount"],
                serde_json::json!({ "op": "resource_count", "args": ["clay"] })
            );
        }
        assert_eq!(options[0]["steps"][1]["operation"], "gain_resource");
        assert_eq!(
            options[0]["steps"][1]["params"],
            serde_json::json!({ "good": "food", "amount": 3 })
        );
        assert_eq!(options[1]["steps"][1]["operation"], "gain_points");
        assert_eq!(options[1]["steps"][1]["params"]["points"], 1);
        // The on-card-storage scope of 「全て」 stays unresolved in the spec;
        // this implementation reads the personal supply only and does not
        // promote the review status.
        assert_eq!(spec["review"]["status"], "needs_resolution");
        let unresolved = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields");
        assert_eq!(unresolved.len(), 1);
        assert!(unresolved[0]
            .as_str()
            .expect("unresolved entry")
            .contains("STACK"));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D107 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec!["D107-choose-food", "D107-choose-vp", "D107-no-brick"]
        );

        let choose_food = &tests["cases"][0];
        assert_eq!(choose_food["setup"]["clay"], 2);
        assert_eq!(choose_food["expected"]["clay_delta"], -2);
        assert_eq!(choose_food["expected"]["food_delta"], 3);
        assert_eq!(choose_food["expected"]["vp_delta"], 0);
        let choose_vp = &tests["cases"][1];
        assert_eq!(choose_vp["setup"]["clay"], 1);
        assert_eq!(choose_vp["setup"]["vp"], 10);
        assert_eq!(choose_vp["expected"]["clay_delta"], -1);
        assert_eq!(choose_vp["expected"]["food_delta"], 0);
        assert_eq!(choose_vp["expected"]["vp_delta"], 1);
        let no_brick = &tests["cases"][2];
        assert_eq!(no_brick["setup"]["clay"], 0);
        assert_eq!(no_brick["expected"]["clay_delta"], 0);
        assert_eq!(no_brick["expected"]["food_delta"], 0);
        assert_eq!(no_brick["expected"]["vp_delta"], 0);
        assert_eq!(no_brick["expected"]["effect_not_triggered"], true);
    }

    #[test]
    fn d107_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D107")
                .count(),
            1,
            "build.rs must collect D107 exactly once"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == "D107")
                .count(),
            1,
            "the band-A chain must register D107 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D107 must join the game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    #[test]
    fn d107_plays_for_free_and_stays_in_front_of_the_owner() {
        let set = crate::cards::CardSet {
            definitions: vec![card_definition()],
        };
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_string()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("a free occupation plays");
        assert!(hand.is_empty());
        assert!(player.played_cards.contains(&CARD.to_string()));
    }

    // ---------------- scheduling ----------------

    /// Two-player game where seat 0 owns D107 and holds `clay` clay. The
    /// starting farm has 2 rooms and 2 family members; the deal pool keeps
    /// its untouched composition: D107 is removed from the dealt
    /// hands/undealt piles before the fixture pins ownership.
    fn game_with_d107(clay: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 107,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "D107");
        }
        game.cards.undealt.retain(|id| id != "D107");
        game.public.players[0].played_cards.push("D107".to_owned());
        game.public.players[0].supply.set(Good::Clay, clay);
        game.public.active_player = 0;
        game
    }

    /// Places the round's first three workers in rotation; the caller's next
    /// placement (seat 1's second) completes the round quota and reaches the
    /// returning-home / RoundEnd boundary. Seat 0's analysed placements are
    /// Forest and Fishing, neither of which changes the clay stock.
    fn place_three_workers(game: &mut Game) {
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("player 0 places a worker");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("player 1 places a worker");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("player 0 places a second worker");
    }

    fn final_placement() -> Action {
        Action {
            space: Space::ReedBank,
            detail: Detail::None,
        }
    }

    fn resolution(res: ReturningHomeResolution) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::to_value(res).unwrap(),
        }
    }

    #[test]
    fn d107_schedules_a_discard_all_choice_only_with_clay() {
        // D107-choose-food / D107-choose-vp share one schedule: with clay in
        // hand the owner is offered both payouts at the all-clay cost.
        let game = game_with_d107(2);
        let effects = scheduled_round_end_effects(&game);
        assert_eq!(effects.len(), 1, "one played copy schedules one entry");
        let effect = &effects[0];
        assert_eq!(effect.stage, ReturningHomeStage::RoundEnd);
        assert_eq!(effect.owner, 0);
        assert_eq!(effect.card_id, "D107");
        assert_eq!(effect.max_per_round, Some(1));
        match &effect.op {
            ReturningHomeOp::Choice {
                options,
                allow_decline,
            } => {
                assert!(*allow_decline, "the printed may permits declining");
                assert_eq!(options.len(), 2);
                assert_eq!(options[0].label, "discard_all_clay_for_food");
                assert_eq!(
                    options[0].cost,
                    BTreeMap::from([(Good::Clay, 2)]),
                    "discarding all clay freezes the supply count at scheduling"
                );
                assert_eq!(
                    options[0].gain_goods,
                    BTreeMap::from([(Good::Food, 3)]),
                    "the food payout is the printed 3 food"
                );
                assert_eq!(options[0].gain_points, 0);
                assert!(options[0].extra_action.is_none());
                assert!(options[0].workerless_space.is_none());
                assert_eq!(options[1].label, "discard_all_clay_for_points");
                assert_eq!(options[1].cost, BTreeMap::from([(Good::Clay, 2)]));
                assert!(options[1].gain_goods.is_empty());
                assert_eq!(options[1].gain_points, 1, "the printed bonus point");
                assert!(options[1].extra_action.is_none());
                assert!(options[1].workerless_space.is_none());
            }
            other => panic!("unexpected scheduled op: {other:?}"),
        }

        // D107-no-brick: without clay nothing is scheduled or offered.
        let game = game_with_d107(0);
        assert!(
            scheduled_round_end_effects(&game).is_empty(),
            "the offer requires at least 1 clay"
        );
    }

    // ---------------- contract behaviour (real engine flow) ----------------

    fn paused_d107_choice(game: &mut Game) -> (u32, i32) {
        place_three_workers(game);
        let owner = &game.public.players[0];
        let before = (owner.supply.get(Good::Food), owner.bonus_points);
        let transition = game
            .apply_with_decisions(final_placement())
            .expect("the final placement reaches the RoundEnd pause");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "holding clay must pause for the owner's choice"
        );
        let pending = game.pending().expect("the D107 decision is stored");
        assert!(is_returning_home_choice_offer(pending));
        assert_eq!(pending.player, 0);
        before
    }

    /// D107-choose-food: discarding all 2 clay gains exactly 3 food.
    #[test]
    fn d107_choose_food_discards_all_clay_for_three_food() {
        let mut game = game_with_d107(2);
        // Seat 1's ClayPit use and seat 0's Fishing use add no clay to
        // seat 0, so the analysed stock at the pause is the fixture's 2.
        let (food_before, _) = paused_d107_choice(&mut game);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 2);

        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::ChooseOption {
                index: 0,
            }))
            .expect("the food choice resumes and finishes the round");
        assert_eq!(step, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.get(Good::Clay),
            0,
            "choosing discards every clay"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 3,
            "the owner gains the printed 3 food"
        );
        assert_eq!(game.public.players[0].bonus_points, 0);
        assert_eq!(game.public.round, 2, "the round advances after the pause");
        assert!(game.pending.is_none());
    }

    /// D107 「レンガ全て」 includes clay stored on the owner's played cards,
    /// not only clay in the personal supply (official Appendix holding rule).
    #[test]
    fn d107_discards_clay_stored_on_played_cards() {
        let mut game = game_with_d107(1);
        game.public
            .card_storage_mut(0, "D107")
            .add_bag(Good::Clay, 2)
            .unwrap();
        let effects = scheduled_round_end_effects(&game);
        let ReturningHomeOp::Choice { options, .. } = &effects[0].op else {
            panic!("expected D107 choice");
        };
        assert_eq!(
            options[0].cost,
            BTreeMap::from([(Good::Clay, 3)]),
            "the frozen cost includes supply and card-stored clay"
        );
        let (food_before, _) = paused_d107_choice(&mut game);
        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::ChooseOption {
                index: 0,
            }))
            .expect("the food choice resumes and finishes the round");
        assert_eq!(step, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Clay), 0);
        assert_eq!(game.public.card_storage(0, "D107"), None);
        assert_eq!(owner.supply.get(Good::Food), food_before + 3);
    }

    /// D107-choose-vp: discarding the single clay gains exactly 1 bonus
    /// point and no food.
    #[test]
    fn d107_choose_vp_discards_all_clay_for_one_bonus_point() {
        let mut game = game_with_d107(1);
        let (food_before, _) = paused_d107_choice(&mut game);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);

        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::ChooseOption {
                index: 1,
            }))
            .expect("the points choice resumes and finishes the round");
        assert_eq!(step, Transition::Completed);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before,
            "the points choice grants no food"
        );
        assert_eq!(game.public.players[0].bonus_points, 1);
        assert_eq!(game.public.round, 2);
        assert!(game.pending.is_none());
    }

    /// Declining keeps every clay; the offer returns next round.
    #[test]
    fn d107_decline_keeps_all_clay_and_offers_again_next_round() {
        let mut game = game_with_d107(3);
        let (food_before, _) = paused_d107_choice(&mut game);

        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::Decline))
            .expect("the declined choice resumes and finishes the round");
        assert_eq!(step, Transition::Completed);
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 3);
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before);
        assert_eq!(game.public.players[0].bonus_points, 0);
        assert_eq!(game.public.round, 2);
        assert!(game.pending.is_none());
        assert_eq!(
            scheduled_round_end_effects(&game).len(),
            1,
            "every round offers the choice again while clay remains"
        );
    }

    /// D107-no-brick: with no clay the round completes through the
    /// one-shot path without a decision and nothing changes.
    #[test]
    fn d107_without_clay_never_pauses() {
        let mut game = game_with_d107(0);
        place_three_workers(&mut game);
        let owner = &game.public.players[0];
        let before = (owner.supply.get(Good::Food), owner.bonus_points);
        game.apply(final_placement())
            .expect("no clay means no offer at the RoundEnd boundary");
        assert!(game.pending.is_none());
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.get(Good::Clay), 0);
        assert_eq!((owner.supply.get(Good::Food), owner.bonus_points), before);
        assert_eq!(game.public.round, 2);
    }

    /// The one-shot headless path resolves the pause with a decline:
    /// `apply` never surfaces the decision and never discards the clay.
    #[test]
    fn d107_headless_one_shot_declines_the_choice() {
        let mut game = game_with_d107(2);
        place_three_workers(&mut game);
        let food_before = game.public.players[0].supply.get(Good::Food);
        game.apply(final_placement())
            .expect("the headless default declines the printed may");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Food), food_before);
        assert_eq!(game.public.players[0].bonus_points, 0);
        assert_eq!(game.public.round, 2);
    }
}
