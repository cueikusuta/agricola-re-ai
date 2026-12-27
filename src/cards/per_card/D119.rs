// D119 森の労役者 (Wood Barterer) - per-card definition (Issue #3301).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D119 `card_text`, the
// authoritative source named by the Issue):
//   「「柵の建設」か「部屋の建設」アクションを持つアクションスペースを
//     使用するたび、その前に木材2を得るか、木材2までをそれぞれ葦1と
//     交換するか、どちらかを選んで行える。」
// Each time BEFORE the owner uses an action space carrying the Build Fences
// (柵の建設) or Build Rooms (部屋の建設) action they choose one of two
// branches: gain 2 wood, or exchange up to 2 wood into 1 reed each (1:1, so
// 0, 1 or 2 units). 「どちらかを選んで行える」 makes the whole offer
// optional, so a decline changes nothing and nothing is paid.
//
// Spaces: the revised board's spaces with those actions are Fencing (柵の
// 建設), Farm Expansion (部屋の建設), Farm Redevelopment (柵の建設 +
// 部屋の建設) and the D127 Hardworking Man space (部屋の建設) — the four the
// spec records in data/bga-card-specs/D119.json
// `conditions[0].params.spaces` (`fencing` / `farm_expansion` /
// `farm_redevelopment` / `hardworking_man`).
//
// Vocabulary: the either/or offer is one new tail-appended timing effect,
// `ActionTimingEffect::OptionalGainOrOneForOneExchange` in
// src/action_timing_ops.rs, because the existing `OptionalExchangeGood`
// (C112 脱穀者) carries a single rate with a fixed amount and cannot express
// "gain 2 wood OR up to 2 one-for-one exchanges", and two independent rules
// would let the owner take both branches. The owner's answer travels as
// `GainOrExchangeChoice` through `apply_gain_or_exchange_choice`, and the
// shared `apply_timing_rule_effect` refuses to pick a branch on the owner's
// behalf instead of silently approximating the printed text.
//
// Wiring: the live before-worker dispatch (`before_space_exchange`) opens a
// `before_worker_gain_or_exchange` custom pending decision and the owner's
// answer resolves it through `apply_gain_or_exchange_choice`. The card-hosted
// D127 Hardworking Man space (Build Rooms) is included in the space list, and the card is
// dealt into new games again. `data/bga-card-specs/D119.json` records the
// resolved rule and `tested` status.
//
// Card-granted actions: the rule is keyed on the action space, so a
// fencing / room-building action handed out by a card (B093 親友, B087 小屋
// 暮らし) never occupies a space and cannot trigger the offer — the ruling
// cross-checked in Compendium v4.1 p.39, PlayAgricola id=6773 and BGA forum
// t=46343 and pinned as contract case
// `D119-not-triggered-by-card-granted-action`.
//
// Cost: none, 0 printed points, no prerequisite, eligible for 2/3/4 players
// (ledger row D119; spec `play` / `bga.eligibility`). Spec:
// data/bga-card-specs/D119.json; contract: data/bga-card-tests/D119.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};

