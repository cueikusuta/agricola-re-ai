// D073 補給ボート (Supply Boat) - per-card definition (Issue #3255).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Spec: data/bga-card-specs/D073.json; contract cases:
// data/bga-card-tests/D073.json. The ledger keeps
// `implementation_status: not_started` for this wave and the spec JSON must
// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
// flip is left to the batch step that owns the ledger CSV.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): a minor improvement costing 1 wood, playable once the owner
// has played at least 1 occupation, worth 1 printed point. Every time the
// owner uses the cumulative space 「漁」 (Fishing), they may afterwards buy
// 1 grain for 1 food OR 1 vegetable for 3 food.
//
// The purchase rides the standard `CardEffect::SpendResource` vocabulary
// (two mutually exclusive options: pay 1 food for 1 grain, pay 3 food for
// 1 vegetable, `optional: true`), so the production dispatcher
// (`card_events::worker::handle_spend_resource`) owns the whole exchange:
// it evaluates both options against the live post-fishing stock, filters to
// the affordable ones, and pauses with `PendingKind::SpendResource` where the
// owner picks one option or declines. No engine mechanism is touched.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, ResourceAmount,
    SpendResourceOption, SpendResourceTrigger,
};
use crate::model::{Good, Space};

/// The cumulative space 「漁」 (Fishing) whose use opens the purchase window.
const FISHING: [Space; 1] = [Space::Fishing];

