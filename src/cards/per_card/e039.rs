// E039 絵筆 (Paintbrush) - per-card definition (Issue #3362).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row E039
// `card_text`, cross-checked against the BGA wiki card page
// agricola.cloudfree.jp ?p=2714, last updated 2024-10-10, non-official
// fan wiki): at each harvest the owner may turn exactly 1 clay into 2 food
// or 1 bonus point.
//
// Identity (ledger row + data/bga-card-specs/E039.json): minor
// improvement, cost 1 wood, prerequisite 1 boar, 0 printed points,
// `post_play = played_area`. Player-count eligibility stays `unknown` in
// both the ledger and the spec (the E-deck rows carry no 2/3/4-player
// ruling), so this file adds no player-count prerequisite — the same
// unknown-eligibility stance as the other per-card E cards (E085/E091).
//
// Timing: the printed 「各収穫時に」 names no sub-phase. The project
// already resolved the identical wording for E153 Stone Sculptor
// (spec review note: exchange in each harvest's feeding phase, once per
// harvest, no partial payment) and this card follows that reading: the
// exchange runs in the feeding phase before the meal payment, so the
// food branch can feed the family and the clay on hand at feeding time
// (including clay gained earlier in the harvest) is the clay that can be
// spent. The spec JSON trigger is aligned to `harvest_feeding`
// accordingly; the ledger card_text itself is unchanged.
//
// Effect: the definition carries the existing
// `CardEffect::HarvestFeedingOptionalExchange` vocabulary with its two
// printed options (give exactly 1 clay -> receive 2 food, or give exactly
// 1 clay -> receive 1 bonus point) plus the `Prerequisite` boar guard —
// no new vocabulary variant is introduced. Execution stays plan-driven
// in `harvest::execute_harvest_feeding_exchanges`:
// `FeedingPlan::e039_paintbrush` carries the owner's single choice per
// harvest (food / bonus point / decline), the conversion itself runs
// through `threshold_and_cache_ops::apply_e039_paintbrush_harvest`
// (the pre-existing foundation helper), and a request the owner cannot
// cover (no clay) or does not own resolves to nothing — never a partial
// payment. A declined plan (`Skip`, the default) resolves to nothing,
// which is the printed optionality (「換えることができる」).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains
// (E039 is neither a C-deck id nor one of that chain's documented
// exact-id exclusions), so the definition reaches the default registry
// and every 2-4 player deal pool exactly once (the D108/E091 migrated
// shape). There is no second `id: "E039"` literal anywhere.
//
// Spec: data/bga-card-specs/E039.json; contract:
// data/bga-card-tests/E039.json (cases `E039-food`, `E039-point`,
// `E039-no-clay`).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, FeedingExchangeOption,
    PostPlayDestination,
};
use crate::model::{Animal, Good};

