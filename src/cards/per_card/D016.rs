// D016 木製ホエイ桶 (Wooden Whey Bucket) - per-card definition (Issue #3018).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D016 木製ホエイ桶 (Wooden Whey Bucket).
///
/// Minor improvement, cost wood 1 + food 1, 0 printed points, no prerequisite
/// (ledger `cost` / `prerequisite` columns, the authoritative transcription).
/// Printed body (ledger `card_text`): each time the owner uses the cumulative
/// space 「羊市場」 (Sheep Market) / 「牛市場」 (Cattle Market), immediately
/// before that use they may build exactly 1 stable for 1 wood / for free.
///
/// The two market branches ride the existing action-timing vocabulary
/// (`PassiveRule::ActionTiming` carrying
/// `ActionTimingRule::d016_wooden_whey_bucket_sheep` /
/// `::d016_wooden_whey_bucket_cattle` in src/action_timing_ops.rs), the same
/// shape B092 靴下編み and C112 脱穀者 use. Both rules are
/// `BeforeWorkerSpace` + `OptionalBuildStable`, so the stable is built before
/// the market's livestock is taken and the incoming animals can be housed.
/// The rules are optional (`optional: true`): declining builds nothing.
///
/// Like B092, the `OptionalBuildStable` timing effect is not yet read by the
/// live worker dispatch (only `OptionalExchangeGood` is, in
/// `before_space_exchange`), so `RegisteredCard::has_unwired_gameplay_effect`
/// keeps this card out of new games' deal pool until that wiring lands. The
/// definition still reaches the default registry through the build.rs-collected
/// per-card chain in `verified_band_a_cards`.
/// Spec: data/bga-card-specs/D016.json; tests: data/bga-card-tests/D016.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D016".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Food, 1)],
        points: 0,
        effects: vec![
            CardEffect::Passive {
                rule: PassiveRule::ActionTiming(
                    crate::action_timing_ops::ActionTimingRule::d016_wooden_whey_bucket_sheep(),
                ),
            },
            CardEffect::Passive {
                rule: PassiveRule::ActionTiming(
                    crate::action_timing_ops::ActionTimingRule::d016_wooden_whey_bucket_cattle(),
                ),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::action_timing_ops::{
        ActionSpaceCondition, ActionTimingEffect, ActionTimingOutcome, ActionTimingPhase,
        ActionTimingRule, ActionTimingScenario,
    };
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PassiveRule, PostPlayDestination,
    };
    use crate::model::{Good, Player, Space};

    /// The two timing rules carried by the definition, in printed order
    /// (sheep branch first, cattle branch second).
    fn d016_rules() -> Vec<ActionTimingRule> {
        card_definition()
            .effects
            .iter()
            .map(|effect| match effect {
                CardEffect::Passive {
                    rule: PassiveRule::ActionTiming(rule),
                } => rule.clone(),
                other => panic!("D016 carries only action-timing passives, got {other:?}"),
            })
            .collect()
    }

    fn set_with_d016() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn d016_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "D016");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        // Ledger cost column: wood:1;food:1.
        assert_eq!(definition.cost, vec![(Good::Wood, 1), (Good::Food, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            d016_rules(),
            vec![
                ActionTimingRule {
                    card_id: "D016".to_owned(),
                    phase: ActionTimingPhase::BeforeWorkerSpace,
                    condition: ActionSpaceCondition::SpaceIs(Space::SheepMarket),
                    effect: ActionTimingEffect::OptionalBuildStable { wood_cost: 1 },
                    optional: true,
                },
                ActionTimingRule {
                    card_id: "D016".to_owned(),
                    phase: ActionTimingPhase::BeforeWorkerSpace,
                    condition: ActionSpaceCondition::SpaceIs(Space::CattleMarket),
                    effect: ActionTimingEffect::OptionalBuildStable { wood_cost: 0 },
                    optional: true,
                },
            ]
        );
    }

    // Issue #3018 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d016_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D016")
                .count(),
            1
        );
    }

    #[test]
    fn d016_is_dealt_after_live_dispatch_wiring() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        assert!(
            registry.get_by_external("D016").is_some(),
            "D016 is in the default registry"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true)
                    .definition("D016")
                    .is_some(),
                "D016 is dealt at {players} players"
            );
        }
    }

    #[test]
    fn d016_live_sheep_market_offers_and_builds_a_stable_before_the_action() {
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::model::{Animal, Config, Game, RoundCard};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut set = crate::cards::verified_basic_card_set(2).unwrap();
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
        )
        .unwrap();
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D016");
        }
        game.cards.undealt.retain(|id| id != "D016");
        game.public.players[0].played_cards.push("D016".to_owned());
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.active_player = 0;
        game.public.revealed[0] = RoundCard::SheepMarket;
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
            })
            .expect("player 0 uses Sheep Market");
        let Transition::Paused(decision) = transition else {
            panic!("expected D016 stable offer, got {transition:?}");
        };
        let PendingKind::BuildStable {
            source_card,
            valid_sites,
            wood_cost,
            ..
        } = &decision.kind
        else {
            panic!("expected D016 BuildStable, got {:?}", decision.kind);
        };
        assert_eq!(source_card, "D016");
        assert_eq!(*wood_cost, 1);
        assert!(!valid_sites.is_empty());
        game.resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(0),
        })
        .expect("build the D016 stable");
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].occupied_stables(), 1);
    }

    /// Spec case D016-sheep: before using the Sheep Market, optionally build
    /// 1 stable for 1 wood. The stable stands before the market's livestock
    /// is taken, so the incoming sheep can be housed.
    #[test]
    fn d016_sheep_market_builds_a_stable_for_one_wood_before_the_sheep() {
        let mut scenario = ActionTimingScenario::new(2, 3018)
            .with_good(0, Good::Wood, 1)
            .with_timing_rule(0, d016_rules()[0].clone())
            .with_timing_rule(0, d016_rules()[1].clone());
        let outcomes = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::SheepMarket,
                true,
                Some(2),
            )
            .expect("the sheep-market trigger resolves");
        assert_eq!(
            outcomes,
            vec![(
                "D016".to_string(),
                ActionTimingOutcome::BuiltStable {
                    cell: 2,
                    wood_cost: 1
                }
            )]
        );
        let owner = scenario.player(0);
        assert_eq!(owner.supply.wood, 0, "the printed 1-wood price is paid");
        assert!(owner.farm[2].stable, "the stable stands before the sheep");
    }

    /// Spec case D016-cattle: before using the Cattle Market, optionally
    /// build 1 stable for free.
    #[test]
    fn d016_cattle_market_builds_a_free_stable_before_the_cattle() {
        let mut scenario = ActionTimingScenario::new(2, 3018)
            .with_good(0, Good::Wood, 0)
            .with_timing_rule(0, d016_rules()[0].clone())
            .with_timing_rule(0, d016_rules()[1].clone());
        let outcomes = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::CattleMarket,
                true,
                Some(3),
            )
            .expect("the cattle-market trigger resolves");
        assert_eq!(
            outcomes,
            vec![(
                "D016".to_string(),
                ActionTimingOutcome::BuiltStable {
                    cell: 3,
                    wood_cost: 0
                }
            )]
        );
        let owner = scenario.player(0);
        assert_eq!(owner.supply.wood, 0, "the cattle branch is free");
        assert!(owner.farm[3].stable, "the stable stands before the cattle");
    }

    /// Spec case D016-not-triggered: any other space (here Forest) does not
    /// build a stable, and declining the optional offer builds nothing.
    #[test]
    fn d016_other_spaces_and_declined_offers_build_nothing() {
        let mut scenario = ActionTimingScenario::new(2, 3018)
            .with_good(0, Good::Wood, 1)
            .with_timing_rule(0, d016_rules()[0].clone())
            .with_timing_rule(0, d016_rules()[1].clone());
        let outcomes = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::Forest,
                true,
                Some(2),
            )
            .expect("a non-market space resolves");
        assert!(outcomes.is_empty(), "Forest is not a market");
        assert!(!scenario.player(0).farm[2].stable);
        assert_eq!(scenario.player(0).supply.wood, 1, "nothing is paid");

        let declined = scenario
            .trigger_space_timing(
                0,
                ActionTimingPhase::BeforeWorkerSpace,
                Space::SheepMarket,
                false,
                Some(2),
            )
            .expect("declining resolves");
        assert_eq!(
            declined,
            vec![("D016".to_string(), ActionTimingOutcome::Declined)]
        );
        assert!(
            !scenario.player(0).farm[2].stable,
            "declined builds nothing"
        );
        assert_eq!(scenario.player(0).supply.wood, 1, "declined pays nothing");
    }

    #[test]
    fn d016_plays_for_its_printed_cost_into_the_played_area() {
        let set = set_with_d016();
        let mut player = Player::new(0, 1);
        player.supply.set(Good::Wood, 1);
        let mut hand = vec!["D016".to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            "D016",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("the printed cost is payable");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec!["D016"]);
        assert_eq!(player.supply.wood, 0, "1 wood paid");
        assert_eq!(player.supply.food, 0, "1 food paid");
    }

    #[test]
    fn d016_cannot_play_without_the_printed_cost() {
        let set = set_with_d016();
        let mut player = Player::new(0, 0);
        let old = player.clone();
        let mut hand = vec!["D016".to_owned()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut player,
                "D016",
                CardKind::MinorImprovement,
                1,
                0,
            )
            .is_err(),
            "no wood and no food cannot pay the printed cost"
        );
        assert_eq!(hand, vec!["D016".to_owned()], "the card stays in hand");
        assert_eq!(player, old, "nothing changes on a refused play");
    }
}
