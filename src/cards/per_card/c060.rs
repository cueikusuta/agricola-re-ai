// C060 Small Potter窯 (Small Potter's Oven) - per-card definition (Issue #3512).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv row C060 `card_text`, paraphrased
// here): when played, immediately gain 5 food. Each time you take the
// "Bake Bread" action, before it you may build the Clay Oven or Stone Oven
// major improvement. Cost (ledger / spec play.cost_expr): 2 clay plus
// returning a Clay Oven or Stone Oven. Printed points: 5. Kind:
// minor_improvement. Eligible at 2, 3 and 4 players.
//
// Implemented vocabulary (Issue #3984 C060 lane):
// - Cost: `cost = [(Clay, 2)]` plus the printed return of Clay Oven or Stone
//   Oven. The play prerequisite `HasImprovementAnyOf[ClayOven, StoneOven]`
//   keeps the ownership check, and the play dispatcher returns that oven to
//   the major-improvement supply board immediately after the card is played.
// - On play: `CardEffect::OnPlayGain { good: Food, amount: 5 }`.
// - Before each Bake Bread action: `CardEffect::BeforeBakeBuildMajorImprovement`
//   offers any market-available Clay Oven or Stone Oven whose printed cost is
//   payable. Accepting pays the normal cost via `buy_major_improvement` and the
//   pending bake then runs with the newly built oven; declining continues the
//   bake unchanged. C060 also unlocks Grain Utilization when no other baking
//   improvement exists but an offered oven can still be built.
// - Points: 5, played area destination.
//
// Card tag (2026-12-28): the spec's top-level `card_tags` records that C060
// counts as an oven (for C075 Firewood), is not an upgrade, and cannot bake
// (`{"tags": ["oven"], "upgrade": false, "can_bake": false}`). The vocabulary
// entry for `card_tags` is in docs/bga-card-effect-vocabulary.md.
//
// Sources (details in data/bga-card-specs/C060.json `bga.references` and
// docs/rule-decisions.md 2026-12-14 Lane-C Batch C4-1): official Lookout
// 2016 Revised Edition Appendix PDF p.2 (official; Clay/Stone Oven costs
// and immediate Bake Bread on build), Agricola RE Unofficial Compendium
// v4.1 note for C060 (unofficial) and the BGA wiki card page
// https://agricola.cloudfree.jp/?p=3029 (unofficial, checked 2026-12-14).
//
// Spec: data/bga-card-specs/C060.json. Test contract:
// data/bga-card-tests/C060.json (C060-normal implemented; C060-build /
// C060-declined / C060-timing-pending stay blocked on the before-bake
// build vocabulary and are pinned as unresolved in the tests below).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, Good, PostPlayDestination};
use crate::model::Improvement;