/// Returns the CardDefinition for D119 森の労役者 (Wood Barterer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D119".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ActionTiming(
                crate::action_timing_ops::ActionTimingRule::d119_wood_barter(),
            ),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{
        apply_gain_or_exchange_choice, matching_rules, ActionSpaceCondition, ActionTimingEffect,
        ActionTimingOutcome, ActionTimingPhase, ActionTimingRule, ActionTimingScenario,
        GainOrExchangeChoice,
    };
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "D119";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D119.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D119.json"
    ));

    /// The spaces the printed card names, in spec order.
    fn barter_spaces() -> Vec<Space> {
        vec![
            Space::Fencing,
            Space::FarmExpansion,
            Space::FarmRedevelopment,
            Space::HardworkingMan,
        ]
    }

    /// The single timing rule carried by the definition.
    fn d119_rule() -> ActionTimingRule {
        let mut rules: Vec<ActionTimingRule> = card_definition()
            .effects
            .iter()
            .map(|effect| match effect {
                CardEffect::Passive {
                    rule: PassiveRule::ActionTiming(rule),
                } => rule.clone(),
                other => panic!("D119 carries only action-timing passives, got {other:?}"),
            })
            .collect();
        assert_eq!(rules.len(), 1, "the printed offer is one either/or choice");
        rules.remove(0)
    }

    fn set_with_d119() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A scenario owning D119 with `wood` in hand.
    fn scenario_with(wood: u32) -> ActionTimingScenario {
        ActionTimingScenario::new(2, 3301)
            .with_good(0, Good::Wood, wood)
            .with_timing_rule(0, d119_rule())
    }

    /// Rules of player 0 that fire immediately before `space` is used.
    fn rules_for(scenario: &ActionTimingScenario, space: Space) -> Vec<ActionTimingRule> {
        let game = scenario.game();
        matching_rules(
            &scenario.player(0).action_timing_rules,
            ActionTimingPhase::BeforeWorkerSpace,
            space,
            game.public.round,
            &game.public.revealed,
        )
        .into_iter()
        .cloned()
        .collect()
    }

    /// Definition parity with the printed card, the spec and the test
    /// contract (ledger row D119, spec `play` / `effects`, contract case ids).
    #[test]
    fn d119_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D119 contract JSON");
        assert_eq!(contract["card_id"], ID);
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            vec![
                "D119-choose-wood",
                "D119-choose-exchange-2-wood",
                "D119-choose-exchange-1-wood-of-4",
                "D119-no-wood-to-exchange",
                "D119-not-triggered-by-card-granted-action",
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D119 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "before_worker_space");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!([
                "fencing",
                "farm_expansion",
                "farm_redevelopment",
                "hardworking_man"
            ])
        );
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(
            effect["steps"][0]["params"]["options"][0]["steps"][0]["params"]["good"],
            "wood"
        );
        assert_eq!(
            effect["steps"][0]["params"]["options"][0]["steps"][0]["params"]["amount"],
            2
        );
        let exchange = &effect["steps"][0]["params"]["options"][1]["steps"][0]["params"];
        assert_eq!(exchange["kind"], "multi_rate_exchange");
        assert_eq!(exchange["rates"][0]["give"]["good"], "wood");
        assert_eq!(exchange["rates"][0]["give"]["amount"], 1);
        assert_eq!(exchange["rates"][0]["receive"]["good"], "reed");
        assert_eq!(exchange["rates"][0]["receive"]["amount"], 1);
        assert_eq!(exchange["variable_up_to"], 2);

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "the occupation has no printed cost");
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::Passive {
                rule: PassiveRule::ActionTiming(ActionTimingRule {
                    card_id: ID.to_owned(),
                    phase: ActionTimingPhase::BeforeWorkerSpace,
                    condition: ActionSpaceCondition::SpaceIn(barter_spaces()),
                    effect: ActionTimingEffect::OptionalGainOrOneForOneExchange {
                        gain_good: Good::Wood,
                        gain_amount: 2,
                        give_good: Good::Wood,
                        receive_good: Good::Reed,
                        max_exchanges: 2,
                    },
                    optional: true,
                }),
            }]
        );
    }

    /// build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, the chain `verified_band_a_cards`
    /// appends, so the definition reaches the default registry from one site.
    #[test]
    fn d119_is_collected_exactly_once_by_the_per_card_registry() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
    }

    #[test]
    fn d119_is_registered_and_dealt_after_its_rule_is_wired() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        assert!(
            registry.get_by_external(ID).is_some(),
            "D119 is in the default registry"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "D119 must join the {players}-player deal pool"
            );
        }
    }

    /// Contract `D119-choose-wood`: before Fencing, choose the flat branch and
    /// gain 2 wood without any reed.
    #[test]
    fn d119_choose_wood_gains_two_wood_before_fencing() {
        let rule = d119_rule();
        let mut scenario = scenario_with(0);
        assert_eq!(rules_for(&scenario, Space::Fencing).len(), 1);
        let outcome = scenario
            .run_gain_or_exchange_choice(0, &rule, GainOrExchangeChoice::Gain)
            .expect("the flat branch resolves");
        assert_eq!(
            outcome,
            ActionTimingOutcome::GainedGood {
                good: Good::Wood,
                amount: 2
            }
        );
        let owner = scenario.player(0);
        assert_eq!(owner.supply.wood, 2, "2 wood gained before the space");
        assert_eq!(owner.supply.reed, 0, "the flat branch gains no reed");
    }

    /// Contract `D119-choose-exchange-2-wood`: before Farm Expansion, exchange
    /// 2 of the 4 wood for 2 reed at the printed 1:1 rate.
    #[test]
    fn d119_choose_exchange_two_wood_before_farm_expansion() {
        let rule = d119_rule();
        let mut scenario = scenario_with(4);
        assert_eq!(rules_for(&scenario, Space::FarmExpansion).len(), 1);
        let outcome = scenario
            .run_gain_or_exchange_choice(0, &rule, GainOrExchangeChoice::Exchange { count: 2 })
            .expect("the exchange branch resolves");
        assert_eq!(
            outcome,
            ActionTimingOutcome::ExchangedGood {
                gave_good: Good::Wood,
                gave_amount: 2,
                received_good: Good::Reed,
                received_amount: 2,
            }
        );
        let owner = scenario.player(0);
        assert_eq!(owner.supply.wood, 2, "2 of the 4 wood are paid");
        assert_eq!(owner.supply.reed, 2, "each wood becomes 1 reed");
    }

    /// Contract `D119-choose-exchange-1-wood-of-4`: the exchange is variable
    /// up to 2, so 1 of 4 wood buys exactly 1 reed.
    #[test]
    fn d119_choose_exchange_one_wood_of_four_before_farm_redevelopment() {
        let rule = d119_rule();
        let mut scenario = scenario_with(4);
        assert_eq!(rules_for(&scenario, Space::FarmRedevelopment).len(), 1);
        let outcome = scenario
            .run_gain_or_exchange_choice(0, &rule, GainOrExchangeChoice::Exchange { count: 1 })
            .expect("a single exchange resolves");
        assert_eq!(
            outcome,
            ActionTimingOutcome::ExchangedGood {
                gave_good: Good::Wood,
                gave_amount: 1,
                received_good: Good::Reed,
                received_amount: 1,
            }
        );
        let owner = scenario.player(0);
        assert_eq!(owner.supply.wood, 3, "only 1 wood is paid");
        assert_eq!(owner.supply.reed, 1, "1 wood becomes 1 reed");
    }

    /// Contract `D119-no-wood-to-exchange`: with no wood the exchange branch
    /// cannot be taken, so the printed maximum stays the only limit and 0
    /// exchanges declines without touching the supply.
    #[test]
    fn d119_no_wood_to_exchange_declines_and_changes_nothing() {
        let rule = d119_rule();
        let mut scenario = scenario_with(0);
        let none = scenario.run_gain_or_exchange_choice(
            0,
            &rule,
            GainOrExchangeChoice::Exchange { count: 0 },
        );
        assert_eq!(none, Ok(ActionTimingOutcome::Declined));
        let one = scenario.run_gain_or_exchange_choice(
            0,
            &rule,
            GainOrExchangeChoice::Exchange { count: 1 },
        );
        assert!(one.is_err(), "no wood means no exchange");
        // The same rule answers an explicit decline, and the printed maximum
        // of 2 exchanges is enforced.
        let declined =
            scenario.run_gain_or_exchange_choice(0, &rule, GainOrExchangeChoice::Decline);
        assert_eq!(declined, Ok(ActionTimingOutcome::Declined));
        let owner = scenario.player(0);
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(owner.supply.reed, 0);

        let mut rich = scenario_with(4);
        let too_many = rich.run_gain_or_exchange_choice(
            0,
            &rule,
            GainOrExchangeChoice::Exchange { count: 3 },
        );
        assert!(too_many.is_err(), "at most 2 exchanges are printed");
        assert_eq!(rich.player(0).supply.wood, 4, "a refused answer pays nothing");
        assert_eq!(rich.player(0).supply.reed, 0, "a refused answer gains nothing");
    }

    /// Contract `D119-not-triggered-by-card-granted-action`: the offer is
    /// keyed on the action space itself, so spaces without a Build Fences /
    /// Build Rooms action — including card-hosted spaces — never offer it, and
    /// a card-granted action outside a space cannot reach the rule at all.
    #[test]
    fn d119_is_not_triggered_by_card_granted_actions() {
        let scenario = scenario_with(2);
        for space in barter_spaces() {
            assert_eq!(
                rules_for(&scenario, space).len(),
                1,
                "{space:?} carries a Build Fences / Build Rooms action"
            );
        }
        for space in [
            Space::DayLaborer,
            Space::Forest,
            Space::MeetingPlace,
            Space::GrainUtilization,
            // Card-hosted action spaces without Build Fences / Build Rooms.
            Space::Chapel,
            Space::Archway,
        ] {
            assert!(
                rules_for(&scenario, space).is_empty(),
                "{space:?} is not a Build Fences / Build Rooms space"
            );
        }
        // The single carried rule is the space-keyed offer, which is why a
        // card-granted action (no space) never fires it.
        assert_eq!(d119_rule().condition, ActionSpaceCondition::SpaceIn(barter_spaces()));

        // The shared applier does not choose a branch for the owner; the
        // answer has to arrive through the explicit choice.
        let mut refused = scenario_with(2);
        let no_choice = refused.trigger_space_timing(
            0,
            ActionTimingPhase::BeforeWorkerSpace,
            Space::Fencing,
            true,
            None,
        );
        assert!(no_choice.is_err(), "the owner must answer the offer");
        assert_eq!(refused.player(0).supply.wood, 2, "nothing changes");
    }

    /// The offer is worth exactly what the printed card says, so an unanswered
    /// offer on an unaffordable exchange leaves the owner untouched.
    #[test]
    fn d119_unaffordable_exchange_leaves_the_supply_untouched() {
        let rule = d119_rule();
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 1);
        let before = player.clone();
        assert!(
            apply_gain_or_exchange_choice(
                &mut player,
                &rule,
                GainOrExchangeChoice::Exchange { count: 2 }
            )
            .is_err(),
            "1 wood cannot pay a 2-unit exchange"
        );
        assert_eq!(player, before, "a refused exchange rolls back");
    }

    #[test]
    fn d119_plays_for_free_into_the_played_area() {
        let set = set_with_d119();
        let definition = set.definition(ID).expect("D119 in the set");
        let mut player = Player::new(0, 0);
        assert!(
            can_play(&set, definition, &player, 1, 0),
            "the uncosted occupation is playable at round 1"
        );
        let mut hand = vec![ID.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            ID,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("the legacy play must succeed");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![ID.to_owned()]);
    }

    fn live_game(wood: u32) -> Game {
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 119,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        for discarded in game.cards.discarded.values_mut() {
            discarded.retain(|id| id != ID);
        }
        game.public.active_player = 0;
        game.public.start_player = 0;
        game.public.players[0].played_cards.push(ID.to_owned());
        game.public.players[0].supply.wood = wood;
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::Fencing)
            {
                let displaced = game.public.revealed[0];
                game.public.revealed[0] = RoundCard::Fencing;
                game.hidden_round_deck[pos] = displaced;
            }
        }
        game
    }

    fn fencing_action() -> Action {
        Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![4]],
            },
        }
    }

    #[test]
    fn d119_live_offer_resolves_the_owner_exchange_choice_before_fencing() {
        let mut game = live_game(5);
        let transition = game
            .apply_with_decisions(fencing_action())
            .expect("D119 opens before Fencing");
        let Transition::Paused(pending) = transition else {
            panic!("the live before-worker offer must pause");
        };
        assert_eq!(pending.player, 0);
        assert!(matches!(
            &pending.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == ID && payload["type"] == "before_worker_gain_or_exchange"
        ));
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "type": "before_worker_gain_or_exchange",
                "choice": {"exchange": {"count": 1}}
            }),
        })
        .expect("the exchange choice resolves");
        assert_eq!(game.public.players[0].supply.reed, 1);
        assert!(game.public.used.contains(&Space::Fencing));
        assert!(!game.has_pending());
    }

    #[test]
    fn d119_headless_apply_defaults_to_the_two_wood_gain() {
        let mut game = live_game(2);
        game.apply(fencing_action())
            .expect("the default gain makes Fencing affordable");
        assert!(!game.has_pending());
        assert!(game.public.used.contains(&Space::Fencing));
    }
}
