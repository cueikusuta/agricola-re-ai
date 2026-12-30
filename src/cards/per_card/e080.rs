// E080 石の庭 (Rock Garden) - per-card definition (Issue #2389).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger card_text, cross-checked against the third-party
// BGA wiki page for E080, checked 2026-11-24; unofficial source, not
// Lookout): only stone may be planted on this card; the card counts as
// 1 field but stone may be planted as if it were 3 fields; stone is sown
// and harvested like vegetables.
//
// Cost: none, no prerequisite, 0 printed points (ledger and BGA wiki
// agree). The played card itself is one virtual card field
// (counts_as_fields = 1, plants_as_fields = 3, stone only, sown and
// harvested like vegetables: pay 1 stone, place 2, yield 1 stone per
// field phase). Harvested stone stays stone (`Good::Stone`): the
// vegetable-like amounts only fix the stack sizes, so the stone never
// counts as a vegetable for crop effects or scoring. The field
// registration on play is wired in
// `card_zones::play_from_hand_in_round` (the D075/E068 shape), stone
// sowing reaches the field through `engine::stone_sow_cells` and the
// `Plant` stone slot encoding (mirroring the wood encoding; the internal
// vegetable `Crop` is only the stack-rule carrier and serializes back as
// stone), and harvesting runs through the shared card-field field phase,
// because the shared `card_field` infrastructure has no `CardEffect`
// vocabulary yet (the same reason C070, D075, E068 and E072 carry no
// field `CardEffect`).
//
// Spec: data/bga-card-specs/E080.json. Test contract:
// data/bga-card-tests/E080.json (E080-sow-stone,
// E080-counts-as-one-field, E080-harvest-stone, E080-grain-rejected).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E080 石の庭 (Rock Garden).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E080".to_owned(),
        kind: CardKind::MinorImprovement,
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
        all_per_card_definitions, card_set_for_game, CardKind, CardSet, IndexedCardSet,
        PostPlayDestination,
    };

    const CARD: &str = "E080";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E080.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E080.json"
    ));

    struct E080NormalGame {
        config: crate::model::Config,
        set: CardSet,
        hands: Vec<Vec<String>>,
        game: crate::model::Game,
    }

    fn e080_new_normal_game(seed: u64) -> E080NormalGame {
        use crate::model::{Config, Game};

        let set = card_set_for_game(2, true);
        let mut hands = vec![vec![CARD.to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let dealt = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(pool.by_ref().take(7 - dealt).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        let game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        E080NormalGame {
            config,
            set,
            hands,
            game,
        }
    }

    fn e080_replay_matches(setup: &E080NormalGame, game: &crate::model::Game) {
        let replay = crate::model::Game::replay_with_setup_and_start_player(
            setup.config.clone(),
            setup.set.clone(),
            Some(setup.hands.clone()),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
    }

    /// Pick the first legal filler work space for a throwaway placement.
    /// The basic accumulation spaces (Forest, ClayPit, Fishing, ReedBank,
    /// TravelingPlayers, Copse, Grove, Hollow) and DayLaborer all resolve
    /// with `Detail::None` and grant only resources/food, so they are safe
    /// to burn. The list is broad because a round only allows one use per
    /// space, so the three most obvious spaces (Forest, DayLaborer,
    /// ClayPit) can all be used up within a single round and leave the
    /// other seat without a legal filler.
    fn e080_filler_space(game: &crate::model::Game) -> crate::model::Space {
        use crate::model::Space;
        const FILLERS: [Space; 9] = [
            Space::Forest,
            Space::DayLaborer,
            Space::ClayPit,
            Space::Fishing,
            Space::ReedBank,
            Space::TravelingPlayers,
            Space::Copse,
            Space::Grove,
            Space::Hollow,
        ];
        FILLERS
            .iter()
            .copied()
            .find(|space| game.legal_spaces().contains(space))
            .unwrap_or_else(|| panic!("no filler space available"))
    }

    /// Burn filler placements until the current round's placements are
    /// exhausted and the engine opens the next round (or ends the game on
    /// round 14). Each action space takes one worker per round
    /// (`public.used`), so the helper rotates through distinct detail-free
    /// spaces via `e080_filler_space`; the same space is never burned twice
    /// within one round. Completing a harvest round this way fires its
    /// field phase (the E080 harvest).
    fn e080_complete_round(game: &mut crate::model::Game) {
        use crate::engine::{Action, Detail};

        let start_round = game.public.round;
        let mut guard = 0;
        while !game.public.finished && game.public.round == start_round {
            assert!(guard < 20, "round did not complete in time");
            guard += 1;
            let space = e080_filler_space(game);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }

    /// Play filler actions until the current round completes and a fresh
    /// HARVEST round starts with no worker placed yet. The field phase
    /// only fires on the harvest rounds (`HARVEST_ROUNDS`), so the
    /// caller must begin on one for the sow/harvest assertions below.
    fn e080_advance_to_fresh_harvest_round(game: &mut crate::model::Game) {
        use crate::engine::{Action, Detail};
        use crate::model::HARVEST_ROUNDS;

        let mut guard = 0;
        while !(HARVEST_ROUNDS.contains(&game.public.round)
            && game
                .public
                .workers_placed
                .iter()
                .all(|&placed| placed == 0))
        {
            assert!(guard < 60, "no fresh harvest round in time");
            guard += 1;
            let space = e080_filler_space(game);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }

    /// Play filler placements until it is player 0's turn again. Worker
    /// placements alternate between the seats, so player-0-targeted
    /// actions (quarry takes, sows) must wait for player 0's turn.
    fn e080_to_player_0_turn(game: &mut crate::model::Game) {
        use crate::engine::{Action, Detail};

        let mut guard = 0;
        while game.public.active_player != 0 {
            assert!(guard < 8, "active player did not return to 0");
            guard += 1;
            let space = e080_filler_space(game);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }

    /// Follow the board to acquire at least `need` stone for player 0.
    /// The Western/Eastern Quarry are round cards whose reveal round is
    /// shuffled, and their stone accumulation grows by one per round, so
    /// each revealed quarry is taken only once its accumulated stone
    /// covers the remaining need (taking it in its reveal round would
    /// yield just the single stone accumulated so far). Quarry takes and
    /// filler placements alternate between the seats, so the takes wait
    /// for player 0's turn and the other player's turns burn filler.
    fn e080_acquire_stone(game: &mut crate::model::Game, need: u32) {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let quarries = [Space::WesternQuarry, Space::EasternQuarry];
        let mut guard = 0;
        while game.public.players[0].supply.stone < need {
            assert!(guard < 200, "no quarry accumulated enough stone in time");
            guard += 1;
            if game.public.active_player != 0 {
                e080_to_player_0_turn(game);
                continue;
            }
            // Each work placement consumes the acting player's turn, so at
            // most ONE quarry may be taken per turn: taking a second one in
            // the same loop would credit the second take to player 1 and
            // leave player 0 short of the target. Pick the revealed quarry
            // with the largest accumulated stone that covers the remaining
            // need, take it, and yield the turn.
            let remaining = need - game.public.players[0].supply.stone;
            let best = quarries
                .iter()
                .filter(|quarry| {
                    let accumulated = game
                        .public
                        .accumulations
                        .get(quarry)
                        .copied()
                        .unwrap_or(0);
                    accumulated >= remaining && game.legal_spaces().contains(quarry)
                })
                .max_by_key(|quarry| game.public.accumulations.get(quarry).copied().unwrap_or(0));
            if let Some(quarry) = best {
                game.apply(Action {
                    space: *quarry,
                    detail: Detail::None,
                })
                .unwrap();
                continue;
            }
            // No quarry covers the remaining need on player 0's turn:
            // burn a filler placement to advance the round so the
            // accumulations (and any newly revealed quarry) keep growing.
            let space = e080_filler_space(game);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }

    fn e080_slot_remaining(player: &crate::model::Player) -> Vec<Option<u8>> {
        player.card_fields[0]
            .slots
            .iter()
            .map(|slot| slot.map(|planting| planting.remaining))
            .collect()
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e080_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "E080");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![], "the printed cost is none");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "no prerequisite and no CardEffect vocabulary for the card field"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E080 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "石の庭");
        assert_eq!(spec["identity"]["name_en"], "Rock Garden");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let effects = spec["effects"].as_array().expect("one effect");
        assert_eq!(effects.len(), 1, "card_as_field only");
        assert_eq!(effects[0]["trigger"], "passive");
        let field_step = &effects[0]["steps"][0];
        assert_eq!(field_step["operation"], "other");
        assert_eq!(field_step["params"]["kind"], "card_as_field");
        assert_eq!(field_step["params"]["counts_as_fields"], 1);
        assert_eq!(field_step["params"]["plants_as_fields"], 3);
        assert_eq!(
            field_step["params"]["allowed_crops"],
            serde_json::json!(["stone"])
        );
        assert_eq!(field_step["params"]["sow_harvest_like"], "vegetable");
        assert_eq!(field_step["params"]["is_farmyard_tile"], false);
        assert_eq!(effects[0]["optional"], false);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(
            spec["review"]["implementation_status"], "tested",
            "ledger and spec are accepted as tested"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("E080 contract");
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
            "E080-sow-stone",
            "E080-counts-as-one-field",
            "E080-harvest-stone",
            "E080-grain-rejected",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn e080_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the verified presets chain.
        let collected = all_per_card_definitions()
            .into_iter()
            .find(|card| card.id == CARD)
            .expect("E080 must join the collected per-card pool");
        assert_eq!(collected, card_definition());
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("E080 must join the game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- normal play (Game::apply + replay + save/load) ----------------

    #[test]
    fn e080_stone_only_sow_and_two_harvests_replay_in_normal_play() {
        use crate::engine::{card_field_sow_cell, Action, Detail};
        use crate::model::{Game, Space};
        use crate::policy::{DetailPolicy, SimpleDetails};

        let setup = e080_new_normal_game(80);
        let mut game = setup.game.clone();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].card_fields[0].spec.card_id, CARD);
        // With no stone, grain, vegetable or baking card in play, the Sow
        // action is not reachable yet and no stone-field hint is offered.
        assert!(!game.legal_spaces().contains(&Space::GrainUtilization));
        assert!(game
            .detail_hints(Space::GrainUtilization)
            .sow_stone_fields
            .is_empty());

        e080_acquire_stone(&mut game, 3);
        let supply = &game.public.players[0].supply;
        assert!(supply.stone >= 3);
        assert_eq!((supply.grain, supply.vegetable), (0, 0));

        // Start a fresh HARVEST round with no worker placed yet so the
        // three-slot sow is the round's first placement and completing the
        // round fires its field phase.
        e080_advance_to_fresh_harvest_round(&mut game);
        e080_to_player_0_turn(&mut game);
        let stone = game.public.players[0].supply.stone;
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));
        assert_eq!(
            game.detail_hints(Space::GrainUtilization).sow_stone_fields,
            vec![
                card_field_sow_cell(0, 0),
                card_field_sow_cell(0, 1),
                card_field_sow_cell(0, 2),
            ]
        );
        let sow = SimpleDetails
            .produce(&game.observation(0).unwrap(), Space::GrainUtilization)
            .unwrap();
        game.apply(sow).unwrap();

        let check = |game: &Game, expected, remaining| {
            let owner = &game.public.players[0];
            assert_eq!(owner.supply.stone, expected);
            assert_eq!(owner.fields(), 1);
            assert_eq!(owner.farm_fields(), 0);
            assert_eq!(e080_slot_remaining(owner), vec![remaining; 3]);
            assert!(game.public.players[1].card_fields.is_empty());
            assert_eq!(game.public.players[1].supply.stone, 0);
            e080_replay_matches(&setup, game);
        };
        check(&game, stone - 3, Some(2));
        // Completing the current harvest round with distinct legal filler
        // spaces fires the field phase (1 stone harvested per slot).
        e080_complete_round(&mut game);
        check(&game, stone, Some(1));
        // Advance to the next fresh harvest round and complete it the same
        // way: the second harvest takes the last stone from each slot.
        e080_advance_to_fresh_harvest_round(&mut game);
        e080_complete_round(&mut game);
        check(&game, stone + 3, None);

        let saved = game.save_json().expect("save_json");
        let loaded = Game::load_json(&saved).expect("load_json");
        assert_eq!(loaded.public, game.public);
    }

    #[test]
    fn e080_normal_play_two_slot_sow_two_harvests_and_save_load() {
        use crate::engine::{card_field_sow_cell, Action, Detail, Plant};
        use crate::model::{Game, Space};

        let setup = e080_new_normal_game(80);
        let mut game = setup.game.clone();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        e080_acquire_stone(&mut game, 3);
        e080_advance_to_fresh_harvest_round(&mut game);
        e080_to_player_0_turn(&mut game);
        let stone = game.public.players[0].supply.stone;
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));

        // Partial sow of 2 of the 3 slots in a single Sow action (each
        // action space allows one worker per round).
        let sow_two = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![
                    Plant::stone(card_field_sow_cell(0, 0)).expect("stone planting"),
                    Plant::stone(card_field_sow_cell(0, 1)).expect("stone planting"),
                ],
                bake: 0,
            },
        };
        game.apply(sow_two).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone - 2);
        assert_eq!(e080_slot_remaining(owner), vec![Some(2), Some(2), None]);
        // After sowing it is player 1's turn, so check player 0's cells
        // directly; `detail_hints` is scoped to `active_player`.
        assert_eq!(
            crate::engine::stone_sow_cells(owner).collect::<Vec<_>>(),
            vec![card_field_sow_cell(0, 2)]
        );
        e080_replay_matches(&setup, &game);

        // First harvest yields 1 stone per occupied slot (2 total).
        e080_complete_round(&mut game);
        e080_to_player_0_turn(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone);
        assert_eq!(e080_slot_remaining(owner), vec![Some(1), Some(1), None]);
        assert_eq!(
            game.detail_hints(Space::GrainUtilization).sow_stone_fields,
            vec![card_field_sow_cell(0, 2)]
        );

        let saved = game.save_json().expect("save_json");
        let loaded = Game::load_json(&saved).expect("load_json");
        assert_eq!(loaded.public, game.public);
        e080_replay_matches(&setup, &game);

        // Second harvest depletes both occupied slots.
        e080_advance_to_fresh_harvest_round(&mut game);
        e080_complete_round(&mut game);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone + 2);
        assert_eq!(e080_slot_remaining(owner), vec![None, None, None]);
        e080_replay_matches(&setup, &game);
    }

    #[test]
    fn e080_normal_play_single_slot_sow_and_two_harvests() {
        use crate::engine::{card_field_sow_cell, Action, Detail, Plant};
        use crate::model::{Game, Space};

        let setup = e080_new_normal_game(80);
        let mut game = setup.game.clone();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        e080_acquire_stone(&mut game, 2);
        e080_advance_to_fresh_harvest_round(&mut game);
        e080_to_player_0_turn(&mut game);
        let stone = game.public.players[0].supply.stone;
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));

        // 0-slot sow without baking is rejected without changing state.
        let before = game.public.clone();
        let empty = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 0,
            },
        };
        assert!(game.apply(empty).is_err());
        assert_eq!(game.public, before);

        // Separate game from the 2-slot test: sow exactly 1 slot.
        let sow_one = Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant::stone(card_field_sow_cell(0, 0)).expect("stone planting")],
                bake: 0,
            },
        };
        game.apply(sow_one).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, stone - 1);
        assert_eq!(e080_slot_remaining(owner), vec![Some(2), None, None]);
        assert_eq!(
            crate::engine::stone_sow_cells(owner).collect::<Vec<_>>(),
            vec![card_field_sow_cell(0, 1), card_field_sow_cell(0, 2)]
        );
        let saved = game.save_json().expect("save_json");
        assert_eq!(Game::load_json(&saved).expect("load_json").public, game.public);
        e080_replay_matches(&setup, &game);

        e080_complete_round(&mut game);
        e080_to_player_0_turn(&mut game);
        assert_eq!(game.public.players[0].supply.stone, stone);
        assert_eq!(
            e080_slot_remaining(&game.public.players[0]),
            vec![Some(1), None, None]
        );
        assert_eq!(
            game.detail_hints(Space::GrainUtilization).sow_stone_fields,
            vec![card_field_sow_cell(0, 1), card_field_sow_cell(0, 2)]
        );
        e080_advance_to_fresh_harvest_round(&mut game);
        e080_complete_round(&mut game);
        assert_eq!(game.public.players[0].supply.stone, stone + 1);
        assert_eq!(
            e080_slot_remaining(&game.public.players[0]),
            vec![None, None, None]
        );
        e080_replay_matches(&setup, &game);
    }

    #[test]
    fn e080_normal_play_rejects_grain_and_vegetable_while_farm_field_accepts_them() {
        use crate::card_field::CardFieldCrop;
        use crate::engine::{card_field_sow_cell, Action, Detail, Plant};
        use crate::model::{Crop, Space, Tile};

        let setup = e080_new_normal_game(80);
        let mut game = setup.game.clone();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();

        // Plow one real farmyard field and collect real grain while
        // player 0 still holds 0 stone.
        e080_to_player_0_turn(&mut game);
        let field_cell = game.detail_hints(Space::Farmland).plow_cells[0];
        game.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: field_cell },
        })
        .unwrap();
        let mut guard = 0;
        while game.public.players[0].supply.grain == 0 {
            assert!(guard < 40, "did not acquire grain in time");
            guard += 1;
            if game.public.active_player != 0 {
                e080_to_player_0_turn(&mut game);
                continue;
            }
            if game.legal_spaces().contains(&Space::GrainSeeds) {
                game.apply(Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                })
                .unwrap();
            } else {
                let space = e080_filler_space(&game);
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
        }
        e080_to_player_0_turn(&mut game);
        // GrainUtilization is a Stage 1 round card (rounds 1-4), so it may
        // not be revealed yet right after taking GrainSeeds on round 2.
        // Re-take GrainSeeds if a harvest feeding spent the seed while we
        // waited for the round card.
        let mut reveal_guard = 0;
        while !(game.public.players[0].supply.grain >= 1
            && game.legal_spaces().contains(&Space::GrainUtilization))
        {
            assert!(reveal_guard < 40, "GrainUtilization was not revealed in time");
            reveal_guard += 1;
            if game.public.players[0].supply.grain == 0
                && game.legal_spaces().contains(&Space::GrainSeeds)
            {
                game.apply(Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                })
                .unwrap();
            } else {
                let space = e080_filler_space(&game);
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            e080_to_player_0_turn(&mut game);
        }
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert!(game.public.players[0].supply.grain >= 1);
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));
        assert!(game
            .detail_hints(Space::GrainUtilization)
            .sow_stone_fields
            .is_empty());
        let before_no_stone = game.public.clone();
        assert!(game
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![
                        Plant::stone(card_field_sow_cell(0, 0)).expect("stone planting"),
                    ],
                    bake: 0,
                },
            })
            .is_err());
        assert_eq!(game.public, before_no_stone);

        // Acquire real vegetable (Stage 3) and real stone (Stage 2/4) so
        // player 0 simultaneously holds grain, vegetable, stone, an empty
        // farmyard field, and empty E080 slots.
        let quarries = [Space::WesternQuarry, Space::EasternQuarry];
        let mut guard = 0;
        while game.public.active_player != 0
            || game.public.players[0].supply.grain == 0
            || game.public.players[0].supply.vegetable == 0
            || game.public.players[0].supply.stone == 0
        {
            assert!(
                guard < 200,
                "did not acquire grain, vegetable, and stone in time"
            );
            guard += 1;
            if game.public.active_player != 0 {
                e080_to_player_0_turn(&mut game);
                continue;
            }
            if game.public.players[0].supply.grain == 0
                && game.legal_spaces().contains(&Space::GrainSeeds)
            {
                game.apply(Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                })
                .unwrap();
                continue;
            }
            if game.public.players[0].supply.vegetable == 0
                && game.legal_spaces().contains(&Space::VegetableSeeds)
            {
                game.apply(Action {
                    space: Space::VegetableSeeds,
                    detail: Detail::None,
                })
                .unwrap();
                continue;
            }
            if game.public.players[0].supply.stone == 0 {
                if let Some(quarry) = quarries.iter().find(|quarry| {
                    game.public
                        .accumulations
                        .get(quarry)
                        .copied()
                        .unwrap_or(0)
                        >= 1
                        && game.legal_spaces().contains(quarry)
                }) {
                    game.apply(Action {
                        space: *quarry,
                        detail: Detail::None,
                    })
                    .unwrap();
                    continue;
                }
            }
            let space = e080_filler_space(&game);
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        e080_to_player_0_turn(&mut game);
        if !game.legal_spaces().contains(&Space::GrainUtilization) {
            e080_complete_round(&mut game);
            e080_to_player_0_turn(&mut game);
        }
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));
        let expected_cells = vec![
            card_field_sow_cell(0, 0),
            card_field_sow_cell(0, 1),
            card_field_sow_cell(0, 2),
        ];
        assert_eq!(
            game.detail_hints(Space::GrainUtilization).sow_stone_fields,
            expected_cells
        );
        assert_eq!(
            game.detail_hints(Space::Cultivation).sow_stone_fields,
            expected_cells
        );

        let before = game.public.clone();
        let before_supply = before.players[0].supply.clone();
        assert!(before_supply.grain >= 1);
        assert!(before_supply.vegetable >= 1);
        assert!(before_supply.stone >= 1);

        // Positive control: the exact same player state can sow BOTH grain
        // and vegetable onto the normal farmyard field.
        let mut with_grain = game.clone();
        with_grain
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: field_cell,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            })
            .unwrap();
        assert_eq!(
            with_grain.public.players[0].supply.grain,
            before_supply.grain - 1
        );
        assert_eq!(
            with_grain.public.players[0].farm[field_cell].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            }
        );

        let mut with_veg = game.clone();
        with_veg
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: field_cell,
                        crop: Crop::Vegetable,
                        extra: false,
                    }],
                    bake: 0,
                },
            })
            .unwrap();
        assert_eq!(
            with_veg.public.players[0].supply.vegetable,
            before_supply.vegetable - 1
        );
        assert_eq!(
            with_veg.public.players[0].farm[field_cell].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2,
            }
        );

        // Mixed sow: sowing grain on the normal field and stone on E080
        // in one action keeps field counts separate and never inflates
        // crop counts with stone.
        let mut mixed = game.clone();
        mixed
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![
                        Plant {
                            cell: field_cell,
                            crop: Crop::Grain,
                            extra: false,
                        },
                        Plant::stone(card_field_sow_cell(0, 0)).expect("stone planting"),
                    ],
                    bake: 0,
                },
            })
            .unwrap();
        let mixed_owner = &mixed.public.players[0];
        assert_eq!(mixed_owner.farm_fields(), 1);
        assert_eq!(mixed_owner.fields(), 2);
        assert_eq!(mixed_owner.supply.grain, before_supply.grain - 1);
        assert_eq!(mixed_owner.supply.stone, before_supply.stone - 1);
        assert_eq!(mixed_owner.total_crop(Crop::Grain), before_supply.grain + 2);
        assert_eq!(
            mixed_owner.total_crop(Crop::Vegetable),
            before_supply.vegetable
        );
        assert_eq!(
            mixed_owner.card_fields[0].slots[0].map(|slot| (slot.crop, slot.remaining)),
            Some((CardFieldCrop::Stone, 2))
        );
        e080_replay_matches(&setup, &mixed);

        // Negative control: from the exact same legal state, grain and
        // vegetable plantings on E080 are rejected and mutate nothing.
        for crop in [Crop::Grain, Crop::Vegetable] {
            let illegal = Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: card_field_sow_cell(0, 0),
                        crop,
                        extra: false,
                    }],
                    bake: 0,
                },
            };
            assert!(
                game.apply(illegal).is_err(),
                "{crop:?} on the stone card field must be rejected"
            );
            assert_eq!(game.public, before);
        }

        // External JSON decoding rejects the reserved internal stone slot
        // tagged as a vegetable, while internal `engine::sow` rejects a
        // mismatched carrier crop (non-vegetable) on the stone slot.
        // (`Plant { cell: stone_raw, crop: Crop::Vegetable, extra: false }`
        // itself is the internal representation of `Plant::stone`.)
        let stone_raw = card_field_sow_cell(0, 0) + 4;
        assert!(serde_json::from_value::<Plant>(serde_json::json!({
            "cell": stone_raw,
            "crop": "vegetable"
        }))
        .is_err());
        assert!(game
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: stone_raw,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            })
            .is_err());
        assert_eq!(game.public, before);
    }

    // ---------------- play registration ----------------

    #[test]
    fn e080_play_registers_one_stone_card_field_with_three_slots() {
        use crate::card_field::{CardFieldCrop, SowHarvestLike};
        use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(IndexedCardSet::new(CardSet {
            definitions: vec![card_definition()],
        }));
        game.cards.hands[0] = vec!["E080".to_owned()];
        let mut improvement_market = Vec::new();

        {
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut improvement_market,
            };
            play_from_hand_in_round(&mut ctx, 0, "E080", 1).expect("E080 play resolves");
        }
        let owner = &game.public.players[0];
        assert_eq!(owner.played_cards, vec!["E080".to_owned()]);
        assert_eq!(owner.card_fields.len(), 1);
        let field = &owner.card_fields[0];
        assert_eq!(field.spec.card_id, "E080");
        assert_eq!(field.spec.counts_as_fields, 1);
        assert_eq!(field.spec.plants_as_fields, 3);
        assert_eq!(field.spec.allowed_crops, vec![CardFieldCrop::Stone]);
        assert_eq!(field.spec.sow_harvest_like, SowHarvestLike::LikeVegetable);
        assert!(!field.spec.is_farmyard_tile);
        assert_eq!(field.slots, vec![None, None, None]);

        // Contract case E080-counts-as-one-field: the card counts as
        // 1 field while planting as 3, and occupies no farmyard cell.
        assert_eq!(owner.fields(), 1);
        assert_eq!(owner.farm_fields(), 0);
        assert_eq!(field.plants_as_fields(), 3);

        // A duplicate registration fails closed (the deck holds one copy).
        assert!(crate::card_field::register_card_field(
            &mut game.public.players[0],
            crate::card_field::CardFieldSpec::stone_like_vegetable("E080", 1, 3),
        )
        .is_err());
    }

    // ---------------- sowing (contract: E080-sow-stone / E080-grain-rejected) ----------------

    #[test]
    fn e080_sow_stone_like_vegetable_places_two_and_rejects_crops() {
        use crate::card_field::CardFieldSpec;
        use crate::engine::{can_sow, card_field_sow_cell, sow, stone_sow_cells, Plant};
        use crate::model::{Crop, Player};

        let mut p = Player::new(0, 0);
        crate::card_field::register_card_field(
            &mut p,
            CardFieldSpec::stone_like_vegetable("E080", 1, 3),
        )
        .unwrap();
        let cell = card_field_sow_cell(0, 0);

        // Without stone in hand the empty card field keeps Sow unavailable,
        // and no stone sow target is offered.
        assert!(!can_sow(&p));
        assert_eq!(stone_sow_cells(&p).collect::<Vec<_>>(), Vec::<usize>::new());

        // Only stone may be sown: grain and vegetable plantings on the
        // card-field cell are rejected without paying anything.
        p.supply.grain = 1;
        p.supply.vegetable = 1;
        for crop in [Crop::Grain, Crop::Vegetable] {
            let planting = Plant {
                cell,
                crop,
                extra: false,
            };
            assert!(sow(&mut p, &[planting]).is_err(), "{crop:?} must be rejected");
        }
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.vegetable, 1);
        assert_eq!(p.card_fields[0].slots, vec![None, None, None]);

        // Sowing stone pays 1 stone from the supply and places the
        // vegetable-like stack of 2, addressed through the stone slot
        // encoding and serialized with the untagged cell.
        p.supply.stone = 1;
        assert!(can_sow(&p));
        assert_eq!(
            stone_sow_cells(&p).collect::<Vec<_>>(),
            vec![cell, card_field_sow_cell(0, 1), card_field_sow_cell(0, 2)]
        );
        let stone = Plant::stone(cell).expect("stone planting on the card field");
        assert!(stone.is_stone());
        let json = serde_json::to_value(&stone).unwrap();
        assert_eq!(json["crop"], "stone");
        assert_eq!(json["cell"], cell);
        assert_eq!(serde_json::from_value::<Plant>(json).unwrap(), stone);
        sow(&mut p, std::slice::from_ref(&stone)).expect("E080 stone sow resolves");
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.grain, 1, "sowing stone never touches grain");
        assert_eq!(p.supply.vegetable, 1, "sowing stone never touches vegetables");
        assert_eq!(
            p.card_fields[0].slots[0],
            Some(crate::card_field::CardFieldPlanting {
                crop: crate::card_field::CardFieldCrop::Stone,
                remaining: 2,
            })
        );

        // A stone sow is a card-field sow, not a vegetable field sow: it
        // must not count toward grain/vegetable after-sow hooks.
        let payload = crate::sow_hooks::SowPayload::from_plantings(&p, None, true, &[stone], &[]);
        assert!(payload.any_card_field_sown);
        assert_eq!(payload.sown_vegetable_fields, 0);
        assert_eq!(payload.sown_grain_fields, 0);
        assert_eq!(payload.distinct_crop_types, 0);
        assert!(!payload.planted_vegetable);
    }

    #[test]
    fn e080_sows_any_combination_of_the_three_slots() {
        use crate::card_field::{CardFieldCrop, CardFieldSpec};
        use crate::engine::{card_field_sow_cell, sow, Plant};
        use crate::model::Player;

        let mut p = Player::new(0, 0);
        crate::card_field::register_card_field(
            &mut p,
            CardFieldSpec::stone_like_vegetable("E080", 1, 3),
        )
        .unwrap();
        p.supply.stone = 3;

        // Partial sowing: two of the three slots in one Sow action.
        let plantings = [
            Plant::stone(card_field_sow_cell(0, 0)).unwrap(),
            Plant::stone(card_field_sow_cell(0, 2)).unwrap(),
        ];
        sow(&mut p, &plantings).expect("partial stone sow resolves");
        assert_eq!(p.supply.stone, 1);
        assert_eq!(
            p.card_fields[0]
                .slots
                .iter()
                .map(|slot| slot.map(|planting| (planting.crop, planting.remaining)))
                .collect::<Vec<_>>(),
            vec![
                Some((CardFieldCrop::Stone, 2)),
                None,
                Some((CardFieldCrop::Stone, 2)),
            ]
        );

        // Re-sowing an occupied slot is rejected without paying.
        let duplicate = Plant::stone(card_field_sow_cell(0, 0)).unwrap();
        assert!(sow(&mut p, &[duplicate]).is_err());
        assert_eq!(p.supply.stone, 1);
    }

    #[test]
    fn e080_c071_sow_options_include_stone_while_d115_excludes_it() {
        use crate::card_field::CardFieldSpec;
        use crate::engine::{card_field_sow_cell, Plant};
        use crate::model::Player;

        let mut p = Player::new(0, 0);
        crate::card_field::register_card_field(
            &mut p,
            CardFieldSpec::stone_like_vegetable("E080", 1, 3),
        )
        .unwrap();
        assert!(!crate::cards::per_card_generated::c071::sow_options(&p)
            .iter()
            .any(Plant::is_stone));
        assert!(!crate::cards::per_card_generated::d115::sow_options(&p)
            .iter()
            .any(Plant::is_stone));

        p.supply.stone = 1;
        let c071_stone: Vec<Plant> = crate::cards::per_card_generated::c071::sow_options(&p)
            .into_iter()
            .filter(Plant::is_stone)
            .collect();
        assert_eq!(
            c071_stone,
            (0..3)
                .map(|slot| Plant::stone(card_field_sow_cell(0, slot)).unwrap())
                .collect::<Vec<_>>()
        );
        assert!(!crate::cards::per_card_generated::d115::sow_options(&p)
            .iter()
            .any(Plant::is_stone));
    }

    // ---------------- harvest (contract: E080-harvest-stone) ----------------

    fn e080_game() -> crate::model::Game {
        use crate::model::{Config, Game};

        let mut game = Game::new(Config::default());
        game.card_set = std::sync::Arc::new(IndexedCardSet::new(CardSet {
            definitions: vec![card_definition()],
        }));
        game.public.round = 4;
        let p = &mut game.public.players[0];
        p.played_cards.push("E080".into());
        crate::card_field::register_card_field(
            p,
            crate::card_field::CardFieldSpec::stone_like_vegetable("E080", 1, 3),
        )
        .unwrap();
        game
    }

    /// Contract case `E080-harvest-stone`: with 4 stone standing across
    /// the slots, one field phase returns 1 stone per occupied slot (3)
    /// and leaves the remainder (1) on the card.
    #[test]
    fn e080_harvest_returns_one_stone_per_occupied_slot() {
        use crate::card_field::{resow_card_field_free, CardFieldCrop};

        let mut game = e080_game();
        {
            let p = &mut game.public.players[0];
            for slot in 0..3 {
                resow_card_field_free(p, "E080", slot, CardFieldCrop::Stone).unwrap();
            }
            // The contract stands 4 stone on the card field in total;
            // trim the fixture to the case shape (2 + 1 + 1).
            p.card_fields[0].slots[1].as_mut().unwrap().remaining = 1;
            p.card_fields[0].slots[2].as_mut().unwrap().remaining = 1;
        }

        game.harvest_fields().unwrap();

        let p = &game.public.players[0];
        assert_eq!(p.supply.stone, 3, "the harvested good is stone");
        assert_eq!(p.card_fields[0].total_goods(), 1);
        assert_eq!(
            p.card_fields[0].slots[0]
                .expect("one stone remains")
                .remaining,
            1
        );
        assert!(p.card_fields[0].slots[1].is_none());
        assert!(p.card_fields[0].slots[2].is_none());
    }

    /// Full production loop: pay 1 stone through the engine sow (2
    /// placed), then two field phases yield 1 stone each.
    #[test]
    fn e080_sown_field_yields_stone_each_harvest() {
        use crate::engine::{card_field_sow_cell, sow, Plant};

        let mut game = e080_game();
        {
            let p = &mut game.public.players[0];
            p.supply.stone = 1;
            let stone = Plant::stone(card_field_sow_cell(0, 0)).expect("stone planting");
            sow(p, &[stone]).expect("E080 stone sow resolves");
        }
        game.harvest_fields().unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.stone, 1, "one stone harvested, one remains");
        assert_eq!(
            p.card_fields[0].slots[0]
                .expect("stone remains")
                .remaining,
            1
        );

        game.harvest_fields().unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.stone, 2);
        assert_eq!(p.card_fields[0].slots, vec![None, None, None]);
        assert_eq!(p.supply.vegetable, 0, "stone harvests never credit vegetables");
    }
}