/// Returns the CardDefinition for C060 (Small Potter's Oven).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C060".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 5,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![Improvement::ClayOven, Improvement::StoneOven],
                },
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 5,
            },
            CardEffect::BeforeBakeBuildMajorImprovement {
                options: vec![Improvement::ClayOven, Improvement::StoneOven],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_c_cards, CardEffect, CardKind, CardRequirement, CardSet, Good,
        PostPlayDestination,
    };
    use crate::model::{Config, Game, Improvement, Player, Space};

    const CARD: &str = "C060";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C060.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C060.json"
    ));

    fn player_with(clay: u32, improvements: &[Improvement]) -> Player {
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Clay, clay);
        player.improvements = improvements.to_vec();
        player
    }

    #[test]
    fn c060_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 2)], "resource half of the printed cost");
        assert_eq!(definition.points, 5, "printed points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 3);
        assert_eq!(
            definition.effects[0],
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovementAnyOf {
                    improvements: vec![Improvement::ClayOven, Improvement::StoneOven],
                },
            }
        );
        assert_eq!(
            definition.effects[1],
            CardEffect::OnPlayGain { good: Good::Food, amount: 5 }
        );
        assert_eq!(
            definition.effects[2],
            CardEffect::BeforeBakeBuildMajorImprovement {
                options: vec![Improvement::ClayOven, Improvement::StoneOven],
            }
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C060 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["printed_points"], 5);
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "clay", "amount": 2 }])
        );
        assert_eq!(spec["play"]["prerequisites"][0]["predicate"], "has_improvement");
        assert_eq!(
            spec["play"]["prerequisites"][0]["params"]["kind"],
            serde_json::json!(["clay_oven", "stone_oven"])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2);
        assert_eq!(effects[0]["trigger"], "on_play");
        assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(effects[0]["steps"][0]["params"]["good"], "food");
        assert_eq!(effects[0]["steps"][0]["params"]["amount"], 5);
        assert_eq!(effects[1]["trigger"], "before_bake_bread");
        assert_eq!(effects[1]["optional"], true);
        assert_eq!(effects[1]["steps"][0]["params"]["kind"], "build_improvement");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("C060 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec!["C060-normal", "C060-build", "C060-declined", "C060-timing-pending"]
        );
    }

    #[test]
    fn c060_is_collected_exactly_once_into_every_player_pool() {
        assert_eq!(
            all_per_card_definitions().iter().filter(|c| c.id == CARD).count(),
            1,
            "C060 is defined exactly once"
        );
        assert_eq!(
            verified_band_c_cards().iter().filter(|c| c.id == CARD).count(),
            1,
            "C060 joins the band-C pool exactly once"
        );
        assert!(default_registry().get_by_external(CARD).is_some());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("C060 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 2)]);
            assert_eq!(card.points, 5);
            assert_eq!(card.effects.len(), 3, "{players}p projection keeps all effects");
        }
    }

    #[test]
    fn c060_play_gated_by_clay_and_oven_ownership() {
        let set = CardSet { definitions: vec![card_definition()] };
        let def = card_definition();
        assert!(can_play(&set, &def, &player_with(2, &[Improvement::ClayOven]), 1, 0));
        assert!(can_play(&set, &def, &player_with(5, &[Improvement::StoneOven]), 1, 0));
        assert!(!can_play(&set, &def, &player_with(1, &[Improvement::ClayOven]), 1, 0), "needs 2 clay");
        assert!(!can_play(&set, &def, &player_with(2, &[]), 1, 0), "needs a returned oven");
        assert!(!can_play(&set, &def, &player_with(2, &[Improvement::Fireplace2]), 1, 0), "a fireplace is not an oven");
    }

    /// Contract C060-normal: playing pays 2 clay and immediately gains 5 food.
    /// The live-game test below also verifies the returned oven reaches the
    /// supply board.
    #[test]
    fn c060_normal_play_pays_clay_and_gains_five_food() {
        let set = CardSet { definitions: vec![card_definition()] };
        let mut player = player_with(2, &[Improvement::ClayOven]);
        let mut hand = vec![CARD.to_owned()];
        crate::cards::play(&set, &mut hand, &mut player, CARD, CardKind::MinorImprovement, 1, 0)
            .expect("C060 playable with 2 clay and a Clay Oven");
        assert!(hand.is_empty());
        assert_eq!(player.supply.get(Good::Clay), 0, "2 clay paid");
        assert_eq!(player.supply.get(Good::Food), 5, "immediate 5 food");
        assert_eq!(player.card_points, 5, "printed points recorded");
        assert!(player.played_cards.iter().any(|id| id == CARD));
    }

    /// The same on-play gain resolves through a live 2-player game when the
    /// card is played from hand (scenario-level check of C060-normal).
    #[test]
    fn c060_normal_play_in_a_live_game_gains_five_food() {
        let mut set = crate::cards::verified_basic_card_set(2).expect("2p base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config { players: 2, seed: 60, additional_action_space_enabled: false },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.cards.hands[0].push(CARD.to_owned());
        let player = &mut game.public.players[0];
        player.supply.set(Good::Clay, 2);
        player.supply.set(Good::Food, 0);
        player.improvements.push(Improvement::StoneOven);
        game.public.improvement_market.retain(|i| *i != Improvement::StoneOven);
        game.apply(crate::engine::Action { space: crate::model::Space::MeetingPlace, detail: crate::engine::Detail::PlayMinor { card_id: CARD.to_owned() } })
            .expect("playing C060 in a live game");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(player.supply.get(Good::Food), 5);
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(
            !player.improvements.contains(&Improvement::StoneOven),
            "the returned Stone Oven leaves the owner"
        );
        assert_eq!(
            game.public
                .improvement_market
                .iter()
                .filter(|improvement| **improvement == Improvement::StoneOven)
                .count(),
            1,
            "the Stone Oven returns to the supply board"
        );
        game.validate().expect("valid state after playing C060");
    }

    fn before_bake_game() -> Game {
        use crate::cards::verified_basic_card_set;

        let mut set = verified_basic_card_set(2).expect("2p base set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 60,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        for oven in [Improvement::ClayOven, Improvement::StoneOven] {
            for player in &mut game.public.players {
                player.improvements.retain(|improvement| *improvement != oven);
            }
            if !game.public.improvement_market.contains(&oven) {
                game.public.improvement_market.push(oven);
            }
        }
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.start_player = 0;
        game.public.active_player = 0;
        while game.public.round < 5 {
            game.start_round().expect("advance round");
        }
        game.public.active_player = 0;
        game.public.workers_placed = vec![0; 2];
        game.public.used.clear();
        game
    }

    #[test]
    fn c060_unlocks_grain_utilization_without_any_baking_improvement() {
        let mut game = before_bake_game();
        game.public.players[0].supply.clay = 3;
        game.public.players[0].supply.stone = 1;
        assert!(game
            .public
            .players[0]
            .improvements
            .iter()
            .all(|improvement| crate::baking_capability::major_baking_profile(*improvement).is_none()));
        assert!(
            game.legal_spaces().contains(&Space::GrainUtilization),
            "C060 with an affordable oven unlocks Grain Utilization"
        );
    }

    #[test]
    fn c060_before_bake_builds_an_oven_and_bakes_with_it() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut game = before_bake_game();
        let player = &mut game.public.players[0];
        player.supply.clay = 3;
        player.supply.stone = 1;
        player.supply.grain = 1;
        player.supply.food = 0;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            })
            .expect("bake action with C060");
        let Transition::Paused(decision) = transition else {
            panic!("expected C060 before-bake offer, got {transition:?}");
        };
        let PendingKind::Custom {
            source_card,
            payload,
        } = &decision.kind
        else {
            panic!("expected C060 custom pending, got {:?}", decision.kind);
        };
        assert_eq!(source_card, CARD);
        assert_eq!(payload["type"], "c060_before_bake_build");
        let resolved = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"build": "clay_oven"}),
            })
            .expect("building the Clay Oven before baking");
        assert_eq!(resolved, Transition::Completed);
        let player = &game.public.players[0];
        assert!(player.improvements.contains(&Improvement::ClayOven));
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.stone, 0);
        assert_eq!(player.supply.grain, 0);
        assert!(player.supply.food > 0, "the new oven bakes the reserved grain");
        assert!(game.pending().is_none(), "the nested bake must not re-offer C060");
    }

    #[test]
    fn c060_before_bake_offer_can_be_declined() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;
        use crate::pending::{PendingResolution, Transition};

        let mut game = before_bake_game();
        let player = &mut game.public.players[0];
        player.supply.clay = 3;
        player.supply.stone = 1;
        player.supply.grain = 1;
        player.supply.food = 0;
        player.improvements.push(Improvement::Hearth4);
        game.public
            .improvement_market
            .retain(|improvement| *improvement != Improvement::Hearth4);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            })
            .expect("bake action with C060");
        assert!(matches!(transition, Transition::Paused(_)));
        let resolved = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"build": null}),
            })
            .expect("declining the C060 oven build");
        assert_eq!(resolved, Transition::Completed);
        let player = &game.public.players[0];
        assert!(!player.improvements.contains(&Improvement::ClayOven));
        assert!(player.improvements.contains(&Improvement::Hearth4));
        assert!(player.supply.food > 0, "existing baking still proceeds");
    }
}
