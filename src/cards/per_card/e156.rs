// E156 粘土坑所有者 (Claypit Owner) - per-card definition (Issue #3441).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E156 `card_text`):
//   他のプレイヤーがコストにレンガが記載された進歩を出すか建設するたびに、食料1とレンガ1を得る。
// Each time another player plays or builds an improvement whose PRINTED
// cost includes clay, the owner gains 1 food and 1 clay.
//
// Mechanism: the printed definition carries no vocabulary effect
// (`effects: vec![]`, the D056 屠畜場 / B029 漬け物 barrel pattern); the
// reaction is wired at the engine's improvement build/play sites. Every
// minor improvement play funnels through
// `card_events::dispatch_play_with_board_spaces` and every major build route
// (the `buy_improvement_on_space` funnel plus the granted/free major builds
// that bypass it) calls `card_events::trigger_claypit_owner_improvement`,
// which scans OTHER seats for this card; the actor's own copy never fires
// for the actor (`other_player_only`). The judgment uses the PRINTED cost:
// `Improvement::cost` for a major (including the Fireplace-to-Hearth
// exchange, which is "建設" per the 2026-12-22 D080 レンガハンマー ruling)
// and `cards::printed_minor_improvement_cost` for a minor/multi-type play
// (choice-cost cards use the most expensive branch). Discounts,
// substitutions and the goods actually paid over never change the judgment.
//
// "進歩を出す" (minor plays from hand or from a granted improvement
// action) and "進歩を建設する" (major builds) both fire, once per event,
// uncapped. The D027 再教育 major swap is NOT a build (D080) and never
// fires. The owner's own improvements never fire the owner's copy.
//
// Cost: none. Points: 0. Post-play: played_area. Ledger eligibility is
// `unknown` at 2/3/4 players, so the registry projects the card as eligible
// at every count (only a ledger `no` excludes).
//
// Spec: data/bga-card-specs/E156.json (review.status `needs_resolution` kept;
// implementation_status `in_progress` is machine-synced to this partial
// per-card implementation — the JSON also records the vocabulary-gap that
// this implementation closes). Test contract: data/bga-card-tests/E156.json
// (E156-clay-improvement / E156-no-clay / E156-owner). The printed text is
// unambiguous and matches the third-party BGA wiki card page
// (https://agricola.cloudfree.jp/?p=2597, language ja, checked 2026-11-14);
// no official Lookout/BGA ruling for E156-specific timing was found, and the
// implementation stays within the printed text and the D080 printed-cost
// precedent.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E156 粘土坑所有者 (Claypit Owner).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E156".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardKind,
        CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, RoundCard, Space};
    use crate::registry::{build_default_registry, CardPool};
    use std::collections::BTreeSet;

    const CARD: &str = "E156";
    const CLAY_MINOR: &str = "E156_SCENARIO_CLAY_MINOR";
    const WOOD_MINOR: &str = "E156_SCENARIO_WOOD_MINOR";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E156.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E156.json"
    ));

    fn scenario_minor(id: &str, cost: Vec<(Good, u32)>) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_string(),
            kind: CardKind::MinorImprovement,
            cost,
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn occupation_filler(index: usize) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: format!("E156_SCENARIO_OCC_{index}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn minor_filler(index: usize) -> CardDefinition {
        scenario_minor(
            &format!("E156_SCENARIO_MIN_{index}"),
            vec![(Good::Wood, 1)],
        )
    }

    fn game_set() -> CardSet {
        let mut definitions = vec![
            card_definition(),
            scenario_minor(CLAY_MINOR, vec![(Good::Clay, 2)]),
            scenario_minor(WOOD_MINOR, vec![(Good::Wood, 2)]),
        ];
        for index in 0..14 {
            definitions.push(occupation_filler(index));
        }
        for index in 0..12 {
            definitions.push(minor_filler(index));
        }
        let set = CardSet { definitions };
        set.validate(2).expect("the E156 scenario set must validate");
        set
    }

    fn game_hands() -> Vec<Vec<String>> {
        let mut seat0 = vec![CLAY_MINOR.to_string(), WOOD_MINOR.to_string()];
        seat0.extend((0..7).map(|index| format!("E156_SCENARIO_OCC_{index}")));
        seat0.extend((0..5).map(|index| format!("E156_SCENARIO_MIN_{index}")));
        assert_eq!(seat0.len(), 14, "seat 0 deals seven of each kind");
        let mut seat1: Vec<String> = (7..14)
            .map(|index| format!("E156_SCENARIO_OCC_{index}"))
            .collect();
        seat1.extend((5..12).map(|index| format!("E156_SCENARIO_MIN_{index}")));
        assert_eq!(seat1.len(), 14, "seat 1 deals seven of each kind");
        vec![seat0, seat1]
    }

    fn new_game(start_player: usize) -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 11,
                additional_action_space_enabled: false,
            },
            game_set(),
            game_hands(),
            start_player,
        )
        .expect("the E156 scenario game must set up")
    }

    fn seat_played_card(game: &mut Game, player: usize, card_id: &str) {
        // The scenario hands deal only SCENARIO_* cards, so the card to seat
        // sits in `undealt`. Move it (never duplicate) so the location
        // partition invariant holds; E156 has 0 printed points, so the
        // cached card_points stays exact.
        let pos = game
            .cards
            .undealt
            .iter()
            .position(|id| id == card_id)
            .expect("the scenario card must sit in undealt");
        game.cards.undealt.remove(pos);
        game.public.players[player]
            .played_cards
            .push(card_id.to_string());
    }

    fn reveal_round_card(game: &mut Game, card: RoundCard) {
        assert_eq!(game.public.round, 1, "swap expects round 1 setup");
        if game.public.revealed.contains(&card) {
            return;
        }
        let hidden_pos = game
            .hidden_round_deck
            .iter()
            .position(|candidate| *candidate == card)
            .expect("the round card must remain in hidden_round_deck");
        // Swap within stage 1 so revealed/deck counts and uniqueness stay valid.
        let previous = game.public.revealed[0];
        game.public.revealed[0] = card;
        game.hidden_round_deck[hidden_pos] = previous;
        game.public.accumulations.remove(&Space::from(previous));
        game.public
            .animal_accumulations
            .remove(&Space::from(previous));
    }

    fn play_minor(game: &mut Game, card_id: &str) {
        reveal_round_card(game, RoundCard::MajorImprovement);
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: card_id.to_string(),
            },
        })
        .expect("playing the minor on the Major Improvement space must succeed");
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e156_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none(), "every occurrence fires");
        assert!(definition.effects.is_empty());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E156 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "粘土坑所有者");
        assert_eq!(spec["identity"]["name_en"], "Claypit Owner");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["printed_points"].as_i64(), Some(0));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_improvement");
        assert_eq!(effect["frequency"], "every_occurrence");
        let conditions = effect["conditions"].as_array().expect("conditions");
        assert!(conditions.iter().any(|condition| {
            condition["predicate"] == "other_player_only"
        }));
        assert!(conditions.iter().any(|condition| {
            condition["predicate"] == "improvement_cost_includes"
                && condition["params"]["good"] == "clay"
                && condition["params"]["printed"].as_bool() == Some(true)
        }));
        let steps = effect["steps"].as_array().expect("steps");
        assert_eq!(steps[0]["params"]["good"], "food");
        assert_eq!(steps[0]["params"]["amount"].as_u64(), Some(1));
        assert_eq!(steps[1]["params"]["good"], "clay");
        assert_eq!(steps[1]["params"]["amount"].as_u64(), Some(1));

        // The ledger (card_text) is authoritative and unchanged; the former
        // vocabulary gap is closed by the engine wiring and the spec review
        // now records that verified, tested state.
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert!(spec["review"]["unresolved_fields"]
            .as_array()
            .is_some_and(|fields| fields.is_empty()));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E156 contract");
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
            BTreeSet::from(["E156-clay-improvement", "E156-no-clay", "E156-owner"]),
            contract.into_iter().collect::<BTreeSet<_>>(),
        );
    }

    #[test]
    fn e156_is_collected_registered_and_dealt() {
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E156 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "E156 must join the experimental game set at {players} players"
            );
        }
        let registry = build_default_registry().expect("default registry builds");
        let entry = registry
            .get_by_external(CARD)
            .expect("E156 must be registered through the per-card chain");
        // The ledger records eligibility `unknown` at every count; only a
        // ledger `no` excludes, so the registry projects Yes everywhere.
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        let card_id = registry.card_id(CARD).expect("E156 registry id");
        for players in 2..=4 {
            assert!(CardPool::new(&registry, players).contains(card_id));
        }
    }

    // ---------------- engine wiring: the three contract cases ----------------

    #[test]
    fn e156_clay_improvement_grants_food_and_clay_to_the_other_player() {
        // E156-clay-improvement: acting player other than the owner plays an
        // improvement whose printed cost is clay 2 -> owner gains food 1 clay 1.
        let mut game = new_game(0);
        seat_played_card(&mut game, 1, CARD);
        game.public.players[0].supply.set(Good::Clay, 4);
        game.public.players[0].supply.set(Good::Wood, 0);
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[1].supply.set(Good::Food, 3);
        game.public.players[1].supply.set(Good::Clay, 0);
        play_minor(&mut game, CLAY_MINOR);
        assert_eq!(game.public.players[1].supply.food, 4, "owner gains 1 food");
        assert_eq!(game.public.players[1].supply.clay, 1, "owner gains 1 clay");
        assert_eq!(
            game.public.players[0].supply.food, 5,
            "the acting player gains nothing"
        );
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CLAY_MINOR));
    }

    #[test]
    fn e156_wood_improvement_grants_nothing() {
        // E156-no-clay: improvement without clay in its (printed) cost -> no gain.
        let mut game = new_game(0);
        seat_played_card(&mut game, 1, CARD);
        game.public.players[0].supply.set(Good::Clay, 0);
        game.public.players[0].supply.set(Good::Wood, 4);
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[1].supply.set(Good::Food, 3);
        game.public.players[1].supply.set(Good::Clay, 0);
        play_minor(&mut game, WOOD_MINOR);
        assert_eq!(game.public.players[1].supply.food, 3);
        assert_eq!(game.public.players[1].supply.clay, 0);
    }

    #[test]
    fn e156_owner_playing_a_clay_improvement_grants_nothing() {
        // E156-owner: only another player's improvement fires the card.
        let mut game = new_game(0);
        seat_played_card(&mut game, 0, CARD);
        game.public.players[0].supply.set(Good::Clay, 4);
        game.public.players[0].supply.set(Good::Wood, 0);
        game.public.players[0].supply.set(Good::Food, 3);
        game.public.players[1].supply.set(Good::Food, 5);
        game.public.players[1].supply.set(Good::Clay, 0);
        play_minor(&mut game, CLAY_MINOR);
        assert_eq!(game.public.players[0].supply.food, 3);
        assert_eq!(game.public.players[0].supply.clay, 2, "only the printed cost was paid");
        assert_eq!(game.public.players[1].supply.food, 5);
        assert_eq!(game.public.players[1].supply.clay, 0);
    }

    // ---------------- engine wiring: major builds ----------------

    #[test]
    fn e156_major_improvement_with_clay_in_the_printed_cost_fires() {
        for detail in [
            Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
            Detail::BuyDetailed {
                improvement: Improvement::Fireplace2,
                instant_baking: vec![],
            },
            Detail::BuyWithMode {
                improvement: Improvement::Fireplace2,
                instant_baking: vec![],
                mode: crate::engine::PurchaseMode::Pay,
            },
        ] {
            let mut game = new_game(0);
            seat_played_card(&mut game, 1, CARD);
            reveal_round_card(&mut game, RoundCard::MajorImprovement);
            game.public.players[0].supply.set(Good::Clay, 4);
            game.public.players[0].supply.set(Good::Food, 5);
            game.public.players[1].supply.set(Good::Food, 3);
            game.public.players[1].supply.set(Good::Clay, 0);
            game.apply(Action {
                space: Space::MajorImprovement,
                detail,
            })
            .expect("buying Fireplace2 must succeed");
            assert_eq!(game.public.players[1].supply.food, 4, "owner gains 1 food");
            assert_eq!(game.public.players[1].supply.clay, 1, "owner gains 1 clay");
            assert!(game.public.players[0]
                .improvements
                .contains(&Improvement::Fireplace2));
        }
    }

    #[test]
    fn e156_major_improvement_without_clay_in_the_printed_cost_does_not_fire() {
        let mut game = new_game(0);
        seat_played_card(&mut game, 1, CARD);
        reveal_round_card(&mut game, RoundCard::MajorImprovement);
        game.public.players[0].supply.set(Good::Wood, 2);
        game.public.players[0].supply.set(Good::Stone, 3);
        game.public.players[0].supply.set(Good::Clay, 0);
        game.public.players[0].supply.set(Good::Food, 5);
        game.public.players[1].supply.set(Good::Food, 3);
        game.public.players[1].supply.set(Good::Clay, 0);
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        })
        .expect("buying Well must succeed");
        assert_eq!(game.public.players[1].supply.food, 3);
        assert_eq!(game.public.players[1].supply.clay, 0);
        assert!(game.public.players[0].improvements.contains(&Improvement::Well));
    }
}
