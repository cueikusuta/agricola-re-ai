// D087 建築士 (Master Builder) - per-card definition (Issue #3122).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authoritative text: data/bga-card-base-ledger.csv `card_text` (row D087,
// the operating authority for this task):
// 「あなたの家が5部屋以上になり次第、ゲーム中1回いつでも無料で1部屋建設してもよい。」
// ("As soon as your house has 5 or more rooms, once per game you may build
// one room for free at any time.")
//
// Card data: occupation, no cost (`play.cost: []`, ledger `cost` none), no
// prerequisite (`play.prerequisites: []`), 0 printed points, and
// `post_play.destination: played_area` (the D deck does not pass left).
// Eligible at 2/3/4 players (ledger `eligible_*` = yes, spec
// `bga.eligibility`).
//
// Effect mapping (no new vocabulary; the engine already carries V10 + V05 for
// C087 左官屋, the closest precedent):
// - `CardEffect::Anytime` wraps a V10 free action: the printed "いつでも" is
//   declared on the owner's own turn (before and after work), exactly the
//   window set C087 and D013 declare. Other players' turns and the harvest
//   sub-windows stay with the shared V10 boundary wiring (Issue #2636), not
//   with this card.
// - `frequency: OncePerGame` + `commit_boundary: HardCommitImmediate` models
//   ゲーム中1回 and its undo boundary; the engine records the use in
//   `PublicState::card_uses_game`.
// - `AnytimeActionKind::BuildRoomWithoutPerson { minimum_rooms: 5,
//   stone_only: false }` is the existing V02/V05 vocabulary: the action is
//   legal only once `Player::rooms() >= 5`, accepts any house material
//   (`stone_only: false`, so a wood or clay house may use it), and
//   `Game::execute_free` (src/engine/anytime.rs) sets one `Tile::Room` on an
//   orthogonally adjacent unused farmyard cell without charging wood, clay or
//   reed and without placing a person.
// - Because no worker is placed and no action space is used, the build is not
//   a Build Rooms action: Build-Rooms-linked triggers stay silent (BGA bug
//   #77890, developer titanxxh, fixed 2023-12-21), which is what the printed
//   "無料で1部屋建設" requires.
//
// Sources (own words, as required by AGENTS.md item 3):
// - `data/bga-card-specs/D087.json` (card data, semantics notes) and
//   `data/bga-card-tests/D087.json` (five-case contract).
// - `docs/rule-decisions.md` 2026-12-14 Lane-C C2-3, section 4 (semantics
//   fixed: >= 5 rooms, once per game, free room of the current house
//   material, orthogonal adjacency, not a Build Rooms action).
// - Unofficial Compendium v4.1 cross-check recorded in the spec references,
//   the Agricola BGA wiki card page (`?p=2834`) and BGA bug #77890 recorded in
//   the spec `bga.references`.
// The spec `review.status` deliberately stays `needs_resolution`: the printed
// "anytime" scope beyond the owner's own turn is still shared V10 work, so
// this file claims an implementation, not an official re-verification.
//
// Spec: data/bga-card-specs/D087.json. Registration: build.rs collects
// src/cards/per_card/*.rs into `all_per_card_definitions()`, which
// `verified_band_a_cards` chains, so D087 joins the default registry pool
// without touching any band file.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};