/// Returns the CardDefinition for D073 補給ボート (Supply Boat).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "D073".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 1,
        effects: vec![
            // Printed prerequisite: at least 1 played occupation.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            // Every Fishing use offers the optional purchase; the mutually
            // exclusive printed choices are the two options below.
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::AfterWorkerSpaces {
                    spaces: FISHING.to_vec(),
                    match_market_animal: false,
                },
                options: vec![
                    // Pay 1 food, buy 1 grain.
                    SpendResourceOption {
                        costs: vec![(Good::Food, ResourceAmount::Fixed(1))],
                        gain_goods: vec![(Good::Grain, ResourceAmount::Fixed(1))],
                        gain_animal: None,
                        gain_animals: Vec::new(),
                        gain_points: 0,
                    fence_cost: 0,
                    },
                    // Pay 3 food, buy 1 vegetable.
                    SpendResourceOption {
                        costs: vec![(Good::Food, ResourceAmount::Fixed(3))],
                        gain_goods: vec![(Good::Vegetable, ResourceAmount::Fixed(1))],
                        gain_animal: None,
                        gain_animals: Vec::new(),
                        gain_points: 0,
                    fence_cost: 0,
                    },
                ],
                optional: true,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, CardDefinition, CardEffect,
        CardKind, CardRequirement, CardSet, PostPlayDestination, ResourceAmount,
        SpendResourceTrigger,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D073";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D073.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D073.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d073_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2, "D073 carries two effects");

        let prerequisite = definition.effects.first().expect("first effect");
        let CardEffect::Prerequisite { rule } = prerequisite else {
            panic!("D073 starts with its prerequisite: {prerequisite:?}");
        };
        assert_eq!(
            *rule,
            CardRequirement::MinimumOccupations(1),
            "playable only with at least 1 played occupation"
        );

        let purchase = definition.effects.get(1).expect("second effect");
        let CardEffect::SpendResource {
            trigger,
            options,
            optional,
        } = purchase
        else {
            panic!("second effect is the purchase: {purchase:?}");
        };
        assert!(*optional, "the purchase must be optional");
        let SpendResourceTrigger::AfterWorkerSpaces {
            spaces,
            match_market_animal,
        } = trigger
        else {
            panic!("D073 triggers on the Fishing space: {trigger:?}");
        };
        assert!(!*match_market_animal, "no market-animal matching");
        assert_eq!(*spaces, vec![Space::Fishing], "the 「漁」 space only");
        assert_eq!(options.len(), 2, "grain and vegetable purchase options");
        let grain = options.first().expect("the grain option");
        assert_eq!(
            grain.costs,
            vec![(Good::Food, ResourceAmount::Fixed(1))],
            "pay 1 food"
        );
        assert_eq!(
            grain.gain_goods,
            vec![(Good::Grain, ResourceAmount::Fixed(1))],
            "buy 1 grain"
        );
        assert!(grain.gain_animal.is_none(), "no animal granted");
        assert_eq!(grain.gain_points, 0, "no bonus points");
        let vegetable = options.get(1).expect("the vegetable option");
        assert_eq!(
            vegetable.costs,
            vec![(Good::Food, ResourceAmount::Fixed(3))],
            "pay 3 food"
        );
        assert_eq!(
            vegetable.gain_goods,
            vec![(Good::Vegetable, ResourceAmount::Fixed(1))],
            "buy 1 vegetable"
        );
        assert!(vegetable.gain_animal.is_none(), "no animal granted");
        assert_eq!(vegetable.gain_points, 0, "no bonus points");

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D073 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "補給ボート");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "min": 1 } }])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(effect["conditions"][0]["params"]["space"], "fishing");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(effect["steps"][0]["operation"], "exchange");
        assert_eq!(effect["steps"][0]["params"]["mutually_exclusive"], true);
        assert_eq!(
            effect["steps"][0]["params"]["options"],
            serde_json::json!([
                {
                    "give": { "good": "food", "amount": 1 },
                    "receive": { "good": "grain", "amount": 1 }
                },
                {
                    "give": { "good": "food", "amount": 3 },
                    "receive": { "good": "vegetable", "amount": 1 }
                }
            ])
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D073 contract");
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
        for required in [
            "D073-fishing-buy-grain",
            "D073-fishing-buy-vegetable",
            "D073-fishing-decline",
            "D073-insufficient-food",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3255 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d073_is_collected_exactly_once_and_reaches_the_game_card_sets() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D073 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 1);
        }

        let registry = crate::registry::build_default_registry().expect("default registry");
        assert!(
            registry.get_by_external(CARD).is_some(),
            "D073 must stay catalogued in the default registry"
        );
    }

    // ---------------- play path ----------------

    /// One played occupation plus the 1-wood cost gate the play through
    /// `can_play`; the legacy play path pays the wood and lands the card.
    #[test]
    fn d073_requires_one_played_occupation_and_one_wood_to_play() {
        let dummy_occupation = CardDefinition {
            id: "D073OCC".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        };
        let set = CardSet {
            definitions: vec![dummy_occupation, card_definition()],
        };
        let def = set.definition(CARD).expect("D073 in the set");

        // No played occupation: refused even with the wood in stock.
        let mut no_occupation = Player::new(0, 0);
        no_occupation.supply.set(Good::Wood, 1);
        assert!(
            !can_play(&set, def, &no_occupation, 1, 0),
            "the printed prerequisite needs 1 played occupation"
        );

        // A played occupation but no wood: refused.
        let mut no_wood = Player::new(0, 0);
        no_wood.played_cards.push("D073OCC".to_owned());
        assert!(
            !can_play(&set, def, &no_wood, 1, 0),
            "the printed cost is 1 wood"
        );

        // Both satisfied: playable from round 1 on.
        let mut player = Player::new(0, 0);
        player.played_cards.push("D073OCC".to_owned());
        player.supply.set(Good::Wood, 1);
        assert!(can_play(&set, def, &player, 1, 0), "round 1 is legal");
        assert!(can_play(&set, def, &player, 14, 0), "round 14 is legal");

        // The legacy play pays the wood and moves the card into play.
        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("the legacy play must succeed");
        assert_eq!(player.supply.get(Good::Wood), 0, "the wood is paid");
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(hand.is_empty());
    }

    // ---------------- the Fishing purchase effect ----------------

    /// A two-player game whose card set contains D073 (played in front of
    /// seat 0) padded with inert filler so `CardSet::validate` and the full
    /// engine paths work end to end, mirroring the spend-resource harness.
    fn padded_d073_game() -> (Game, usize) {
        fn inert_pad(id: String, kind: CardKind) -> CardDefinition {
            CardDefinition {
                id,
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
                use_limit: None,
            }
        }
        let mut definitions = vec![card_definition()];
        for i in 0..16 {
            definitions.push(inert_pad(format!("PAD_OCC_{i}"), CardKind::Occupation));
            definitions.push(inert_pad(
                format!("PAD_MIN_{i}"),
                CardKind::MinorImprovement,
            ));
        }
        let mut hands = vec![vec![], vec![]];
        for (p, hand) in hands.iter_mut().enumerate() {
            for j in 0..7 {
                let idx = p * 7 + j;
                hand.push(format!("PAD_OCC_{idx}"));
                hand.push(format!("PAD_MIN_{idx}"));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 73,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
            hands,
            0,
        )
        .expect("padded D073 game setup");
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].card_points += card_definition().points;
        (game, 0)
    }

    /// A prepared game: 3 food in stock, exactly 1 food accumulated on
    /// 「漁」. The use itself grants that food before the purchase window.
    fn fishing_ready_game() -> (Game, usize) {
        let (mut game, p0) = padded_d073_game();
        game.public.accumulations.insert(Space::Fishing, 1);
        game.public.players[p0].supply.food = 3;
        (game, p0)
    }

    fn spend(kind: &PendingKind) -> (&str, &[crate::cards::ResolvedSpendOption], &bool) {
        let PendingKind::SpendResource {
            source_card,
            options,
            optional,
        } = kind
        else {
            panic!("unexpected pending kind: {kind:?}");
        };
        (source_card, options, optional)
    }

    /// Contract `D073-fishing-buy-grain`: after fishing, pay 1 food for
    /// 1 grain (3 stock + 1 fishing gain - 1 paid = 3 food).
    #[test]
    fn d073_contract_fishing_buy_grain() {
        let (mut game, p0) = fishing_ready_game();
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(decision) = tr else {
            panic!("the affordable purchase must pause for the owner's choice");
        };
        let (source_card, options, optional) = spend(&decision.kind);
        assert_eq!(source_card, CARD);
        assert!(*optional);
        assert_eq!(
            options.len(),
            2,
            "both purchases are affordable with 4 food"
        );
        assert_eq!(options[0].costs, vec![(Good::Food, 1)]);
        assert_eq!(options[0].gain_goods, vec![(Good::Grain, 1)]);
        assert_eq!(options[1].costs, vec![(Good::Food, 3)]);
        assert_eq!(options[1].gain_goods, vec![(Good::Vegetable, 1)]);

        let mut bought = game.clone();
        assert_eq!(
            bought
                .resolve_pending_and_resume(PendingResolution::SpendResource {
                    option_index: Some(0),
                })
                .unwrap(),
            Transition::Completed
        );
        let p = &bought.public.players[p0];
        assert_eq!(p.supply.food, 3, "3 stock + 1 fishing - 1 paid");
        assert_eq!(p.supply.grain, 1, "the bought grain");
        assert_eq!(p.supply.vegetable, 0);
        assert!(bought.validate().is_ok(), "state stays valid");
    }

    /// Contract `D073-fishing-buy-vegetable`: after fishing, pay 3 food for
    /// 1 vegetable (3 stock + 1 fishing gain - 3 paid = 1 food).
    #[test]
    fn d073_contract_fishing_buy_vegetable() {
        let (mut game, p0) = fishing_ready_game();
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(_) = tr else {
            panic!("the affordable purchase must pause for the owner's choice");
        };
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(1),
            })
            .unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 1, "3 stock + 1 fishing - 3 paid");
        assert_eq!(p.supply.vegetable, 1, "the bought vegetable");
        assert_eq!(p.supply.grain, 0, "the two options are mutually exclusive");
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D073-fishing-decline`: declining the optional purchase
    /// leaves every resource unchanged.
    #[test]
    fn d073_contract_fishing_decline() {
        let (mut game, p0) = fishing_ready_game();
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(_) = tr else {
            panic!("the affordable purchase must pause for the owner's choice");
        };
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: None
            })
            .unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 4, "3 stock + 1 fishing, nothing paid");
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.vegetable, 0);
        assert!(game.validate().is_ok(), "state stays valid");
    }

    /// Contract `D073-insufficient-food`: without 3 food the vegetable
    /// purchase is rejected. With an empty stock the fishing gain leaves
    /// 1 food, so the pause offers only the 1-food grain option and the
    /// vegetable choice (index 1) is refused outright.
    #[test]
    fn d073_contract_insufficient_food() {
        let (mut game, p0) = padded_d073_game();
        game.public.accumulations.insert(Space::Fishing, 1);
        game.public.players[p0].supply.food = 0;
        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(decision) = tr else {
            panic!("the 1-food grain purchase is still affordable after fishing");
        };
        let (_, options, _) = spend(&decision.kind);
        assert_eq!(
            options.len(),
            1,
            "the 3-food vegetable option must be filtered out"
        );
        assert_eq!(options[0].gain_goods, vec![(Good::Grain, 1)]);
        assert!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: Some(1),
            })
            .is_err(),
            "buy_vegetable must be rejected without 3 food"
        );
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::SpendResource {
                option_index: None
            })
            .unwrap(),
            Transition::Completed
        );
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 1, "only the fishing gain was kept");
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.grain, 0);
    }

    /// Headless one-shot `apply` declines the purchase without stalling, and
    /// a non-Fishing space use never opens the purchase window.
    #[test]
    fn d073_headless_declines_and_non_fishing_spaces_stay_silent() {
        let (mut game, p0) = fishing_ready_game();
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        assert!(!game.has_pending(), "headless play declines for real");
        let p = &game.public.players[p0];
        assert_eq!(p.supply.food, 4, "the fishing gain is kept, nothing paid");
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.vegetable, 0);

        let (mut other, op0) = fishing_ready_game();
        let tr = other
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(
            tr,
            Transition::Completed,
            "only 「漁」 opens the purchase window"
        );
        assert!(!other.has_pending());
        assert_eq!(other.public.players[op0].supply.food, 3, "no fishing gain");
    }
}
