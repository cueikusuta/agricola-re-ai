// B120 Sweep. docs/rule-decisions.md (2026-12-04) gives BGA precedence
// over the physical board's left neighbor. BgaAbove uses the preceding
// revealed card at slots 2 through 13, with no target at slots 1 and 14.
// placement_income supplies the clay for both preview and payment.

use crate::action_timing_ops::{ActionTimingRule, AdjacentRoundSpaceLayout};
use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};

/// Returns the CardDefinition for B120 掃除屋 (Sweep).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B120".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ActionTiming(ActionTimingRule::b120_sweep(
                AdjacentRoundSpaceLayout::BgaAbove,
            )),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingOutcome, ActionTimingPhase,
        ActionTimingRule, ActionTimingScenario, AdjacentRoundSpaceLayout,
    };
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::model::{Good, Player, RoundCard, Space};

    const CARD: &str = "B120";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B120.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B120.json"
    ));

    /// The single timing rule carried by the definition.
    fn b120_rule() -> ActionTimingRule {
        match card_definition().effects.as_slice() {
            [CardEffect::Passive {
                rule: PassiveRule::ActionTiming(rule),
            }] => rule.clone(),
            other => panic!("B120 carries exactly one action-timing passive, got {other:?}"),
        }
    }

    fn b120_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Revealed round cards for slots 1..=count (index 0 = slot 1).
    fn revealed_rounds(count: usize) -> Vec<RoundCard> {
        RoundCard::ALL.iter().copied().take(count).collect()
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b120_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        // 「...の、上にあるアクションスペースを使うたびに、その前にレンガ2を得る」:
        // before-worker phase, BGA "above" adjacency, 2 clay, mandatory.
        assert_eq!(
            b120_rule(),
            ActionTimingRule {
                card_id: CARD.to_owned(),
                phase: ActionTimingPhase::BeforeWorkerSpace,
                condition: ActionSpaceCondition::AdjacentToMostRecentRoundSpace(
                    AdjacentRoundSpaceLayout::BgaAbove,
                ),
                effect: ActionTimingEffect::GainGood {
                    good: Good::Clay,
                    amount: 2,
                },
                optional: false,
            }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B120 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "掃除屋");
        assert_eq!(spec["identity"]["name_en"], "Sweep");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "on_action_space_use");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "is_action_space_above_most_recent_round_space_card"
        );
        assert_eq!(spec["effects"][0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["good"], "clay");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 2);
        assert_eq!(spec["effects"][0]["optional"], false);
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B120 contract");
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
            vec![
                "B120-action-space-above-recent-round-space-clay",
                "B120-other-action-space-no-clay",
            ]
        );
    }

    // Issue #3251 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn b120_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn b120_is_dealt() {
        for players in 2..=4 {
            assert!(card_set_for_game(players, true).definition(CARD).is_some());
        }
    }

    // ---------------- effect (ActionTimingScenario harness) ----------------

    /// Contract case `B120-action-space-above-recent-round-space-clay`:
    /// before using the action space above the most recently placed round
    /// space card (slot 7 just placed, so slot 6's card), the owner gains
    /// 2 clay.
    #[test]
    fn b120_gains_two_clay_before_the_space_above_the_recent_round_card() {
        let revealed = revealed_rounds(7);
        let above = Space::from(revealed[5]);
        let mut scenario = ActionTimingScenario::new(2, 3251)
            .with_round(7)
            .with_revealed(revealed)
            .with_timing_rule(0, b120_rule());

        let hits = scenario
            .trigger_space_timing(0, ActionTimingPhase::BeforeWorkerSpace, above, true, None)
            .expect("the above-space trigger resolves");
        assert_eq!(
            hits,
            vec![(
                CARD.to_owned(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Clay,
                    amount: 2
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.clay, 2, "2 clay before the work");
    }

    /// Contract case `B120-other-action-space-no-clay`: any other space gains
    /// nothing — the most recent card's own space (that is C160 先行騎手's
    /// trigger, not B120's) and a fixed space alike.
    #[test]
    fn b120_other_action_spaces_gain_no_clay() {
        let revealed = revealed_rounds(7);
        let most_recent = Space::from(revealed[6]);
        let mut scenario = ActionTimingScenario::new(2, 3252)
            .with_round(7)
            .with_revealed(revealed)
            .with_timing_rule(0, b120_rule());

        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                most_recent,
                true,
                None,
            )
            .expect("the most-recent-space trigger resolves");
        assert!(hits.is_empty(), "the newest card's space is not B120's");
        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::Forest,
                true,
                None,
            )
            .expect("a fixed-space trigger resolves");
        assert!(hits.is_empty(), "fixed spaces never trigger B120");
        assert_eq!(scenario.player(0).supply.clay, 0, "no clay was granted");
    }

    /// Slot boundaries under the BGA layout: slot 1 (nothing revealed before
    /// it) and slot 14 (the last slot, `2..=13` ends at 13) have no space
    /// above, so nothing triggers there.
    #[test]
    fn b120_first_and_last_slots_have_no_space_above() {
        let mut scenario = ActionTimingScenario::new(2, 3253)
            .with_round(1)
            .with_revealed(revealed_rounds(1))
            .with_timing_rule(0, b120_rule());
        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(RoundCard::ALL[0]),
                true,
                None,
            )
            .expect("slot 1 resolves");
        assert!(hits.is_empty(), "slot 1 has no space above it");

        let mut scenario = ActionTimingScenario::new(2, 3254)
            .with_round(14)
            .with_revealed(revealed_rounds(14))
            .with_timing_rule(0, b120_rule());
        let hits = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::from(RoundCard::ALL[12]),
                true,
                None,
            )
            .expect("slot 14 resolves");
        assert!(hits.is_empty(), "slot 14 has no space above it");
    }

    /// The BGA board reading is the one the spec fixes: at slot 8 the space
    /// above the newest card triggers (`2..=13`), while the printed physical
    /// "left" reading would have no neighbour there. This pins why the
    /// definition carries `BgaAbove`.
    #[test]
    fn b120_slot_eight_triggers_under_the_bga_board_reading() {
        let revealed = revealed_rounds(8);
        let above = Space::from(revealed[6]);
        let mut scenario = ActionTimingScenario::new(2, 3255)
            .with_round(8)
            .with_revealed(revealed)
            .with_timing_rule(0, b120_rule());
        let hits = scenario
            .trigger_space_timing(0, ActionTimingPhase::BeforeWorkerSpace, above, true, None)
            .expect("the slot-8 above-space trigger resolves");
        assert_eq!(
            hits,
            vec![(
                CARD.to_owned(),
                ActionTimingOutcome::GainedGood {
                    good: Good::Clay,
                    amount: 2
                }
            )]
        );
        assert_eq!(scenario.player(0).supply.clay, 2);
    }

    // ---------------- play legality ----------------

    /// The printed card has no cost and no prerequisite: it plays for free
    /// into the played area at any round.
    #[test]
    fn b120_plays_for_free_into_the_played_area() {
        let set = b120_set();
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("a costless occupation plays with an empty supply");
        assert!(hand.is_empty(), "the card leaves the hand");
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.supply.clay, 0, "playing grants nothing by itself");
    }
}