/// Returns the CardDefinition for D087 建築士 (Master Builder).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D087".to_owned(),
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
                minimum_rooms: 5,
                stone_only: false,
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

    const CARD: &str = "D087";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D087.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D087.json"
    ));

    fn room_action(site: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::FarmCells(vec![site]),
        }
    }

    /// `Player::new` starts with connected rooms on cells 0 and 5. Adding 1,
    /// 6, 2 then 7 extends that chain, so 2..=6 connected rooms are reachable
    /// without paying anything.
    fn set_room_count(player: &mut Player, rooms: usize) {
        assert!(
            (2..=6).contains(&rooms),
            "unsupported test room count {rooms}"
        );
        for &cell in [1, 6, 2, 7].iter().take(rooms - 2) {
            player.farm[cell].tile = Tile::Room;
        }
        assert_eq!(player.rooms(), rooms);
    }

    fn game_with_d087(house: House, rooms: usize) -> Game {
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

    fn assert_rejected(game: &mut Game, action: FreeAction) {
        let hash = game.state_hash();
        assert!(game.apply_free(0, action).is_err());
        assert_eq!(hash, game.state_hash());
    }

    #[test]
    fn d087_definition_matches_the_printed_spec_and_is_registered() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no printed cost");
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
                        minimum_rooms: 5,
                        stone_only: false,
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
            other => panic!("unexpected D087 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D087 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "建築士");
        assert_eq!(spec["identity"]["name_en"], "Master Builder");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "anytime");
        assert_eq!(effect["frequency"], "once_per_game");
        assert_eq!(effect["conditions"][0]["predicate"], "room_count");
        assert_eq!(effect["conditions"][0]["params"]["min"], 5);
        assert_eq!(effect["steps"][0]["operation"], "build_room");
        assert_eq!(effect["steps"][0]["params"]["free"], true);
        assert_eq!(
            effect["steps"][0]["params"]["counts_as_build_rooms_action"],
            false
        );

        let spec_cases: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(
            spec_cases,
            vec![
                "D087-4-rooms-no-action",
                "D087-5-rooms-grant-free-room",
                "D087-6-rooms-grant-free-room",
                "D087-used-once-no-second-use",
                "D087-not-a-build-rooms-action",
            ]
        );
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D087 test contract JSON");
        let contract_cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(contract_cases, spec_cases, "spec and contract agree on cases");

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
                .unwrap_or_else(|| panic!("D087 must join the {players}-player pool"));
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
    fn d087_plays_for_no_cost_and_stays_in_the_played_area() {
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
        .expect("playing D087 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0);
    }

    #[test]
    fn d087_builds_one_free_room_from_five_rooms_once_per_game() {
        // D087-5-rooms-grant-free-room.
        let mut game = game_with_d087(House::Wood, 5);
        give_supplies(&mut game);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );

        let action = room_action(3);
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
                payload: AnytimePayload::FarmCells(vec![3, 8]),
            },
        );

        game.apply_free(0, action.clone())
            .expect("D087 builds a free room");
        let player = &game.public.players[0];
        assert_eq!(player.rooms(), 6, "D087-5-rooms -> 6 rooms");
        assert_eq!(player.farm[3].tile, Tile::Room);
        assert_eq!(player.house, House::Wood, "the house is not renovated");
        assert_supplies_unchanged(&game);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
        assert!(game.legal_anytime_actions(0).is_empty());
        game.validate().expect("valid game state after D087");

        // D087-used-once-no-second-use: the once-per-game use is spent.
        assert_rejected(&mut game, room_action(8));
        assert_eq!(game.public.players[0].rooms(), 6);
    }

    #[test]
    fn d087_still_builds_from_six_rooms_in_a_clay_house() {
        // D087-6-rooms-grant-free-room: "5 or more" rooms, any house material.
        let mut game = game_with_d087(House::Clay, 6);
        give_supplies(&mut game);

        let action = room_action(3);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("six rooms still satisfy the condition");
        assert_eq!(game.public.players[0].rooms(), 7);
        assert_supplies_unchanged(&game);
        assert_eq!(game.public.players[0].house, House::Clay);
        game.validate().expect("valid game state after the clay-house use");
    }

    #[test]
    fn d087_is_blocked_below_five_rooms_or_on_an_illegal_site() {
        // D087-4-rooms-no-action.
        let mut under_five = game_with_d087(House::Wood, 4);
        give_supplies(&mut under_five);
        assert!(under_five.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut under_five, room_action(2));
        assert_eq!(under_five.public.players[0].rooms(), 4);
        assert_supplies_unchanged(&under_five);

        // The site must be unused and orthogonally adjacent to an existing
        // room: cell 4 borders only the empty cells 3 and 9 on this board.
        let mut illegal_site = game_with_d087(House::Wood, 5);
        give_supplies(&mut illegal_site);
        assert!(!illegal_site
            .legal_anytime_actions(0)
            .contains(&room_action(4)));
        assert_rejected(&mut illegal_site, room_action(4));
        assert_eq!(illegal_site.public.players[0].rooms(), 5);
        assert_supplies_unchanged(&illegal_site);

        // Another player's turn is outside both declared windows.
        let mut other_turn = game_with_d087(House::Wood, 5);
        other_turn.public.active_player = 1;
        assert_eq!(other_turn.current_action_window(0), ActionWindow::Closed);
        assert!(other_turn.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut other_turn, room_action(3));
    }

    #[test]
    fn d087_builds_in_the_after_work_window() {
        let mut game = game_with_d087(House::Wood, 5);
        give_supplies(&mut game);
        game.public.work_quota[0] = 2;
        game.commit_worker_placement(0, Space::DayLaborer);
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );

        let action = room_action(3);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("D087 builds after work on its owner's turn");
        assert_eq!(game.public.players[0].farm[3].tile, Tile::Room);
        assert_supplies_unchanged(&game);
        game.validate().expect("valid game state after D087");
    }

    #[test]
    fn d087_free_build_is_not_a_build_rooms_action() {
        // D087-not-a-build-rooms-action (BGA bug #77890): no worker is placed,
        // no action space is used and the turn keeps its window, so cards that
        // key off taking a Build Rooms action cannot fire.
        let mut game = game_with_d087(House::Wood, 5);
        give_supplies(&mut game);
        let used_before = game.public.used.clone();
        let quotas_before = game.public.work_quota.clone();

        game.apply_free(0, room_action(3))
            .expect("D087 builds without taking the Build Rooms action");

        assert_eq!(game.public.used, used_before, "no action space was used");
        assert_eq!(game.public.workers_placed[0], 0, "no person was placed");
        assert_eq!(game.public.work_quota, quotas_before);
        assert_eq!(game.free_actions_this_turn, 1);
        assert!(game.pending.is_none(), "no follow-up decision was opened");
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork,
            "the owner's turn has not been consumed"
        );
        assert_eq!(game.public.players[0].rooms(), 6);
        assert_supplies_unchanged(&game);
        assert_eq!(
            game.public.card_uses_game.get(CARD),
            Some(&1),
            "the card records its own once-per-game use instead of a card use of another card"
        );
        game.validate().expect("valid game state after D087");
    }
}