/// Returns the CardDefinition for E039 絵筆 (Paintbrush).
///
/// Minor improvement, cost 1 wood, prerequisite 1 boar, 0 printed points.
/// Once per harvest, in the feeding phase, the owner may convert exactly
/// 1 clay into 2 food or 1 bonus point — see the file header for sources
/// and the wiring.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E039".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumAnimals {
                    animal: Animal::Boar,
                    number: 1,
                },
            },
            CardEffect::HarvestFeedingOptionalExchange {
                options: vec![
                    FeedingExchangeOption {
                        give: vec![(Good::Clay, 1)],
                        take_field_grain: false,
                        receive_food: 2,
                        receive_points: 0,
                        receive_animal: false,
                    },
                    FeedingExchangeOption {
                        give: vec![(Good::Clay, 1)],
                        take_field_grain: false,
                        receive_food: 0,
                        receive_points: 1,
                        receive_animal: false,
                    },
                ],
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
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_a_cards,
        CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::harvest::FeedingPlan;
    use crate::model::{Animal, Config, Game, Good, Player};
    use crate::threshold_and_cache_ops::PaintbrushChoice;

    const CARD: &str = "E039";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E039.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E039.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e039_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)], "the printed cost is 1 wood");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.effects.len(), 2, "boar prerequisite + exchange");
        assert!(matches!(
            definition.effects[0],
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumAnimals {
                    animal: Animal::Boar,
                    number: 1,
                }
            }
        ));
        match &definition.effects[1] {
            CardEffect::HarvestFeedingOptionalExchange { options } => {
                assert_eq!(options.len(), 2, "the food branch and the bonus branch");
                assert_eq!(options[0].give, vec![(Good::Clay, 1)]);
                assert_eq!(options[0].receive_food, 2, "1 clay becomes 2 food");
                assert_eq!(options[0].receive_points, 0);
                assert!(!options[0].receive_animal);
                assert!(!options[0].take_field_grain);
                assert_eq!(options[1].give, vec![(Good::Clay, 1)]);
                assert_eq!(options[1].receive_food, 0, "the point branch grants no food");
                assert_eq!(options[1].receive_points, 1, "1 clay becomes 1 bonus point");
                assert!(!options[1].receive_animal);
                assert!(!options[1].take_field_grain);
            }
            other => panic!("unexpected E039 exchange effect: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E039 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "絵筆");
        assert_eq!(spec["identity"]["name_en"], "Paintbrush");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{
                "predicate": "animal_count_at_least",
                "params": { "animal": "boar", "n": 1 }
            }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(
                spec["bga"]["eligibility"][players], "unknown",
                "E-deck eligibility stays unknown (no player-count ruling)"
            );
        }
        // The printed effect the Issue names as authoritative: at each
        // harvest, optionally, exactly 1 clay becomes 2 food or 1 bonus
        // point. The feeding-phase trigger is the E153 reading of the same
        // printed wording (see the file header).
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "harvest_feeding");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_harvest");
        let options = effect["steps"][0]["params"]["options"].as_array().expect("options");
        assert_eq!(options.len(), 2);
        assert_eq!(options[0]["receive"][0]["good"], "food");
        assert_eq!(options[0]["receive"][0]["amount"], 2);
        assert_eq!(options[1]["kind"], "gain_points");
        assert_eq!(options[1]["points"], 1);
        assert_eq!(spec["review"]["implementation_status"], "tested");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("E039 contract");
        let cases = contract["cases"].as_array().expect("contract cases");
        let case_ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("spec id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
        assert_eq!(case_ids, vec!["E039-food", "E039-point", "E039-no-clay"]);
        assert_eq!(cases[0]["expected"]["clay_delta"], -1);
        assert_eq!(cases[0]["expected"]["food_delta"], 2);
        assert_eq!(cases[1]["expected"]["clay_delta"], -1);
        assert_eq!(cases[1]["expected"]["points_delta"], 1);
        assert_eq!(cases[2]["expected"]["clay_delta"], 0);
        assert_eq!(cases[2]["expected"]["food_delta"], 0);
    }

    // ---------------- auto-collection / registration ----------------

    #[test]
    fn e039_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one E039 reaches the default registry and every deal
        // pool (the D108/E091 per-card shape).
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A per-card chain carries E039 exactly once"
        );
        assert!(
            !crate::cards::verified_band_e_cards()
                .iter()
                .any(|card| card.id == CARD),
            "the single definition site is this per-card file, not band E"
        );
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("E039 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    // ---------------- play path ----------------

    /// The printed prerequisite is 1 boar (the ledger `prerequisite`
    /// column 「猪1」): without a boar the card cannot be played even with
    /// the wood in hand; with a boar and the wood it plays, pays exactly
    /// the wood, and stays in the played area at 0 printed points.
    #[test]
    fn e039_requires_one_boar_and_pays_one_wood() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };

        let mut no_boar = Player::new(0, 0);
        no_boar.supply.wood = 1;
        assert_eq!(no_boar.animal_count(Animal::Boar), 0);
        assert!(
            !can_play(&set, &definition, &no_boar, 1, 0),
            "0 boars must reject the play"
        );

        // A boar held as the player's pet satisfies `animal_count` through
        // the same count the play validator reads (`MinimumAnimals`).
        let mut with_boar = Player::new(0, 0);
        with_boar.supply.wood = 1;
        with_boar.pet = Some(Animal::Boar);
        assert_eq!(with_boar.animal_count(Animal::Boar), 1);
        assert!(can_play(&set, &definition, &with_boar, 1, 0));

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut with_boar,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("playing E039 succeeds");
        assert!(hand.is_empty());
        assert_eq!(with_boar.played_cards, vec![CARD]);
        assert_eq!(with_boar.supply.wood, 0, "exactly the printed 1 wood is paid");
        assert_eq!(with_boar.card_points, 0, "the card prints 0 points");
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with E039 optionally in seat 0's played area.
    /// `clay` seeds seat 0's stock; every player starts with 6 food so the
    /// family's meals are covered and accepted/declined runs differ only
    /// by the printed choice (the D108/A061 fixture shape; the contract's
    /// `setup` abstracts the same isolation).
    fn setup(clay: u32, food: u32, owned: bool) -> Game {
        let config = Config {
            players: 2,
            seed: 39,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, card_set_for_game(2, true)).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if owned {
            game.public.players[0].played_cards.push(CARD.to_owned());
        }
        for player in &mut game.public.players {
            player.supply.food = food;
        }
        game.public.players[0].supply.clay = clay;
        game
    }

    /// Runs one harvest of `round` for the prepared game with seat 0's
    /// `e039_paintbrush` plan choice; every other plan field stays at its
    /// default, so a declined control run isolates the printed conversion.
    fn run_harvest(mut game: Game, round: u8, choice: PaintbrushChoice) -> Game {
        game.public.round = round;
        let mut feeding = vec![FeedingPlan::default(); 2];
        feeding[0].e039_paintbrush = choice;
        let breeding: Vec<BreedingPlan> = game
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        game.harvest(&feeding, &breeding)
            .expect("the harvest must complete");
        game
    }

    /// Contract case E039-food: choosing food pays exactly 1 clay and
    /// grants exactly 2 food (before the identical meal payment), with no
    /// bonus point minted.
    #[test]
    fn e039_food_branch_turns_one_clay_into_two_food() {
        let declined = run_harvest(setup(2, 6, true), 4, PaintbrushChoice::Skip);
        let accepted = run_harvest(setup(2, 6, true), 4, PaintbrushChoice::Clay1ForFood2);
        let before = &declined.public.players[0];
        let after = &accepted.public.players[0];
        assert_eq!(before.supply.clay, 2, "the declined run keeps its clay");
        assert_eq!(after.supply.clay, 1, "exactly 1 clay is paid");
        assert_eq!(
            after.supply.food,
            before.supply.food + 2,
            "2 food is granted on top of the identical meal payment"
        );
        assert_eq!(after.bonus_points, before.bonus_points, "no point is minted");
    }

    /// Contract case E039-point: choosing the bonus point pays exactly
    /// 1 clay and grants exactly 1 bonus point (and no food).
    #[test]
    fn e039_point_branch_turns_one_clay_into_one_bonus_point() {
        let declined = run_harvest(setup(2, 6, true), 4, PaintbrushChoice::Skip);
        let accepted = run_harvest(setup(2, 6, true), 4, PaintbrushChoice::Clay1ForBonus1);
        let before = &declined.public.players[0];
        let after = &accepted.public.players[0];
        assert_eq!(after.supply.clay, 1, "exactly 1 clay is paid");
        assert_eq!(after.supply.food, before.supply.food, "no food is granted");
        assert_eq!(
            after.bonus_points,
            before.bonus_points + 1,
            "exactly 1 bonus point is granted"
        );
    }

    /// Contract case E039-no-clay: with 0 clay the food choice resolves
    /// to nothing (no partial payment, no food minted) and the harvest
    /// still completes.
    #[test]
    fn e039_without_clay_cannot_convert() {
        let declined = run_harvest(setup(0, 6, true), 4, PaintbrushChoice::Skip);
        let accepted = run_harvest(setup(0, 6, true), 4, PaintbrushChoice::Clay1ForFood2);
        let before = &declined.public.players[0].supply;
        let after = &accepted.public.players[0].supply;
        assert_eq!(after.clay, 0, "there is no clay to spend");
        assert_eq!(after.food, before.food, "no food is granted either");
    }

    /// Exactly one conversion resolves per harvest even with surplus clay
    /// (the plan carries a single choice), and the next harvest opens a
    /// fresh window: each harvest grants the choice once, not once per
    /// game.
    #[test]
    fn e039_converts_at_most_once_per_harvest_and_reopens_next_harvest() {
        let mut game = run_harvest(setup(3, 6, true), 4, PaintbrushChoice::Clay1ForFood2);
        assert_eq!(
            game.public.players[0].supply.clay, 2,
            "only one conversion in the round-4 harvest"
        );

        let declined_second = run_harvest(game.clone(), 7, PaintbrushChoice::Skip);
        game = run_harvest(game, 7, PaintbrushChoice::Clay1ForFood2);
        let declined_supply = &declined_second.public.players[0].supply;
        let after_second = &game.public.players[0].supply;
        assert_eq!(declined_supply.clay, 2, "the declined run keeps its clay");
        assert_eq!(
            after_second.clay, 1,
            "exactly one more conversion in the round-7 harvest"
        );
        assert_eq!(
            after_second.food,
            declined_supply.food + 2,
            "the reopened window grants 2 more food"
        );
    }

    /// The conversion is the owner's card effect: a player who has not
    /// played E039 gains neither branch from the plan choice even with
    /// clay in stock (the `owns("E039", ..)` gate in the feeding
    /// execution).
    #[test]
    fn e039_without_ownership_does_nothing() {
        let declined = run_harvest(setup(2, 6, false), 4, PaintbrushChoice::Skip);
        let accepted = run_harvest(setup(2, 6, false), 4, PaintbrushChoice::Clay1ForBonus1);
        let before = &declined.public.players[0];
        let after = &accepted.public.players[0];
        assert_eq!(after.supply.clay, 2, "no clay is paid without the card");
        assert_eq!(after.bonus_points, before.bonus_points, "no point is granted");
    }

    #[test]
    fn e039_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 2,
                seed: 39,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before, "save/reload preserves state hash");
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