#[cfg(test)]
mod live_tests {
    use crate::engine::{
        action_grant_tests::{draft, roundtrip, take},
        Action, Detail,
    };
    use crate::model::{Improvement, RoundCard, Space};

    #[test]
    fn previous_round_space_rewards_neither_opponent_nor_owner() {
        let mut game = draft("B120", 2);
        game.cards.hands[0].retain(|id| id != "B120");
        game.public.players[1].played_cards.push("B120".into());
        game.public.round = 2;
        game.public.revealed = vec![RoundCard::VegetableSeeds, RoundCard::MajorImprovement];
        take(&mut game, Space::VegetableSeeds);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[1].supply.clay, 0);
    }

    #[test]
    fn legacy_card_action_space_major_improvement_does_not_pay_clay() {
        let mut game = draft("B120", 2);
        game.cards.hands[0].retain(|id| id != "B120");
        game.public.players[0].played_cards.push("B120".into());
        game.public.round = 2;
        game.public.revealed = vec![RoundCard::MajorImprovement, RoundCard::VegetableSeeds];
        game.public.card_action_spaces.register_e161_elder_baker(0);
        let grain = game.public.players[0].supply.grain;
        let before = game.public.clone();
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::UseCardActionSpace {
                card_id: "E161".into(),
            },
        };
        game.execute_worker_with_field_gains(&before.players[0], &action)
            .unwrap();
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].supply.grain, grain + 3);
        assert_eq!(game.public.players[0].supply.clay, 0);
    }

    #[test]
    fn sweep_pays_for_fireplace_from_zero_clay() {
        let mut game = draft("B120", 2);
        let initial = game.clone();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "B120".into(),
            },
        })
        .unwrap();
        for space in [Space::Fishing, Space::Forest, Space::DayLaborer] {
            take(&mut game, space);
        }
        assert_eq!(game.public.revealed.len(), 2);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert!(game.legal_spaces().contains(&Space::MajorImprovement));
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .unwrap();
        let owner = &game.public.players[0];
        assert!(owner.improvements.contains(&Improvement::Fireplace2));
        assert_eq!(owner.supply.clay, 0);
        roundtrip(initial, &game);
    }

    #[test]
    fn sweep_only_rewards_the_previous_slot_at_two_through_thirteen() {
        let mut base = draft("B120", 2);
        base.cards.hands[0].retain(|id| id != "B120");
        base.public.players[0].played_cards.push("B120".into());
        for count in [1, 2, 7, 8, 9, 13, 14] {
            for offset in 1..=count.min(2) {
                let mut game = base.clone();
                // Move a cost-free space into each slot to isolate layout from action costs.
                let mut deck = RoundCard::ALL;
                deck.swap(
                    count - offset,
                    RoundCard::ALL
                        .iter()
                        .position(|c| *c == RoundCard::VegetableSeeds)
                        .unwrap(),
                );
                game.public.revealed = deck[..count].to_vec();
                game.public.round = count as u8;
                take(&mut game, Space::VegetableSeeds);
                let expected = if offset == 2 && count < 14 { 2 } else { 0 };
                assert_eq!(
                    game.public.players[0].supply.clay, expected,
                    "slot {count}, offset {offset}"
                );
            }
        }
    }
}
