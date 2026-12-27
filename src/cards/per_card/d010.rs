// D010 コウノトリの巣 (Stork's Nest) - per-card definition (Issue #3016).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D010 コウノトリの巣 (Stork's Nest).
///
/// Minor improvement, cost 1 reed, prerequisite 5 occupations (ledger
/// `prerequisite` column 「職業5」; the generated spec JSON omits the
/// prerequisite, so this definition follows the ledger and Issue #3016),
/// 0 printed points. Printed body (ledger `card_text`, the authoritative
/// source for this task): at each round's returning-home phase, if the
/// owner has strictly more rooms than family members, they may pay 1 food
/// once to take a "Family Growth" action.
///
/// The effect rides the returning-home RoundEnd machinery end to end: the
/// dedicated variant `CardEffect::ReturningHomeOptionalFamilyGrowth` is
/// collected by `returning_home::scheduled_round_end_effects` into
/// `ReturningHomeOp::OptionalPayment { cost: food 1, extra_action:
/// Some(ExtraHomeAction::FamilyGrowth { requires_room: true }) }` (once per
/// round), gated on `rooms_exceed_family` at scheduling and again before
/// pausing, so an owner without an empty room (or without the food) never
/// pauses the queue (spec case `D010-not-triggered`). Acceptance pays the
/// food and applies the family growth through the shared
/// `apply_extra_action`; the one-shot headless path declines the printed
/// 「may」 (the A029 precedent), so simulations never spend food without
/// a decision.
///
/// Registration: build.rs auto-collects this file into
/// `all_per_card_definitions()`, which `verified_band_a_cards()` chains,
/// so D010 reaches the default registry for 2-4 players (eligible at all
/// counts in the spec).
///
/// Spec: data/bga-card-specs/D010.json, test contract:
/// data/bga-card-tests/D010.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D010".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(5),
            },
            CardEffect::ReturningHomeOptionalFamilyGrowth { food_cost: 1 },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, verified_band_a_cards,
        verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardRequirement,
        CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space, Tile};
    use crate::pending::{PendingResolution, Transition};
    use crate::returning_home::{
        is_returning_home_optional_payment_offer, scheduled_round_end_effects, ExtraHomeAction,
        ReturningHomeOp, ReturningHomeResolution, ReturningHomeStage,
    };
    use std::collections::BTreeMap;

    const CARD: &str = "D010";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D010.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D010.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d010_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "D010");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Reed, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                // Ledger prerequisite 「職業5」.
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(5),
                },
                // Returning-home phase: pay 1 food for a Family Growth
                // action while rooms exceed family.
                CardEffect::ReturningHomeOptionalFamilyGrowth { food_cost: 1 },
            ]
        );
    }

    #[test]
    fn d010_spec_and_contract_describe_the_returning_home_growth() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D010 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "コウノトリの巣");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "reed", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "round_end");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "once_per_round");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "rooms_exceed_people"
        );
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 1 })
        );
        assert_eq!(effect["steps"][1]["operation"], "grant_action");
        assert_eq!(
            effect["steps"][1]["params"],
            serde_json::json!({ "action": "family_growth" })
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D010 contract");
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
        assert_eq!(contract, vec!["D010-normal", "D010-not-triggered"]);

        let normal = &tests["cases"][0];
        assert_eq!(normal["setup"]["rooms"], 3);
        assert_eq!(normal["setup"]["people"], 2);
        assert_eq!(normal["setup"]["food"], 1);
        assert_eq!(normal["expected"]["food_delta"], -1);
        assert_eq!(normal["expected"]["family_growth_granted"], true);
        let not_triggered = &tests["cases"][1];
        assert_eq!(not_triggered["setup"]["rooms"], 2);
        assert_eq!(not_triggered["setup"]["people"], 2);
        assert_eq!(not_triggered["expected"]["food_delta"], 0);
        assert_eq!(not_triggered["expected"]["family_growth_granted"], false);
    }

    #[test]
    fn d010_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D010")
                .count(),
            1,
            "build.rs must collect D010 exactly once"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == "D010")
                .count(),
            1,
            "the band-A chain must register D010 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D010 must join the game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Reed, 1)]);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- prerequisite (ledger: 職業5) ----------------

    fn occupation_def(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn play_d010(
        set: &CardSet,
        occupations: &[String],
    ) -> (Result<(), String>, Vec<String>, Player) {
        let mut player = Player::new(0, 0);
        player.played_cards = occupations.iter().map(|id| id.to_string()).collect();
        player.supply.set(Good::Reed, 1);
        let mut hand = vec![CARD.to_string()];
        let result = play(
            set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        );
        (result, hand, player)
    }

    #[test]
    fn d010_plays_only_with_five_occupations_in_front() {
        let ids: Vec<String> = (1..=5).map(|n| format!("OCC{n}")).collect();
        let mut definitions = vec![card_definition()];
        definitions.extend(ids.iter().map(|id| occupation_def(id)));
        let set = CardSet { definitions };

        let (result, hand, player) = play_d010(&set, &ids);
        result.expect("five played occupations allow the play");
        assert!(hand.is_empty());
        assert_eq!(player.supply.get(Good::Reed), 0, "the reed cost is paid");
        assert!(player.played_cards.contains(&CARD.to_string()));

        let (result, hand, player) = play_d010(&set, &ids[..4]);
        assert!(result.is_err(), "four occupations must block the play");
        assert_eq!(hand, vec![CARD.to_string()], "the card stays in hand");
        assert_eq!(player.supply.get(Good::Reed), 1);
        assert!(!player.played_cards.contains(&CARD.to_string()));
    }

    // ---------------- scheduling ----------------

    /// Two-player game where seat 0 owns D010 and holds `food` food. The
    /// starting farm has 2 rooms and 2 family members; `extra_room` adds a
    /// third room so rooms exceed family. The deal pool keeps its
    /// untouched composition: D010 is removed from the dealt hands/undealt
    /// piles before the fixture pins ownership.
    fn game_with_d010(extra_room: bool, food: u32) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 10,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "D010");
        }
        game.cards.undealt.retain(|id| id != "D010");
        game.public.players[0].played_cards.push("D010".to_owned());
        if extra_room {
            game.public.players[0].farm[1].tile = Tile::Room;
        }
        game.public.players[0].supply.set(Good::Food, food);
        game.public.active_player = 0;
        game
    }

    /// Places the round's first three workers in rotation; the caller's next
    /// placement (seat 1's second) completes the round quota and reaches the
    /// returning-home / RoundEnd boundary.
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

    fn resolution(res: ReturningHomeResolution) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::to_value(res).unwrap(),
        }
    }

    #[test]
    fn d010_schedules_a_food_payment_only_while_rooms_exceed_family() {
        // D010-normal: 3 rooms, 2 family, 1 food -> one RoundEnd offer.
        let game = game_with_d010(true, 1);
        assert_eq!(game.public.players[0].rooms(), 3);
        assert_eq!(game.public.players[0].family, 2);
        let effects = scheduled_round_end_effects(&game);
        assert_eq!(effects.len(), 1, "one played copy schedules one entry");
        let effect = &effects[0];
        assert_eq!(effect.stage, ReturningHomeStage::RoundEnd);
        assert_eq!(effect.owner, 0);
        assert_eq!(effect.card_id, "D010");
        assert_eq!(effect.max_per_round, Some(1));
        match &effect.op {
            ReturningHomeOp::OptionalPayment {
                cost,
                gain_goods,
                gain_points,
                grant_to_others,
                extra_action,
                workerless_space,
            } => {
                assert_eq!(cost, &BTreeMap::from([(Good::Food, 1)]));
                assert!(gain_goods.is_empty());
                assert_eq!(*gain_points, 0);
                assert!(grant_to_others.is_none());
                assert_eq!(
                    extra_action.as_ref(),
                    Some(&ExtraHomeAction::FamilyGrowth {
                        requires_room: true
                    })
                );
                assert!(workerless_space.is_none());
            }
            other => panic!("unexpected scheduled op: {other:?}"),
        }

        // D010-not-triggered: 2 rooms, 2 family -> nothing is scheduled.
        let game = game_with_d010(false, 1);
        assert_eq!(game.public.players[0].rooms(), 2);
        assert_eq!(game.public.players[0].family, 2);
        assert!(
            scheduled_round_end_effects(&game).is_empty(),
            "rooms must strictly exceed family for the offer to exist"
        );

        // Affordability is judged at execution time: an empty room with no
        // food still schedules, but the queue skips it without pausing.
        let game = game_with_d010(true, 0);
        assert_eq!(scheduled_round_end_effects(&game).len(), 1);
    }

    // ---------------- contract behaviour (real engine flow) ----------------

    /// D010-normal: accepting pays 1 food and grows the family by one; the
    /// round then advances normally.
    #[test]
    fn d010_accept_pays_food_and_grows_the_family() {
        // Food 0 here: place_three_workers' Fishing use adds exactly 1 food,
        // so the RoundEnd stock is 1 and Accept pays it down to 0.
        let mut game = game_with_d010(true, 0);
        place_three_workers(&mut game);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .expect("the final placement reaches the RoundEnd pause");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "the affordable payment with an empty room must pause for the owner"
        );
        let pending = game.pending().expect("the D010 decision is stored");
        assert!(is_returning_home_optional_payment_offer(pending));
        assert_eq!(pending.player, 0);

        let step = game
            .resolve_pending_and_resume(resolution(ReturningHomeResolution::Accept))
            .expect("the accepted payment resumes and finishes the round");
        assert_eq!(step, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            0,
            "the owner pays exactly 1 food"
        );
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[1].family, 2);
        assert_eq!(game.public.round, 2, "the round advances after the pause");
        assert!(game.pending.is_none());
    }

    /// D010-declined: declining keeps the food and the family size; the
    /// round still advances.
    #[test]
    fn d010_decline_keeps_the_food_and_family_size() {
        let mut game = game_with_d010(true, 2);
        place_three_workers(&mut game);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .expect("the affordable payment must pause for the owner");
        assert!(matches!(transition, Transition::Paused(_)));
        game.resolve_pending_and_resume(resolution(ReturningHomeResolution::Decline))
            .expect("the declined payment resumes and finishes the round");
        assert_eq!(game.public.players[0].supply.get(Good::Food), 3);
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.players[0].newborns, 0);
        assert_eq!(game.public.round, 2);
        assert!(game.pending.is_none());
    }

    /// D010-not-triggered: with as many rooms as family members the round
    /// completes without a decision and nothing is paid or grown.
    #[test]
    fn d010_without_an_empty_room_never_pauses() {
        let mut game = game_with_d010(false, 1);
        place_three_workers(&mut game);
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("no empty room means no offer at the RoundEnd boundary");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.round, 2);
    }

    /// Without food the offer is skipped at execution time, so the round
    /// completes without a decision. (place_three_workers' Fishing use
    /// always adds 1 food, so this drives the queue directly on a
    /// food-less fixture instead of through worker placements.)
    #[test]
    fn d010_without_food_never_pauses() {
        use crate::returning_home::execute_returning_home_queue;
        let mut game = game_with_d010(true, 0);
        assert_eq!(game.public.players[0].rooms(), 3);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
        let effects = scheduled_round_end_effects(&game);
        assert_eq!(effects.len(), 1, "the empty room schedules the offer");
        let transition = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::RoundEnd,
            effects,
        )
        .expect("an unaffordable payment never pauses the queue");
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[0].family, 2);
    }

    /// The one-shot headless path resolves the pause with the stored decline
    /// default: `apply` never surfaces the decision and never spends the
    /// food (the A029 "never spend without a decision" precedent).
    #[test]
    fn d010_headless_one_shot_declines_the_payment() {
        let mut game = game_with_d010(true, 1);
        place_three_workers(&mut game);
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("the headless default declines the printed may");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.round, 2);
    }
}
