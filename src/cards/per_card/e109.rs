// E109 編みひも作り (Braid Maker) - per-card definition (Issue #3463).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row E109
// `card_text`): each harvest, exchange 1 reed for 2 food; the
// Basketmaker's Workshop major improvement may also be built on a Minor
// Improvement action for 1 reed + 1 stone.
//
// Identity (ledger row + data/bga-card-specs/E109.json): occupation, no
// play cost, no printed prerequisite, 0 printed points,
// `post_play = played_area`; ledger eligibility 2/3 yes, 4 no.
//
// Effect 1 rides the existing `CardEffect::SpendResource` vocabulary with
// trigger `HarvestFeeding` (the same window D155/D108 use for the same
// printed phrasing): option pays exactly 1 reed and grants 2 food,
// `optional: true`, and `FeedingPlan::spend_choices` carries at most one
// index per card per harvest, which is the printed once-per-harvest cap.
// Declining and reed-shortfall both resolve to nothing (best-effort, no
// partial payment); the window runs before the meal payment.
//
// Effect 2 rides the existing `AllowMajorViaMinorScoped` passive with
// scope `Only([Basketry])` and `cost_override` 1 reed + 1 stone (printed
// cost 2 reed + 2 stone). `MajorCostOverrideMode::Override` replaces the
// printed cost. The engine prices the override on Minor Improvement
// actions today; `major_cost_with_cards` also applies it when the same
// improvement is bought on the Major Improvement space because the
// spec contract (`E109-basketry-via-major-action`) and the spec
// reading (`applies_to_major_action_too: true`) require the discounted
// price there too -- the player still chooses whether to build.
//
// Sources (see data/bga-card-specs/E109.json `bga.references`):
// official Revised Edition Appendix PDF p.2 (Basketmaker's Workshop
// standard cost 2 reed + 2 stone; once-per-harvest workshop conversion
// convention); BGA wiki card page agricola.cloudfree.jp ?p=2644
// (third-party, secondary); Unofficial Compendium v4.1 (compiled
// rulings, secondary); BGA bug #110323 fixed 2024-01-12 (classification
// as a reed-to-food conversion card). No unresolved rule question is
// known for the printed text itself; the spec's older vocabulary/engine
// gap is closed by the existing vocabularies plus the two-action price
// wiring in `engine/improvements.rs`.
//
// Registered through build.rs's per-card collector:
// `verified_band_a_cards` appends `all_per_card_definitions()`, so E109
// joins the default registry pool without touching any band file.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, MajorCostOverrideMode, MajorViaMinorScope,
    PassiveRule, PostPlayDestination, ResourceAmount, SpendResourceOption,
    SpendResourceTrigger,
};
use crate::model::{Good, Improvement};

