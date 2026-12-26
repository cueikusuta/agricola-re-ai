// C085 ねぐら作り (Den Builder) - per-card definition (Issue #3465).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「レンガまたは石の家に住んでいるとき、小麦1と食料2を払うことができる。そうした場合、
//     このカードは人物がちょうど1人住める場所となる。」
// (In Agricola terminology "小麦" on the ledger row and the spec JSON's
// `grain` step refer to the `Good::Grain` crop; the spec and contract
// `data/bga-card-tests/C085.json` encode the cost as `grain: 1`.)
//
// Cost: none, 0 printed points, no prerequisite, occupation, eligibility 2/3/4
// players = yes, post_play = played area.
//
// Rule sources / timing approximation:
// - Printed timing is "while living in a clay or stone house", not restricted
//   to play. Per `docs/rule-decisions.md` item 6 and
//   `docs/vocab-design/fence-stable-livestock-six-cards.md` D-6 (U-5), the
//   anytime free-action window (V10/B5) is not in the engine yet, so the
//   project-accepted `on_play` approximation is used: the owner chooses to pay
//   or decline as play action data (`Detail::PlayOccupationChoice`), because a
//   Before-phase pause is refused by `dispatch_play` (#268 R2-P0-2).
// - Capacity uses the existing D-4 card-housing latch: inserting `"C085"` into
//   `Player::card_housing_latches` via `Player::grant_card_housing` adds +1 to
//   `Player::housing_capacity()` without changing physical `rooms()` or room
//   scoring, and latches permanently (no revocation condition per D-6).
//
// Wiring (follows the B113/B141 `OnPlayChoiceGain` + `PlayOccupationChoice`
// precedent, whose generic on-play scan is deliberately a no-op):
// - `OnPlayChoiceGain` carries the two-choice cardinality (option 0 = pay,
//   option 1 = decline); its option goods record the two payment components
//   (grain 1, food 2) and are never granted by the generic scan or projection.
// - `src/engine/work.rs` `play_occupation_with_fee_impl` accepts C085 in
//   `PlayOccupationChoice` and calls `apply_c085_den_builder_on_play` after
//   printed cost / Lessons fee payment, before the canonical zone move. Plain
//   `Detail::PlayOccupation` (`chosen_option: None`) declines the payment.
// - `src/cards/mod.rs` on-play projection skips C085 (plain play declines).
// - `src/policy.rs` picks option 0 only when in a clay/stone house with grain
//   1 and food 2 in stock, otherwise option 1 (decline), so the deterministic
//   policy never proposes an unpayable payment.
// - Granted/free occupation actions that auto-play without choice (B103 etc.)
//   either exclude `OnPlayChoiceGain` cards or pass `chosen_option: None`, so
//   they never trigger an unrequested payment.
//
// Registration: build.rs collects this file into `all_per_card_definitions()`,
// which `verified_band_c_cards()` chains for all ids starting with `'C'`.
// C085 had no literal in `src/cards/band_*.rs` on main, so no duplicate
// definition site exists and no ledger CSV edit is performed here.
// Spec: data/bga-card-specs/C085.json; contract cases:
// data/bga-card-tests/C085.json (`C085-clay`, `C085-stone`,
// `C085-wood-house`, `C085-declined`).

use crate::cards::{CardDefinition, CardEffect, CardKind, ChoiceGainOption, PostPlayDestination};
use crate::model::{Good, House, Player};

/// `Detail::PlayOccupationChoice` index for paying 1 grain + 2 food.
pub(crate) const C085_PAY_OPTION: usize = 0;
/// `Detail::PlayOccupationChoice` index for declining the optional payment.
pub(crate) const C085_DECLINE_OPTION: usize = 1;

/// Returns the CardDefinition for C085 ねぐら作り (Den Builder).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C085".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayChoiceGain {
            options: vec![
                ChoiceGainOption {
                    good: Good::Grain,
                    amount: 1,
                    per_animal: None,
                },
                ChoiceGainOption {
                    good: Good::Food,
                    amount: 2,
                    per_animal: None,
                },
            ],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Applies the optional C085 payment and housing latch for the owner.
