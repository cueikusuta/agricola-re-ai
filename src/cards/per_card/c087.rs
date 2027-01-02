// C087 左官屋 (Mason) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};

/// Returns the CardDefinition for C087 左官屋 (Mason).
///
/// Occupation, no cost, no prerequisites, and 0 printed points. On play, one
/// stone room is placed on this card. Once the owner lives in a stone house
/// with at least four rooms, that stored stone room may be built at any time,
/// once per game and without paying building resources, on an orthogonally
/// adjacent unused farmyard space. The engine represents the one stored room
/// with the once-per-game anytime frequency and the generic
/// `BuildRoomWithoutPerson` action installed in `src/engine/anytime.rs`.
///
/// Sources: `data/bga-card-specs/C087.json` (printed cost, points, timing,
/// and room conditions), cross-checked against Compendium v4.1 p.33, the
/// Agricola BGA wiki, BGA bug #111642, and the Lookout 2016 rules for
/// orthogonal room adjacency.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C087".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::OncePerGame,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::BuildRoomWithoutPerson {
                minimum_rooms: 4,
                stone_only: true,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_basic_card_set,
        CardSet,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{Config, Game, House, Player, Space, Tile};

    const CARD: &str = "C087";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C087.json"
    ));
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));

    fn room_action(site: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::FarmCells(vec![site]),
        }
    }

    /// `Player::new` starts with connected rooms on cells 0 and 5. Adding
    /// cells 1, 6, then 2 gives 3, 4, and 5 connected rooms respectively.
    fn set_room_count(player: &mut Player, rooms: usize) {
        match rooms {
            2 => {}
            3 => player.farm[1].tile = Tile::Room,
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

    fn game_with_c087(house: House, rooms: usize) -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 87,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        let player = &mut game.public.players[0];
        player.played_cards.push(CARD.to_owned());
        player.house = house;
        set_room_count(player, rooms);
        for player in &mut game.public.players {
            player.supply.wood = 0;
            player.supply.clay = 0;
            player.supply.reed = 0;
            player.supply.stone = 0;
            player.supply.grain = 0;
            player.supply.vegetable = 0;
            player.supply.food = 0;
        }
        game
    }

    fn assert_supplies_unchanged(game: &Game) {
        let supply = &game.public.players[0].supply;
        assert_eq!(supply.wood, 2);
        assert_eq!(supply.clay, 3);
        assert_eq!(supply.reed, 4);
        assert_eq!(supply.stone, 5);
        assert_eq!(supply.grain, 6);
        assert_eq!(supply.vegetable, 7);
        assert_eq!(supply.food, 8);
    }

    fn give_supplies(game: &mut Game) {
        let supply = &mut game.public.players[0].supply;
        supply.wood = 2;
        supply.clay = 3;
        supply.reed = 4;
        supply.stone = 5;
        supply.grain = 6;
        supply.vegetable = 7;
        supply.food = 8;
    }

    fn assert_rejected(game: &mut Game, action: FreeAction) {
        let hash = game.state_hash();
        assert!(game.apply_free(0, action).is_err());
        assert_eq!(hash, game.state_hash());
    }

    #[test]
    fn c087_definition_matches_the_printed_spec_and_is_registered() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        match definition.effects.as_slice() {
            [CardEffect::Anytime(spec)] => {
                assert_eq!(spec.frequency, AnytimeFrequency::OncePerGame);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::BuildRoomWithoutPerson {
                        minimum_rooms: 4,
                        stone_only: true,
                    }
                );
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
            other => panic!("unexpected C087 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C087 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "左官屋");
        assert_eq!(spec["identity"]["name_en"], "Mason");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let test_case_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(
            test_case_ids,
            vec![
                "C087-normal",
                "C087-under-4-rooms-blocked",
                "C087-once-only"
            ]
        );

        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let preset = verified_basic_card_set(2).expect("two-player base set");
        assert!(preset.definition(CARD).is_none());
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("C087 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
        assert!(
            crate::registry::build_default_registry()
                .expect("default registry builds")
                .get_by_external(CARD)
                .is_some()
        );
    }

    #[test]
    fn c087_plays_for_no_cost_and_stays_in_the_played_area() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        assert!(can_play(&set, &definition, &player, 1, 0));

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("playing C087 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
    }

    #[test]
    fn c087_builds_the_stored_room_free_once_in_the_before_work_window() {
        let mut game = game_with_c087(House::Stone, 4);
        give_supplies(&mut game);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );

        let action = room_action(2);
        assert!(game.legal_anytime_actions(0).contains(&action));
        assert!(game.is_hard_commit(&action));

        // Wrong payloads and a second cell are rejected atomically.
        let mut forged = action.clone();
        if let FreeAction::CardAnytime { payload, .. } = &mut forged {
            *payload = AnytimePayload::Quantity(0);
        }
        assert_rejected(&mut game, forged);
        assert_rejected(
            &mut game,
            FreeAction::CardAnytime {
                card_id: CARD.to_owned(),
                effect_index: 0,
                payload: AnytimePayload::FarmCells(vec![2, 7]),
            },
        );

        game.apply_free(0, action.clone())
            .expect("C087 builds its stored stone room");
        let player = &game.public.players[0];
        assert_eq!(player.rooms(), 5);
        assert_eq!(player.farm[2].tile, Tile::Room);
        assert_supplies_unchanged(&game);
        assert_eq!(game.public.workers_placed[0], 0);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
        assert!(game.legal_anytime_actions(0).is_empty());
        game.validate().expect("valid game state after C087");

        // C087-once-only: the stored room has been consumed.
        assert_rejected(&mut game, action);
        assert_eq!(game.public.players[0].rooms(), 5);
    }

    #[test]
    fn c087_builds_the_stored_room_in_the_after_work_window() {
        let mut game = game_with_c087(House::Stone, 4);
        give_supplies(&mut game);
        game.public.work_quota[0] = 2;
        game.commit_worker_placement(0, Space::DayLaborer);
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );

        let action = room_action(2);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("C087 builds after work on its owner's turn");
        assert_eq!(game.public.players[0].farm[2].tile, Tile::Room);
        assert_supplies_unchanged(&game);
        game.validate().expect("valid game state after C087");
    }

    #[test]
    fn c087_is_blocked_below_four_rooms_without_a_stone_house_or_on_an_illegal_site() {
        // C087-under-4-rooms-blocked.
        let mut under_four = game_with_c087(House::Stone, 3);
        give_supplies(&mut under_four);
        assert!(under_four.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut under_four, room_action(2));
        assert_eq!(under_four.public.players[0].rooms(), 3);
        assert_supplies_unchanged(&under_four);

        // Four rooms are not enough when the house is not stone.
        let mut clay_house = game_with_c087(House::Clay, 4);
        give_supplies(&mut clay_house);
        assert!(clay_house.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut clay_house, room_action(2));
        assert_eq!(clay_house.public.players[0].rooms(), 4);
        assert_supplies_unchanged(&clay_house);

        // The site must be unused and orthogonally adjacent to a room.
        let mut illegal_site = game_with_c087(House::Stone, 4);
        give_supplies(&mut illegal_site);
        assert!(!illegal_site.legal_anytime_actions(0).contains(&room_action(4)));
        assert_rejected(&mut illegal_site, room_action(4));
        assert_eq!(illegal_site.public.players[0].rooms(), 4);
        assert_supplies_unchanged(&illegal_site);

        // Another player's turn is outside both declared windows.
        let mut other_turn = game_with_c087(House::Stone, 4);
        other_turn.public.active_player = 1;
        assert_eq!(other_turn.current_action_window(0), ActionWindow::Closed);
        assert!(other_turn.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut other_turn, room_action(2));
    }

    /// Regression for Issue #3343 (C087 左官屋 activation-condition verification).
    ///
    /// The authoritative ledger `card_text` reads:
    ///   「このカードの上に石の部屋1を置く。石の家4部屋以上になり次第、
    ///     いつでも資材を支払うことなくその部屋を建築できる。」
    /// i.e. the stored stone room may be built at any time, without paying
    /// building resources, *once the owner has a stone house with at least four
    /// rooms*. This test pins the definition and the engine gate directly to that
    /// activation condition so a future change to either side cannot silently
    /// drift from the printed text.
    #[test]
    fn c087_activation_condition_matches_the_ledger_card_text() {
        // Locate the C087 row in the authoritative ledger and read its card_text.
        let ledger_row = LEDGER
            .lines()
            .find(|line| line.starts_with("C087,"))
            .expect("C087 row must exist in data/bga-card-base-ledger.csv");
        let cols: Vec<&str> = ledger_row.split(',').collect();
        assert_eq!(cols[0], CARD);
        assert_eq!(cols[3], "左官屋");
        assert_eq!(cols[4], "Mason");
        // card_text is column 32 (no embedded commas on this row); the later
        // columns are per-card test execution statuses.
        let card_text = cols[32];
        assert!(
            card_text.contains("石の家4部屋以上"),
            "ledger card_text must state the activation condition 石の家4部屋以上, got: {card_text}"
        );
        assert!(
            card_text.contains("資材を支払うことなく"),
            "ledger card_text must state the no-cost build, got: {card_text}"
        );

        // The definition encodes exactly that activation condition:
        // stone_only == true (石の家) and minimum_rooms == 4 (4部屋以上),
        // usable at any time (before/after work) and free of building resources.
        let definition = card_definition();
        match definition.effects.as_slice() {
            [CardEffect::Anytime(spec)] => {
                match spec.action {
                    AnytimeActionKind::BuildRoomWithoutPerson {
                        minimum_rooms,
                        stone_only,
                    } => {
                        assert!(
                            stone_only,
                            "activation requires a stone house (石の家) per ledger card_text"
                        );
                        assert_eq!(
                            minimum_rooms, 4,
                            "activation requires at least four rooms (4部屋以上) per ledger card_text"
                        );
                    }
                    ref other => panic!("unexpected C087 action: {other:?}"),
                }
                assert_eq!(spec.frequency, AnytimeFrequency::OncePerGame);
            }
            other => panic!("unexpected C087 effects: {other:?}"),
        }

        // Boundary behaviour of the engine gate, pinned to the ledger wording:
        // (a) stone house with exactly four rooms → activation condition met.
        let mut activated = game_with_c087(House::Stone, 4);
        give_supplies(&mut activated);
        assert!(activated.legal_anytime_actions(0).contains(&room_action(2)));
        // (b) stone house with five rooms → still met (4部屋以上 is a lower bound).
        let mut above = game_with_c087(House::Stone, 5);
        give_supplies(&mut above);
        assert!(above.legal_anytime_actions(0).contains(&room_action(3)));
        // (c) stone house with only three rooms → below 4部屋以上, blocked.
        let mut below_rooms = game_with_c087(House::Stone, 3);
        give_supplies(&mut below_rooms);
        assert!(below_rooms.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut below_rooms, room_action(2));
        // (d) four rooms but a clay house → not 石の家, blocked.
        let mut not_stone = game_with_c087(House::Clay, 4);
        give_supplies(&mut not_stone);
        assert!(not_stone.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut not_stone, room_action(2));
    }
}
