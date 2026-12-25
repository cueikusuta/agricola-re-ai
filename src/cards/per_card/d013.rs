// D013 こて (Trowel) - per-card definition (Issue #3017, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D013 こて (Trowel).
///
/// Minor improvement, cost 1 wood, 0 printed points, no prerequisites
/// (authoritative source: `data/bga-card-base-ledger.csv` row D013 `card_text`:
/// 「いつでも、あなたは石の家に改築できる。木の家からなら、そのコストは各部屋につき
/// 石材1葦1食料1。レンガの家からなら各部屋につき石材1。」).
///
/// The effect is a V10 anytime free action using the dedicated
/// `AnytimeActionKind::RenovateToStoneByMaterial` variant (appended at the
/// tail of `AnytimeActionKind` in `src/cards/types.rs` so existing serde bytes
/// and `CardSet::content_hash` stay untouched):
/// - From a wooden house (`House::Wood`): `wood_per_room` requires 1 stone,
///   1 reed, and 1 food per room (multiplied by `player.rooms()`).
/// - From a clay/brick house (`House::Clay`): `clay_per_room` requires 1 stone
///   per room with 0 reed (multiplied by `player.rooms()`).
/// - Already stone (`House::Stone`) or `renovation_forbidden` is rejected.
/// - `triggers_downstream: true` routes completed renovations through
///   `Game::advance_free_renovation` so downstream renovation events (e.g.
///   D077/D163 and `AfterRenovation*` triggers, per BGA Bug #142468) fire.
/// - `allowed_windows` declares the own-turn windows
///   (`OwnTurnBeforeWork` + `OwnTurnAfterWork`), matching E013, B032, and
///   Issue #3017's acceptance criteria; harvest sub-windows and other players'
///   turns remain deferred to the shared V10 boundary wiring (Issue #2636).
///
/// Sources: ledger `card_text` (operating authority); spec
/// `data/bga-card-specs/D013.json` and contract `data/bga-card-tests/D013.json`
/// (`D013-wood-house`, `D013-brick-house`); Compendium v4.1, BGA Wiki
/// https://agricola.cloudfree.jp/?p=2908, BGA Bug #92281 & #142468.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D013".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: true,
            action: AnytimeActionKind::RenovateToStoneByMaterial {
                wood_per_room: vec![(Good::Stone, 1), (Good::Reed, 1), (Good::Food, 1)],
                clay_per_room: vec![(Good::Stone, 1)],
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::anytime_free_action_ops::{trowel_renovation_cost, RenovationHouseMaterial};
    use crate::cards::{
        all_per_card_definitions, can_play, card_definition as registry_card_definition,
        card_set_for_game, play, verified_band_a_cards, verified_band_d_cards,
        verified_basic_card_set, AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind,
        CardEffect, CardKind, CardSet, CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, House, Player, Space, Tile};
    use crate::pending::{PendingDecision, PendingKind};

    const CARD: &str = "D013";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D013.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D013.json"
    ));

    fn d013_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    /// Set connected room tiles on `player` for `rooms` in 2..=5.
    /// `Player::new` already places rooms on cells 0 and 5 (vertically
    /// adjacent); adding cells 1, 6, 2 in sequence keeps the room component
    /// orthogonally connected for `Game::validate`.
    fn set_room_count(player: &mut Player, rooms: usize) {
        match rooms {
            2 => {}
            3 => {
                player.farm[1].tile = Tile::Room;
            }
            4 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
            }
            5 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
                player.farm[2].tile = Tile::Room;
            }
            other => panic!("unsupported test room count {other}"),
        }
        assert_eq!(player.rooms(), rooms);
    }

    /// Two-player game where seat 0 owns played D013 in the pre-work window
    /// with specified house material and connected room count.
    fn game_with_d013(house: House, rooms: usize) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 13,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].house = house;
        set_room_count(&mut game.public.players[0], rooms);
        // Pin starting supplies to 0 so every cost assertion reads exact deltas.
        for player in &mut game.public.players {
            player.supply.wood = 0;
            player.supply.clay = 0;
            player.supply.reed = 0;
            player.supply.stone = 0;
            player.supply.food = 0;
        }
        game
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d013_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D013");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        match definition.effects.as_slice() {
            [CardEffect::Anytime(spec)] => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                assert!(spec.triggers_downstream);
                match &spec.action {
                    AnytimeActionKind::RenovateToStoneByMaterial {
                        wood_per_room,
                        clay_per_room,
                    } => {
                        assert_eq!(
                            wood_per_room,
                            &vec![(Good::Stone, 1), (Good::Reed, 1), (Good::Food, 1)]
                        );
                        assert_eq!(clay_per_room, &vec![(Good::Stone, 1)]);
                        // Cross-check expanded per-room costs against the shared
                        // D013 domain helper `trowel_renovation_cost`.
                        for rooms in [2_u32, 3, 4] {
                            let expected_wood =
                                trowel_renovation_cost(RenovationHouseMaterial::Wood, rooms)
                                    .expect("wood cost");
                            let expected_clay =
                                trowel_renovation_cost(RenovationHouseMaterial::Clay, rooms)
                                    .expect("clay cost");
                            let expanded_wood: Vec<(Good, u32)> = wood_per_room
                                .iter()
                                .map(|&(good, amt)| (good, amt * rooms))
                                .collect();
                            let expanded_clay: Vec<(Good, u32)> = clay_per_room
                                .iter()
                                .map(|&(good, amt)| (good, amt * rooms))
                                .collect();
                            assert_eq!(expanded_wood, expected_wood);
                            assert_eq!(expanded_clay, expected_clay);
                        }
                    }
                    other => panic!("unexpected D013 anytime action: {other:?}"),
                }

                let accepts = |window: ActionWindow| {
                    spec.allowed_windows
                        .iter()
                        .any(|kind| window.matches_spec(*kind))
                };
                assert!(accepts(ActionWindow::OwnTurnBeforeWork));
                assert!(accepts(ActionWindow::OwnTurnAfterWork));
                assert!(!accepts(ActionWindow::RoundStartAfterSetup));
                assert!(!accepts(ActionWindow::Closed));
            }
            other => panic!("unexpected D013 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D013 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "こて");
        assert_eq!(spec["identity"]["name_en"], "Trowel");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D013 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["D013-wood-house", "D013-brick-house"]);
        assert_eq!(cases, spec_ids);
    }

    #[test]
    fn d013_is_collected_into_the_game_card_set_and_reachable_from_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition(CARD).is_none());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D013 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
        }
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
        assert!(registry_card_definition(CARD).is_some());
    }

    // ---------------- play path ----------------

    #[test]
    fn d013_plays_for_one_wood_and_stays_in_played_area() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let def = set.definition(CARD).expect("D013 in the set");
        let mut player = Player::new(0, 0);
        assert!(!can_play(&set, def, &player, 1, 0), "no wood must refuse");
        player.supply.wood = 1;
        assert!(can_play(&set, def, &player, 1, 0), "1 wood must allow");

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("playing D013 with 1 wood succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);

        // Also verify playing D013 through the live Game::apply MeetingPlace path
        // and renovating in the same round on the real engine.
        let cards = card_set_for_game(2, true);
        let occs: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .take(14)
            .map(|c| c.id.clone())
            .collect();
        let other_minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != CARD)
            .take(13)
            .map(|c| c.id.clone())
            .collect();
        assert_eq!(occs.len(), 14);
        assert_eq!(other_minors.len(), 13);
        let mut hand0_minors = vec![CARD.to_owned()];
        hand0_minors.extend(other_minors.iter().take(6).cloned());
        let hand1_minors: Vec<String> = other_minors.iter().skip(6).cloned().collect();
        let hands = vec![
            occs[..7]
                .iter()
                .cloned()
                .chain(hand0_minors)
                .collect::<Vec<_>>(),
            occs[7..]
                .iter()
                .cloned()
                .chain(hand1_minors)
                .collect::<Vec<_>>(),
        ];
        let config = Config {
            players: 2,
            seed: 1301,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(config, cards, hands, 0)
            .expect("drafted game setup");
        for p in &mut game.public.players {
            p.supply.wood = 1;
            p.supply.clay = 0;
            p.supply.reed = 0;
            p.supply.stone = 0;
            p.supply.food = 0;
        }
        game.public.players[0].supply.reed = 2;
        game.public.players[0].supply.stone = 2;
        game.public.players[0].supply.food = 2;

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("play D013 on MeetingPlace");
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].played_cards, vec![CARD]);
        assert_eq!(game.public.active_player, 1);

        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 places on DayLaborer");
        assert_eq!(game.public.active_player, 0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );

        game.apply_free(0, d013_action())
            .expect("renovate 2-room wood house to stone on own turn");
        assert_eq!(game.public.players[0].house, House::Stone);
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.players[0].supply.reed, 0);
        assert_eq!(game.public.players[0].supply.food, 0);

        game.validate()
            .expect("valid game state after D013 play and renovation");
    }

    // ---------------- material-specific renovation costs ----------------

    #[test]
    fn d013_wood_house_renovates_to_stone_with_per_room_cost_contract_case() {
        // Contract case D013-wood-house: 3 rooms, wood house -> 3 stone, 3 reed, 3 food.
        let mut game = game_with_d013(House::Wood, 3);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        game.public.players[0].supply.stone = 3;
        game.public.players[0].supply.reed = 3;
        game.public.players[0].supply.food = 3;
        game.public.players[0].supply.wood = 2;

        let action = d013_action();
        assert!(game.is_hard_commit(&action));
        assert!(game.legal_anytime_actions(0).contains(&action));
        assert!(game.validate_free(0, &action).is_ok());

        game.apply_free(0, action.clone())
            .expect("3-room wood->stone renovation via D013");
        let p = &game.public.players[0];
        assert_eq!(p.house, House::Stone);
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.wood, 2, "wood supply is untouched");
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, action).is_err(), "already Stone");
        game.validate().expect("valid game state after wood->stone");

        // 2-room wood house: needs 2 stone + 2 reed + 2 food (proves reed is per room,
        // not 1 total as in RenovateToStone, matching BGA Bug #92281).
        let mut wood2 = game_with_d013(House::Wood, 2);
        wood2.public.players[0].supply.stone = 2;
        wood2.public.players[0].supply.reed = 1;
        wood2.public.players[0].supply.food = 2;
        assert!(!wood2.legal_anytime_actions(0).contains(&d013_action()));
        assert!(wood2.apply_free(0, d013_action()).is_err());
        assert_eq!(wood2.public.players[0].house, House::Wood);

        wood2.public.players[0].supply.reed = 2;
        wood2
            .apply_free(0, d013_action())
            .expect("2-room wood->stone costs 2S+2R+2F");
        assert_eq!(wood2.public.players[0].house, House::Stone);
        assert_eq!(wood2.public.players[0].supply.stone, 0);
        assert_eq!(wood2.public.players[0].supply.reed, 0);
        assert_eq!(wood2.public.players[0].supply.food, 0);

        // 4-room wood house: costs 4 stone + 4 reed + 4 food.
        let mut wood4 = game_with_d013(House::Wood, 4);
        wood4.public.players[0].supply.stone = 4;
        wood4.public.players[0].supply.reed = 4;
        wood4.public.players[0].supply.food = 4;
        wood4
            .apply_free(0, d013_action())
            .expect("4-room wood->stone costs 4S+4R+4F");
        assert_eq!(wood4.public.players[0].house, House::Stone);
        assert_eq!(wood4.public.players[0].supply.stone, 0);
        assert_eq!(wood4.public.players[0].supply.reed, 0);
        assert_eq!(wood4.public.players[0].supply.food, 0);
    }

    #[test]
    fn d013_brick_house_renovates_to_stone_for_stone_only_with_zero_reed_contract_case() {
        // Contract case D013-brick-house: 3 rooms, clay house -> 3 stone, 0 reed.
        let mut game = game_with_d013(House::Clay, 3);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        game.public.players[0].supply.stone = 3;
        game.public.players[0].supply.reed = 0;
        game.public.players[0].supply.food = 0;

        let action = d013_action();
        assert!(game.legal_anytime_actions(0).contains(&action));
        assert!(game.validate_free(0, &action).is_ok());

        game.apply_free(0, action.clone())
            .expect("3-room clay->stone renovation via D013 requires 0 reed");
        let p = &game.public.players[0];
        assert_eq!(p.house, House::Stone);
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.food, 0);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, action).is_err(), "already Stone");
        game.validate().expect("valid game state after clay->stone");

        // 4-room clay house with 0 reed and 0 food: 4 stone suffices.
        let mut clay4 = game_with_d013(House::Clay, 4);
        clay4.public.players[0].supply.stone = 4;
        clay4.public.players[0].supply.reed = 0;
        clay4.public.players[0].supply.food = 0;
        clay4
            .apply_free(0, d013_action())
            .expect("4-room clay->stone costs 4 stone and 0 reed");
        assert_eq!(clay4.public.players[0].house, House::Stone);
        assert_eq!(clay4.public.players[0].supply.stone, 0);
    }

    #[test]
    fn d013_rejects_insufficient_cost_atomically() {
        // 3-room wood house missing stone, reed, or food must not spend anything.
        for (stone, reed, food) in [(2, 3, 3), (3, 2, 3), (3, 3, 2)] {
            let mut game = game_with_d013(House::Wood, 3);
            game.public.players[0].supply.stone = stone;
            game.public.players[0].supply.reed = reed;
            game.public.players[0].supply.food = food;

            assert!(!game.legal_anytime_actions(0).contains(&d013_action()));
            assert!(game.apply_free(0, d013_action()).is_err());
            let p = &game.public.players[0];
            assert_eq!(p.house, House::Wood);
            assert_eq!(p.supply.stone, stone);
            assert_eq!(p.supply.reed, reed);
            assert_eq!(p.supply.food, food);
        }

        // 3-room clay house missing stone (even with spare reed/food) must not spend anything.
        let mut clay_short = game_with_d013(House::Clay, 3);
        clay_short.public.players[0].supply.stone = 2;
        clay_short.public.players[0].supply.reed = 3;
        clay_short.public.players[0].supply.food = 3;
        assert!(!clay_short.legal_anytime_actions(0).contains(&d013_action()));
        assert!(clay_short.apply_free(0, d013_action()).is_err());
        let p = &clay_short.public.players[0];
        assert_eq!(p.house, House::Clay);
        assert_eq!(p.supply.stone, 2);
        assert_eq!(p.supply.reed, 3);
        assert_eq!(p.supply.food, 3);
    }

    #[test]
    fn d013_rejects_a_forged_payload_atomically_and_renovates_without_a_worker() {
        // Transplanted from PR #3141 `workerless_building_and_renovation_...`
        // (`src/cards/anytime_tests.rs`): the registry projection must carry
        // the printed definition unchanged, a forged `Quantity(0)` payload
        // must be rejected without changing state, and the genuine `Simple`
        // payload must renovate workerlessly (clay house, 2 rooms, 2 stone).
        let definition = card_definition();
        let projected = crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .expect("D013 in the default registry")
            .to_card_definition_for_players(2);
        assert_eq!(projected.id, definition.id);
        assert_eq!(projected.kind, definition.kind);
        assert_eq!(projected.cost, definition.cost);
        assert_eq!(projected.points, definition.points);
        assert_eq!(projected.effects, definition.effects);
        assert_eq!(projected.post_play, definition.post_play);

        let mut game = game_with_d013(House::Clay, 2);
        assert!(game.legal_anytime_actions(0).is_empty());
        game.public.players[0].supply.stone = 2;

        let action = d013_action();
        assert!(game.legal_anytime_actions(0).contains(&action));

        let mut forged = action.clone();
        if let FreeAction::CardAnytime { payload, .. } = &mut forged {
            *payload = AnytimePayload::Quantity(0);
        }
        let hash_before = game.state_hash();
        assert!(game.apply_free(0, forged).is_err());
        assert_eq!(game.state_hash(), hash_before);
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(game.public.players[0].supply.stone, 2);

        game.apply_free(0, action.clone())
            .expect("D013 clay->stone with the Simple payload");
        assert_eq!(game.public.players[0].house, House::Stone);
        assert_eq!(game.public.players[0].supply.stone, 0);
        assert_eq!(game.public.workers_placed[0], 0);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, action).is_err(), "already Stone");
        game.validate()
            .expect("valid game state after forged-payload rejection");
    }

    // ---------------- turn windows & boundary guards ----------------

    #[test]
    fn d013_works_in_both_own_turn_before_work_and_after_work_windows() {
        // OwnTurnAfterWork: wood -> stone.
        let mut wood_after = game_with_d013(House::Wood, 3);
        wood_after.public.players[0].supply.stone = 3;
        wood_after.public.players[0].supply.reed = 3;
        wood_after.public.players[0].supply.food = 3;
        wood_after.public.work_quota[0] = 2;
        wood_after.commit_worker_placement(0, Space::DayLaborer);
        wood_after
            .public
            .round_placement_history
            .retained_work_turn_for = Some(0);
        assert_eq!(
            wood_after.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        assert!(wood_after.legal_anytime_actions(0).contains(&d013_action()));
        wood_after
            .apply_free(0, d013_action())
            .expect("D013 wood->stone in OwnTurnAfterWork");
        assert_eq!(wood_after.public.players[0].house, House::Stone);
        assert_eq!(wood_after.public.players[0].supply.stone, 0);
        assert_eq!(wood_after.public.players[0].supply.reed, 0);
        assert_eq!(wood_after.public.players[0].supply.food, 0);
        wood_after
            .validate()
            .expect("valid state after OwnTurnAfterWork wood->stone");

        // OwnTurnAfterWork: clay -> stone with 0 reed.
        let mut clay_after = game_with_d013(House::Clay, 3);
        clay_after.public.players[0].supply.stone = 3;
        clay_after.public.work_quota[0] = 2;
        clay_after.commit_worker_placement(0, Space::DayLaborer);
        clay_after
            .public
            .round_placement_history
            .retained_work_turn_for = Some(0);
        assert_eq!(
            clay_after.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );
        assert!(clay_after.legal_anytime_actions(0).contains(&d013_action()));
        clay_after
            .apply_free(0, d013_action())
            .expect("D013 clay->stone in OwnTurnAfterWork");
        assert_eq!(clay_after.public.players[0].house, House::Stone);
        assert_eq!(clay_after.public.players[0].supply.stone, 0);
        clay_after
            .validate()
            .expect("valid state after OwnTurnAfterWork clay->stone");
    }

    #[test]
    fn d013_is_rejected_outside_own_turn_during_pending_and_when_renovation_forbidden() {
        // Another player's turn: V10 own-turn window is closed.
        let mut other_turn = game_with_d013(House::Wood, 3);
        other_turn.public.players[0].supply.stone = 3;
        other_turn.public.players[0].supply.reed = 3;
        other_turn.public.players[0].supply.food = 3;
        other_turn.public.active_player = 1;
        assert_eq!(other_turn.current_action_window(0), ActionWindow::Closed);
        assert!(other_turn.legal_anytime_actions(0).is_empty());
        assert!(other_turn.apply_free(0, d013_action()).is_err());
        assert_eq!(other_turn.public.players[0].house, House::Wood);
        assert_eq!(other_turn.public.players[0].supply.stone, 3);

        // Pending decision open: window is closed.
        let mut pending_game = game_with_d013(House::Clay, 3);
        pending_game.public.players[0].supply.stone = 3;
        pending_game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::Custom {
                source_card: "TEST".into(),
                payload: serde_json::Value::Null,
            },
            pending_game.state_hash(),
            serde_json::Value::Null,
        ));
        assert_eq!(pending_game.current_action_window(0), ActionWindow::Closed);
        assert!(pending_game.legal_anytime_actions(0).is_empty());
        assert!(pending_game.apply_free(0, d013_action()).is_err());
        assert_eq!(pending_game.public.players[0].house, House::Clay);
        assert_eq!(pending_game.public.players[0].supply.stone, 3);

        // Renovation forbidden by a card: blocked even when affordable on own turn.
        let mut forbidden = game_with_d013(House::Wood, 3);
        forbidden.public.players[0].supply.stone = 3;
        forbidden.public.players[0].supply.reed = 3;
        forbidden.public.players[0].supply.food = 3;
        forbidden.public.players[0].renovation_forbidden = true;
        assert!(!forbidden.legal_anytime_actions(0).contains(&d013_action()));
        assert!(forbidden.apply_free(0, d013_action()).is_err());
        assert_eq!(forbidden.public.players[0].house, House::Wood);
        assert_eq!(forbidden.public.players[0].supply.stone, 3);
        assert_eq!(forbidden.public.players[0].supply.reed, 3);
        assert_eq!(forbidden.public.players[0].supply.food, 3);
    }

    // ---------------- downstream renovation events ----------------

    #[test]
    fn d013_fires_downstream_renovation_events() {
        // Seat 1 owns D077 再生レンガ (gain 1 clay per room whenever any player
        // renovates to a stone house). Seat 0 renovates a 3-room wood house to
        // stone using D013, and seat 1 must receive 3 clay.
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let d077 = verified_band_d_cards()
            .into_iter()
            .find(|card| card.id == "D077")
            .expect("D077 in band D");
        set.definitions.push(d077);
        let config = Config {
            players: 2,
            seed: 1377,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "D013" && id != "D077");
        }
        game.cards
            .undealt
            .retain(|id| id != "D013" && id != "D077");
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("D013".to_owned());
        game.public.players[1].played_cards.push("D077".to_owned());
        game.public.players[0].house = House::Wood;
        set_room_count(&mut game.public.players[0], 3);
        game.public.players[0].supply.stone = 3;
        game.public.players[0].supply.reed = 3;
        game.public.players[0].supply.food = 3;
        game.public.players[1].supply.clay = 0;

        game.apply_free(0, d013_action())
            .expect("D013 renovation fires downstream renovation triggers");
        assert_eq!(game.public.players[0].house, House::Stone);
        assert_eq!(game.public.players[1].supply.clay, 3);
        game.validate()
            .expect("valid game state after downstream renovation trigger");
    }
}