/// Returns the CardDefinition for E109 編みひも作り (Braid Maker).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E109".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::SpendResource {
                trigger: SpendResourceTrigger::HarvestFeeding,
                options: vec![SpendResourceOption {
                    costs: vec![(Good::Reed, ResourceAmount::Fixed(1))],
                    gain_goods: vec![(Good::Food, ResourceAmount::Fixed(2))],
                    gain_animal: None,
                    gain_animals: Vec::new(),
                    gain_points: 0,
                    fence_cost: 0,
                }],
                optional: true,
            },
            CardEffect::Passive {
                rule: PassiveRule::AllowMajorViaMinorScoped {
                    scope: MajorViaMinorScope::Only(vec![Improvement::Basketry]),
                    cost_override: Some(vec![(Good::Reed, 1), (Good::Stone, 1)]),
                    cost_mode: Some(MajorCostOverrideMode::Override),
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::breeding::BreedingPlan;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, major_via_minor_allowed,
        CardDefinition, CardEffect, CardKind, CardSet, MajorCostOverrideMode,
        MajorViaMinorScope, PassiveRule, PostPlayDestination, ResourceAmount,
        SpendResourceTrigger,
    };
    use crate::harvest::FeedingPlan;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Improvement, Space};

    const CARD: &str = "E109";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E109.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E109.json"
    ));

    #[test]
    fn e109_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::SpendResource { trigger, options, optional },
                CardEffect::Passive { rule },
            ] => {
                assert_eq!(*trigger, SpendResourceTrigger::HarvestFeeding);
                assert!(*optional, "the printed exchange is an owner choice");
                assert_eq!(options.len(), 1, "one printed exchange option");
                let option = &options[0];
                assert_eq!(option.costs, vec![(Good::Reed, ResourceAmount::Fixed(1))]);
                assert_eq!(option.gain_goods, vec![(Good::Food, ResourceAmount::Fixed(2))]);
                assert!(option.gain_animal.is_none());
                assert_eq!(option.gain_points, 0);
                assert!(matches!(
                    rule,
                    PassiveRule::AllowMajorViaMinorScoped {
                        scope: MajorViaMinorScope::Only(improvements),
                        cost_override: Some(cost),
                        cost_mode: Some(MajorCostOverrideMode::Override),
                    } if improvements == &vec![Improvement::Basketry]
                        && cost == &vec![(Good::Reed, 1), (Good::Stone, 1)]
                ));
            }
            other => panic!("unexpected E109 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E109 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "編みひも作り");
        assert_eq!(spec["identity"]["name_en"], "Braid Maker");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "harvest_feeding");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E109 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array().expect("contract cases").iter()
            .map(|case| case["id"].as_str().expect("case id")).collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array().expect("ids").iter()
            .map(|id| id.as_str().expect("case id")).collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(contract, vec!["E109-reed-to-food", "E109-no-reed-no-conversion", "E109-basketry-via-minor-action", "E109-basketry-via-major-action"]);
    }

    #[test]
    fn e109_is_collected_into_the_generated_per_card_registration() {
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == CARD).count(), 1);
        assert_eq!(all_per_card_definitions().into_iter().find(|c| c.id == CARD).expect("E109 in per-card collector"), card_definition());
        let registry = default_registry();
        let entry = registry.get_by_external(CARD).expect("E109 in default registry");
        assert_eq!(entry.to_card_definition(), card_definition());
        for players in [2, 3] {
            assert!(card_set_for_game(players, true).definition(CARD).is_some(), "E109 joins the {players}p pool");
        }
    }

    fn pad(definitions: &mut Vec<CardDefinition>, kind: CardKind, n: usize, prefix: &str) {
        for i in 0..n {
            definitions.push(CardDefinition {
                id: format!("{prefix}_{i}"), kind, cost: vec![], points: 0,
                effects: vec![], use_limit: None,
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }

    /// Two-player game with E109 in seat 0 played area and Basketry on the market.
    fn setup(reed: u32, stone: u32, wood: u32) -> Game {
        let mut definitions = vec![card_definition()];
        pad(&mut definitions, CardKind::Occupation, 28, "PAD_OCC");
        pad(&mut definitions, CardKind::MinorImprovement, 28, "PAD_MIN");
        let mut game = Game::with_cards(
            Config { players: 2, seed: 109, additional_action_space_enabled: false },
            CardSet { definitions },
        ).expect("2p E109 game setup");
        for hand in &mut game.cards.hands { hand.retain(|id| id != CARD); }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players { player.supply.food = 6; }
        let s = &mut game.public.players[0].supply;
        s.reed = reed; s.stone = stone; s.wood = wood;
        if !game.public.improvement_market.contains(&Improvement::Basketry) {
            game.public.improvement_market.push(Improvement::Basketry);
        }
        // MajorImprovement is a revealed round space; expose it so the
        // test exercises the real apply gate instead of a hidden board.
        if !game.public.revealed.contains(&crate::model::RoundCard::MajorImprovement) {
            if let Some(pos) = game.hidden_round_deck.iter().position(|c| *c == crate::model::RoundCard::MajorImprovement) {
                let swapped = game.public.revealed[0];
                game.public.revealed[0] = crate::model::RoundCard::MajorImprovement;
                game.hidden_round_deck[pos] = swapped;
            }
        }
        game.public.active_player = 0;
        game.public.start_player = 0;
        game
    }

    fn run_harvest(mut game: Game, round: u8, exchange: bool) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 2];
        if exchange { feeding[0].spend_choices.insert(CARD.to_owned(), 0); }
        let breeding: Vec<BreedingPlan> = game.public.players.iter().map(BreedingPlan::simple).collect();
        game.harvest(&feeding, &breeding).expect("the harvest must complete");
        game
    }

    /// Contract E109-reed-to-food (+ decline control): accepting pays exactly
    /// 1 reed for 2 food once; declining keeps both.
    #[test]
    fn e109_exchange_pays_one_reed_for_two_food() {
        let declined = run_harvest(setup(2, 0, 0), 4, false);
        let accepted = run_harvest(setup(2, 0, 0), 4, true);
        assert_eq!(declined.public.players[0].supply.reed, 2, "decline keeps the reed");
        assert_eq!(accepted.public.players[0].supply.reed, 1, "exactly 1 reed is paid");
        assert_eq!(accepted.public.players[0].supply.food, declined.public.players[0].supply.food + 2);
    }

    /// Contract E109-no-reed-no-conversion: without reed the accepted choice
    /// resolves to nothing and the harvest still completes.
    #[test]
    fn e109_exchange_without_reed_resolves_to_nothing() {
        let declined = run_harvest(setup(0, 0, 0), 4, false);
        let accepted = run_harvest(setup(0, 0, 0), 4, true);
        assert_eq!(accepted.public.players[0].supply.reed, 0);
        assert_eq!(accepted.public.players[0].supply.food, declined.public.players[0].supply.food);
    }

    /// Once per harvest, and the window reopens next harvest.
    #[test]
    fn e109_exchange_resolves_once_per_harvest_and_reopens() {
        let mut game = run_harvest(setup(5, 0, 0), 4, true);
        assert_eq!(game.public.players[0].supply.reed, 4, "one exchange in round 4");
        game = run_harvest(game, 7, true);
        assert_eq!(game.public.players[0].supply.reed, 3, "one more in round 7");
    }

    /// Contract E109-basketry-via-minor-action through the real MeetingPlace
    /// (Minor Improvement) path, plus permission scope checks.
    #[test]
    fn e109_basketry_via_minor_action_pays_one_reed_one_stone() {
        let set = card_set_for_game(2, true);
        assert!(major_via_minor_allowed(&set, &[CARD.to_owned()], Improvement::Basketry));
        assert!(!major_via_minor_allowed(&set, &[CARD.to_owned()], Improvement::Joinery), "scope is Basketry only");
        assert!(!major_via_minor_allowed(&set, &[], Improvement::Basketry), "not in play, no permission");

        let mut game = setup(1, 1, 0);
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::Buy { improvement: Improvement::Basketry, instant_bake: 0 } })
            .expect("minor-action Basketry build must succeed");
        let p = &game.public.players[0];
        assert!(p.improvements.contains(&Improvement::Basketry));
        assert_eq!(p.supply.reed, 0, "pays the overridden 1 reed");
        assert_eq!(p.supply.stone, 0, "pays the overridden 1 stone");
    }

    /// Contract E109-basketry-via-major-action through the real
    /// MajorImprovement space: same 1 reed + 1 stone price.
    #[test]
    fn e109_basketry_via_major_action_pays_one_reed_one_stone() {
        let mut game = setup(1, 1, 0);
        game.apply(Action { space: Space::MajorImprovement, detail: Detail::Buy { improvement: Improvement::Basketry, instant_bake: 0 } })
            .expect("major-action Basketry build must succeed");
        let p = &game.public.players[0];
        assert!(p.improvements.contains(&Improvement::Basketry));
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.stone, 0);
    }

    /// Without E109 in play both actions charge the printed 2 reed + 2 stone,
    /// so 1 reed + 1 stone fails before any payment.
    #[test]
    fn e109_without_card_printed_cost_still_applies() {
        for space in [Space::MeetingPlace, Space::MajorImprovement] {
            let mut game = setup(1, 1, 0);
            game.public.players[0].played_cards.retain(|id| id != CARD);
            let result = game.apply(Action { space, detail: Detail::Buy { improvement: Improvement::Basketry, instant_bake: 0 } });
            assert!(result.is_err(), "{space:?} must charge printed cost without E109");
            let p = &game.public.players[0];
            assert_eq!(p.supply.reed, 1, "no partial payment on {space:?}");
            assert_eq!(p.supply.stone, 1);
            assert!(!p.improvements.contains(&Improvement::Basketry));
        }
    }

    #[test]
    fn e109_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(Config { players: 2, seed: 7, additional_action_space_enabled: false }, set).expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before);
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