///
/// - `None` (plain play) or `Some(C085_DECLINE_OPTION)` declines: no cost, no latch.
/// - `Some(C085_PAY_OPTION)` in a Wood house is a permissive no-op per the
///   `C085-wood-house` contract (`card_person_capacity: 0`, `grain_delta: 0`).
/// - `Some(C085_PAY_OPTION)` in a Clay or Stone house pays 1 grain + 2 food and
///   latches `"C085"` into `card_housing_latches` (idempotent set insert). The
///   helper itself is atomic on insufficient supply, and `Game::apply` also
///   executes on a cloned state, so failed plays never pay partially.
pub(crate) fn apply_c085_den_builder_on_play(
    player: &mut Player,
    chosen_option: Option<usize>,
) -> Result<(), String> {
    let pay = match chosen_option {
        None | Some(C085_DECLINE_OPTION) => false,
        Some(C085_PAY_OPTION) => true,
        Some(_) => return Err("C085 occupation choice index out of range".to_owned()),
    };
    if !pay || !matches!(player.house, House::Clay | House::Stone) {
        return Ok(());
    }
    player.supply.pay(Good::Grain, 1)?;
    if let Err(err) = player.supply.pay(Good::Food, 2) {
        player.supply.gain(Good::Grain, 1);
        return Err(err);
    }
    player.grant_card_housing("C085");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        apply_c085_den_builder_on_play, card_definition, C085_DECLINE_OPTION, C085_PAY_OPTION,
    };
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, CardEffect,
        CardKind, CardSet, ChoiceGainOption, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Player, Space};

    const CARD: &str = "C085";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C085.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C085.json"
    ));

    fn marker_options() -> Vec<ChoiceGainOption> {
        vec![
            ChoiceGainOption {
                good: Good::Grain,
                amount: 1,
                per_animal: None,
            },
            ChoiceGainOption {
                good: Good::Food,
                amount: 2,
                per_animal: None,
            },
        ]
    }

    #[test]
    fn c085_definition_matches_ledger_and_spec() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert_eq!(def.cost, vec![]);
        assert_eq!(def.points, 0);
        assert_eq!(def.use_limit, None);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![CardEffect::OnPlayChoiceGain {
                options: marker_options()
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C085 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "ねぐら作り");
        assert_eq!(spec["identity"]["name_en"], "Den Builder");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_play");
        assert_eq!(effect["optional"], true);
        assert_eq!(
            effect["conditions"][0]["predicate"],
            serde_json::json!("house_is")
        );
        assert_eq!(
            effect["conditions"][0]["params"]["house"],
            serde_json::json!(["clay", "stone"])
        );
        let steps = effect["steps"].as_array().expect("spec steps");
        assert_eq!(steps.len(), 3);
        assert_eq!(steps[0]["operation"], "spend_resource");
        assert_eq!(steps[0]["params"]["good"], "grain");
        assert_eq!(steps[0]["params"]["amount"], 1);
        assert_eq!(steps[1]["operation"], "spend_resource");
        assert_eq!(steps[1]["params"]["good"], "food");
        assert_eq!(steps[1]["params"]["amount"], 2);
        assert_eq!(steps[2]["operation"], "modify_capacity");
        assert_eq!(steps[2]["params"]["person_capacity"], 1);

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C085 contract");
        let cases = tests["cases"].as_array().expect("contract cases");
        let ids: Vec<&str> = cases.iter().map(|c| c["id"].as_str().unwrap()).collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("test_case_ids")
            .iter()
            .map(|id| id.as_str().unwrap())
            .collect();
        assert_eq!(ids, spec_ids);
        assert_eq!(
            ids,
            vec![
                "C085-clay",
                "C085-stone",
                "C085-wood-house",
                "C085-declined"
            ]
        );
        assert_eq!(cases[0]["expected"]["grain_delta"], -1);
        assert_eq!(cases[0]["expected"]["food_delta"], -2);
        assert_eq!(cases[0]["expected"]["card_person_capacity"], 1);
        assert_eq!(cases[1]["expected"]["grain_delta"], -1);
        assert_eq!(cases[1]["expected"]["food_delta"], -2);
        assert_eq!(cases[1]["expected"]["card_person_capacity"], 1);
        assert_eq!(cases[2]["expected"]["card_person_capacity"], 0);
        assert_eq!(cases[2]["expected"]["grain_delta"], 0);
        assert_eq!(cases[3]["expected"]["card_person_capacity"], 0);
        assert_eq!(cases[3]["expected"]["grain_delta"], 0);
    }

    #[test]
    fn c085_registered_once_in_default_pool_for_all_player_counts() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|c| c.id == CARD)
                .count(),
            1
        );
        let registry = default_registry();
        let registry_count = registry
            .iter()
            .filter(|card| card.external_id == CARD)
            .count();
        assert_eq!(registry_count, 1, "default registry holds C085 once");
        assert!(registry.get_by_external(CARD).is_some());

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found: Vec<_> = set.definitions.iter().filter(|c| c.id == CARD).collect();
            assert_eq!(found.len(), 1, "game set for {players}p contains C085 once");
            assert_eq!(found[0].effects, card_definition().effects);
        }
    }

    #[test]
    fn c085_playable_at_no_cost_in_any_round() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition(CARD).unwrap();
        for round in [1_u8, 7, 14] {
            assert!(can_play(&set, card, &Player::new(0, 0), round, 0));
        }
    }

    #[test]
    fn c085_helper_payment_condition_and_decline_matrix() {
        // Clay house, pays: grain 3 -> 2, food 5 -> 3, latch adds +1 capacity.
        let mut p = Player::new(0, 0);
        p.house = House::Clay;
        p.supply.grain = 3;
        p.supply.food = 5;
        let cap0 = p.housing_capacity();
        let rooms0 = p.rooms();
        apply_c085_den_builder_on_play(&mut p, Some(C085_PAY_OPTION)).unwrap();
        assert_eq!(p.supply.grain, 2);
        assert_eq!(p.supply.food, 3);
        assert!(p.card_housing_latches.contains(CARD));
        assert_eq!(p.housing_capacity(), cap0 + 1);
        assert_eq!(p.rooms(), rooms0);

        // Idempotent latch: applying again does not stack extra capacity.
        let cap1 = p.housing_capacity();
        apply_c085_den_builder_on_play(&mut p, Some(C085_PAY_OPTION)).unwrap();
        assert_eq!(p.housing_capacity(), cap1);

        // Stone house, pays.
        let mut stone = Player::new(0, 0);
        stone.house = House::Stone;
        stone.supply.grain = 1;
        stone.supply.food = 2;
        apply_c085_den_builder_on_play(&mut stone, Some(C085_PAY_OPTION)).unwrap();
        assert_eq!(stone.supply.grain, 0);
        assert_eq!(stone.supply.food, 0);
        assert!(stone.card_housing_latches.contains(CARD));

        // Wood house: pay request is a permissive no-op (no payment, no latch).
        let mut wood = Player::new(0, 0);
        wood.house = House::Wood;
        wood.supply.grain = 3;
        wood.supply.food = 5;
        apply_c085_den_builder_on_play(&mut wood, Some(C085_PAY_OPTION)).unwrap();
        assert_eq!(wood.supply.grain, 3);
        assert_eq!(wood.supply.food, 5);
        assert!(!wood.card_housing_latches.contains(CARD));

        // Decline option 1 and plain play None in a clay house do nothing.
        for choice in [None, Some(C085_DECLINE_OPTION)] {
            let mut decline = Player::new(0, 0);
            decline.house = House::Clay;
            decline.supply.grain = 3;
            decline.supply.food = 5;
            apply_c085_den_builder_on_play(&mut decline, choice).unwrap();
            assert_eq!(decline.supply.grain, 3);
            assert_eq!(decline.supply.food, 5);
            assert!(!decline.card_housing_latches.contains(CARD));
        }

        // Insufficient food rolls back the grain payment inside the helper.
        let mut poor = Player::new(0, 0);
        poor.house = House::Stone;
        poor.supply.grain = 1;
        poor.supply.food = 1;
        assert!(apply_c085_den_builder_on_play(&mut poor, Some(C085_PAY_OPTION)).is_err());
        assert_eq!(poor.supply.grain, 1);
        assert_eq!(poor.supply.food, 1);
        assert!(!poor.card_housing_latches.contains(CARD));

        // Out-of-range option is rejected.
        assert!(apply_c085_den_builder_on_play(&mut p, Some(7)).is_err());
    }

    fn c085_game(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        assert!(occupations.len() >= 13 && minors.len() >= 14);
        let mut hand0 = vec![CARD.to_owned()];
        hand0.extend(occupations.iter().take(6).cloned());
        hand0.extend(minors.iter().take(7).cloned());
        let mut hand1: Vec<String> = occupations.iter().skip(6).take(7).cloned().collect();
        hand1.extend(minors.iter().skip(7).take(7).cloned());
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, vec![hand0, hand1], 0)
            .expect("C085 test game setup")
    }

    fn apply_c085_lessons(game: &mut Game, detail: Detail) -> crate::engine::Result<()> {
        game.apply(Action {
            space: Space::Lessons,
            detail,
        })
    }

    #[test]
    fn c085_clay_and_stone_house_pay_choice_latches_housing() {
        for (seed, house) in [(8501_u64, House::Clay), (8502_u64, House::Stone)] {
            let mut game = c085_game(seed);
            game.public.players[0].house = house;
            game.public.players[0].supply.grain = 2;
            game.public.players[0].supply.food = 6;
            let housing_before = game.public.players[0].housing_capacity();
            let rooms_before = game.public.players[0].rooms();

            apply_c085_lessons(
                &mut game,
                Detail::PlayOccupationChoice {
                    card_id: CARD.to_owned(),
                    option: C085_PAY_OPTION,
                },
            )
            .expect("paying 1 grain and 2 food in a clay/stone house is legal");

            let p = &game.public.players[0];
            assert_eq!(p.supply.grain, 1, "{house:?}: grain delta -1");
            assert_eq!(
                p.supply.food, 4,
                "{house:?}: food delta -2 (cost 0, Lessons fee 0)"
            );
            assert!(p.played_cards.iter().any(|id| id == CARD));
            assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
            assert!(p.card_housing_latches.contains(CARD));
            assert_eq!(p.housing_capacity(), housing_before + 1);
            assert_eq!(p.rooms(), rooms_before, "card housing is not a room tile");
        }
    }

    #[test]
    fn c085_wood_house_and_decline_paths_do_not_latch_or_pay() {
        // Wood house + explicit pay option: no payment, no latch, card still played.
        let mut wood = c085_game(8503);
        wood.public.players[0].supply.grain = 2;
        wood.public.players[0].supply.food = 6;
        let cap_wood = wood.public.players[0].housing_capacity();
        apply_c085_lessons(
            &mut wood,
            Detail::PlayOccupationChoice {
                card_id: CARD.to_owned(),
                option: C085_PAY_OPTION,
            },
        )
        .expect("wood house play itself succeeds");
        let p = &wood.public.players[0];
        assert_eq!((p.supply.grain, p.supply.food), (2, 6));
        assert_eq!(p.housing_capacity(), cap_wood);
        assert!(p.card_housing_latches.is_empty());
        assert!(p.played_cards.iter().any(|id| id == CARD));

        // Decline option 1 and plain PlayOccupation in a clay house with goods.
        for (seed, detail) in [
            (
                8504_u64,
                Detail::PlayOccupationChoice {
                    card_id: CARD.to_owned(),
                    option: C085_DECLINE_OPTION,
                },
            ),
            (
                8505_u64,
                Detail::PlayOccupation {
                    card_id: CARD.to_owned(),
                },
            ),
        ] {
            let mut game = c085_game(seed);
            game.public.players[0].house = House::Clay;
            game.public.players[0].supply.grain = 2;
            game.public.players[0].supply.food = 6;
            let cap_before = game.public.players[0].housing_capacity();
            apply_c085_lessons(&mut game, detail).expect("declining play is legal");
            let p = &game.public.players[0];
            assert_eq!((p.supply.grain, p.supply.food), (2, 6));
            assert_eq!(p.housing_capacity(), cap_before);
            assert!(p.card_housing_latches.is_empty());
            assert!(p.played_cards.iter().any(|id| id == CARD));
        }
    }

    #[test]
    fn c085_unaffordable_or_out_of_range_choice_fails_atomically() {
        for (seed, grain, food, option) in [
            (8506_u64, 0_u32, 6_u32, C085_PAY_OPTION),
            (8507_u64, 2_u32, 1_u32, C085_PAY_OPTION),
            (8508_u64, 2_u32, 6_u32, 9_usize),
        ] {
            let mut game = c085_game(seed);
            game.public.players[0].house = House::Clay;
            game.public.players[0].supply.grain = grain;
            game.public.players[0].supply.food = food;
            let before = game.public.players[0].clone();
            let result = apply_c085_lessons(
                &mut game,
                Detail::PlayOccupationChoice {
                    card_id: CARD.to_owned(),
                    option,
                },
            );
            assert!(result.is_err(), "invalid payment option must be rejected");
            assert_eq!(
                game.public.players[0], before,
                "failed apply rolls back state"
            );
            assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        }
    }

    #[test]
    fn c085_policy_proposes_pay_only_when_affordable_and_house_qualifies() {
        for (seed, house, grain, food, expected_option) in [
            (8511_u64, House::Clay, 1_u32, 2_u32, C085_PAY_OPTION),
            (8512_u64, House::Stone, 3_u32, 4_u32, C085_PAY_OPTION),
            (8513_u64, House::Clay, 0_u32, 5_u32, C085_DECLINE_OPTION),
            (8514_u64, House::Stone, 2_u32, 1_u32, C085_DECLINE_OPTION),
            (8515_u64, House::Wood, 5_u32, 5_u32, C085_DECLINE_OPTION),
        ] {
            let mut game = c085_game(seed);
            game.public.players[0].house = house;
            game.public.players[0].supply.grain = grain;
            game.public.players[0].supply.food = food;
            let obs = game.observation(0).expect("observation for player 0");
            let detail =
                crate::policy::card_play_detail(&obs, Space::Lessons, CARD.to_owned(), true, 0);
            assert_eq!(
                detail,
                Some(Detail::PlayOccupationChoice {
                    card_id: CARD.to_owned(),
                    option: expected_option,
                }),
                "{house:?} grain={grain} food={food}"
            );
        }
    }
}
