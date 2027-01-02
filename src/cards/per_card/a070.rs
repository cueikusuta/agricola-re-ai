// A070 掘り取り機 (Lifting Machine) - per-card definition (Issue #2829, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A070 掘り取り機 (Lifting Machine).
///
/// Minor improvement, cost 1 wood, 0 printed points, prerequisite at least
/// 3 field tiles (ledger `data/bga-card-base-ledger.csv` row A070; printed
/// body: 「収穫のないラウンドが終わるたびに、畑1つだけから野菜1をあなたの
/// ストックに移せる。（これは畑フェイズではない）」). At the end of each round
/// WITHOUT a harvest the owner may move 1 vegetable from exactly one own
/// planted vegetable field to their personal supply; the move never counts
/// as a field phase (no sow/harvest action is consumed or modified).
///
/// Implementation rides the existing card-specific helper
/// `crate::field_crop_ops::apply_a070_digging_machine` (Kanban
/// `t_c3b557fd`), dispatched from the shared non-harvest round-end
/// vocabulary (`CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply`
/// -> `EventKind::RoundEnd` -> `card_events::round` handler), the same
/// belt-and-braces pattern as B053 彫刻学科 / D064 焼き菓子教室.
///
/// Determinism: the printed "may move" (whether at all, and which field)
/// is a player choice the round-end dispatcher cannot pause for
/// (`pause_permitted: false`, like B053/D064); the engine substitutes the
/// documented policy — move whenever a source exists, taking from the
/// lowest-index planted vegetable field (the same deterministic
/// substitution family as A003's ID-sorted-first policy). With no planted
/// vegetable field the offer resolves as the printed decline.
///
/// Spec: data/bga-card-specs/A070.json, test contract:
/// data/bga-card-tests/A070.json. The ledger keeps
/// `implementation_status: not_started` for this wave and the spec JSON must
/// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
/// flip is left to the batch step that owns the ledger CSV.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A070".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumFields(3),
            },
            CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        can_play, card_set_for_game, CardEffect, CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Good, Player, Space, Tile};

    const CARD: &str = "A070";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A070.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A070.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a070_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A070");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule: CardRequirement::MinimumFields(3),
            }, CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply] => {}
            other => panic!("unexpected A070 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A070 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "at_least_fields", "params": { "n": 3 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "round_end");
        assert_eq!(effect["conditions"][0]["predicate"], "round_has_no_harvest");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_round");
        assert_eq!(effect["decision_owner"], "owner");
        let step = &effect["steps"][0]["params"];
        assert_eq!(step["kind"], "move_field_good_to_supply");
        assert_eq!(step["good"], "vegetable");
        assert_eq!(step["good_amount"], 1);
        assert_eq!(step["max_source_fields"], 1);
        assert_eq!(step["counts_as_field_phase"], false);
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A070 contract");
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
        for required in ["A070-normal", "A070-not-triggered", "A070-boundary"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a070_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A070 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A070 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play path ----------------

    /// 畑3 prerequisite: fewer than 3 field tiles refuses the play; sown and
    /// unsown field tiles both count toward the 3 (ledger prerequisite 畑3).
    #[test]
    fn a070_requires_three_field_tiles_to_play() {
        let set = card_set_for_game(2, true);
        let def = set.definition(CARD).expect("A070 in the 2-player pool");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Wood, 5);
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        player.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "two field tiles must refuse the play"
        );
        player.farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(
            can_play(&set, def, &player, 5, 0),
            "three field tiles (one sown, two empty) must allow the play"
        );
    }

    /// A 2-player game with A070 in seat 0's hand and seat 0 starting.
    fn game_with_a070_in_hand() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "A070 must join the 2-player pool"
        );
        let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut source = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup")
    }

    fn play_a070() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    /// Run the RoundEnd queue; when A070's optional field lift is offered,
    /// resolve it with `index` (`None` declines).
    fn round_end_choice(game: &mut Game, index: Option<usize>) {
        let transition = game
            .run_post_harvest_round_end_stage()
            .expect("round-end stage");
        if matches!(transition, crate::pending::Transition::Paused(_)) {
            let resolution = match index {
                Some(index) => {
                    crate::returning_home::ReturningHomeResolution::ChooseOption { index }
                }
                None => crate::returning_home::ReturningHomeResolution::Decline,
            };
            game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::to_value(resolution).expect("resolution payload"),
            })
            .expect("returning-home choice resolves");
        }
    }

    /// Real move path: the play pays the printed 1 wood once, grants nothing
    /// immediately, and the first non-harvest round end lifts one vegetable
    /// from the (single) planted vegetable field into the supply.
    #[test]
    fn a070_real_play_pays_cost_once_and_the_round_end_lifts_one_vegetable() {
        let mut game = game_with_a070_in_hand();
        game.public.round = 5; // non-harvest round
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            owner.farm[3].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            owner.farm[4].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            owner.supply.set(Good::Wood, 3);
            owner.supply.set(Good::Vegetable, 0);
        }

        game.apply(play_a070())
            .expect("A070 playable with 3 field tiles");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 2, "the 1-wood cost is paid once");
        assert_eq!(
            owner.supply.vegetable, 0,
            "nothing moves on the play itself"
        );
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));

        round_end_choice(&mut game, Some(0));
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.vegetable, 1, "one vegetable lifted");
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "the source field loses its vegetable"
        );
        // No whole-game validate() here: the fixture mutates round/hands
        // directly (D079-style), which the round-progression invariants do
        // not track; the generic save/load suites cover serialization.
    }

    // ---------------- real-engine round-end behaviour ----------------

    /// A 3-player game whose default set already carries the auto-collected
    /// A070, with only A070 in front of player 0 so the round-end delta is
    /// attributable to it alone.
    fn setup_game(seed: u64) -> Game {
        let set = card_set_for_game(3, true);
        assert!(
            set.definition(CARD).is_some(),
            "A070 must join the default registry band pool"
        );
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game
    }

    /// Contract A070-normal: a planted vegetable field and a grain field at a
    /// non-harvest round end -> the owner gains exactly 1 vegetable, the
    /// vegetable field empties, the grain field is untouched.
    #[test]
    fn a070_normal_moves_one_vegetable_at_a_non_harvest_round_end() {
        let mut game = setup_game(220310);
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            owner.farm[3].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
            owner.supply.set(Good::Vegetable, 0);
        }
        game.public.round = 5; // non-harvest round

        round_end_choice(&mut game, Some(0));

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.vegetable, 1, "owner_vegetable_delta == 1");
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: None,
                remaining: 0
            },
            "field_vegetable_delta == -1"
        );
        assert_eq!(
            owner.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            },
            "field_grain_delta == 0"
        );
        // The move is owner-only: other players never lift anything.
        assert_eq!(game.public.players[1].supply.vegetable, 0);
        assert_eq!(game.public.players[2].supply.vegetable, 0);
    }

    /// Contract A070-not-triggered: at the end of a harvest round the
    /// machine does nothing.
    #[test]
    fn a070_does_not_trigger_on_a_harvest_round_end() {
        let mut game = setup_game(220311);
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            owner.supply.set(Good::Vegetable, 0);
        }
        game.public.round = 7; // harvest round

        round_end_choice(&mut game, None);

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.vegetable, 0, "owner_vegetable_delta == 0");
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            },
            "field_vegetable_delta == 0"
        );
    }

    /// Contract A070-boundary: with two planted vegetable fields the machine
    /// lifts from exactly ONE field (the documented lowest-index source), so
    /// no field is emptied by the move and the second field stays untouched.
    #[test]
    fn a070_boundary_lifts_from_one_field_only() {
        let mut game = setup_game(220312);
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            };
            owner.farm[3].tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            owner.supply.set(Good::Vegetable, 0);
        }
        game.public.round = 5; // non-harvest round

        round_end_choice(&mut game, Some(0));

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.vegetable, 1, "owner_vegetable_delta == 1");
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            },
            "the chosen source field loses exactly one vegetable"
        );
        assert_eq!(
            owner.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            },
            "the second field is untouched (one source field only)"
        );
    }

    /// Without a planted vegetable field the offer declines: nothing moves
    /// and the state is unchanged.
    #[test]
    fn a070_declines_without_a_planted_vegetable_field() {
        let mut game = setup_game(220313);
        {
            let owner = &mut game.public.players[0];
            owner.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
            owner.supply.set(Good::Vegetable, 0);
        }
        game.public.round = 5; // non-harvest round

        let transition = game
            .run_post_harvest_round_end_stage()
            .expect("round-end stage");

        assert!(
            matches!(transition, crate::pending::Transition::Completed),
            "no source field means no optional offer"
        );
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            },
            "no field changes without a vegetable source"
        );
    }
}
