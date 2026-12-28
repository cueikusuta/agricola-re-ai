// D087 建築士 (Master Builder) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv `card_text`, the authoritative
// source named by the Issue): 「あなたの家が5部屋以上になり次第、ゲーム中1回
// いつでも無料で1部屋建設してもよい。」 Once the owner's house has at least
// five rooms, at any time during the game, once per game, the owner may add
// one room at no cost. The room takes the player's current house material and
// must sit on an orthogonally adjacent unused farmyard space. Per the BGA
// bug #77890 developer fix recorded in the card spec, adding the room through
// this occupation is NOT taking a Build Rooms action, so cards and decisions
// that require taking a Build Rooms action are never triggered.
//
// Engine vocabulary: the effect is the V10 `CardEffect::Anytime` free action
// already installed for C087 左官屋, `AnytimeActionKind::BuildRoomWithoutPerson`,
// with `minimum_rooms: 5` and `stone_only: false`. The shared anytime dispatch
// in `src/engine/anytime.rs` already (a) gates on the owner's room count, (b)
// restricts the build site to an unused cell orthogonally adjacent to a room
// (`room_build_site_available`), (c) adds the room without paying any building
// resources, and (d) never emits a `WorkerPlaced` event nor creates a
// `PendingKind::BuildRooms` decision, which is exactly the "not a Build Rooms
// action" clause. `AnytimeFrequency::OncePerGame` enforces the single use and
// `CommitBoundary::HardCommitImmediate` matches the irreversible farm mutation
// of the C087 shape. The new room is a plain `Tile::Room`, so it takes the
// player's current house material by construction; `stone_only: false` keeps
// every house material eligible, which the wood/clay tests below cover.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(), and `CardEffect::Anytime` is not part of
// `has_unwired_gameplay_effect`, so the definition joins the registered deal
// pools exactly once with no band or registry change. D087 was never listed in
// a band file, and this change adds none (band files are out of scope).
//
// Spec: data/bga-card-specs/D087.json; contract data/bga-card-tests/D087.json.
// The spec's `review.implementation_status` and the ledger column stay
// untouched (`not_started`) because the ledger CSV is out of this card's scope
// and the checker only rejects ledger/spec disagreement.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};

/// Returns the CardDefinition for D087 建築士 (Master Builder).
///
/// Occupation, no cost, no prerequisites, and 0 printed points. Once the
/// owner's house has at least five rooms, the owner may add one room of the
/// current house material at no cost at any time on the owner's turn, once per
/// game, on an orthogonally adjacent unused farmyard space. The build is not
/// taking a Build Rooms action (BGA bug #77890).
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
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_a_cards,
        verified_basic_card_set, CardSet,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{Config, Game, House, Player, Space, Tile};

    const CARD: &str = "D087";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D087.json"
    ));

    fn room_action(site: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::FarmCells(vec![site]),
        }
    }

    /// `Player::new` starts with connected rooms on cells 0 and 5. Adding
    /// cells 1, 6, 2, then 7 gives 3, 4, 5, and 6 connected rooms
    /// respectively; the farm is a 3x5 grid, so cell 7 neighbours rooms 2
    /// and 6 once both exist.
    fn set_room_count(player: &mut Player, rooms: usize) {
        match rooms {
            4 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
            }
            5 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
                player.farm[2].tile = Tile::Room;
            }
            6 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
                player.farm[2].tile = Tile::Room;
                player.farm[7].tile = Tile::Room;
            }
            other => panic!("unsupported test room count {other}"),
        }
        assert_eq!(player.rooms(), rooms);
    }

    /// Builds a two-player game whose card set carries D087 plus any extra
    /// definitions the caller wants in play (kept out of every hand and the
    /// undealt stack so only `played_cards` decides ownership).
    fn game_with_d087_and_extra(house: House, rooms: usize, extra: Vec<CardDefinition>) -> Game {
        let extra_ids: Vec<String> = extra.iter().map(|card| card.id.clone()).collect();
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        set.definitions.extend(extra);
        let config = Config {
            players: 2,
            seed: 87,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD && !extra_ids.contains(id));
        }
        game.cards
            .undealt
            .retain(|id| id != CARD && !extra_ids.contains(id));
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

    fn game_with_d087(house: House, rooms: usize) -> Game {
        game_with_d087_and_extra(house, rooms, vec![])
    }

    fn assert_supplies_unchanged(game: &Game) {
        let supply = &game.public.players[0].supply;
        assert_eq!(supply.wood, 0);
        assert_eq!(supply.clay, 0);
        assert_eq!(supply.reed, 0);
        assert_eq!(supply.stone, 0);
        assert_eq!(supply.grain, 0);
        assert_eq!(supply.vegetable, 0);
        assert_eq!(supply.food, 0);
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
        assert!(definition.cost.is_empty());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        match definition.effects.as_slice() {
            [CardEffect::Anytime(spec)] => {
                assert_eq!(spec.frequency, AnytimeFrequency::OncePerGame);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                // D087-not-a-build-rooms-action: the free room must not
                // trigger downstream Build Rooms decisions.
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
        // The printed effect the Issue names as authoritative: at least five
        // rooms, one room, free, once per game, anytime.
        assert_eq!(spec["effects"][0]["trigger"], "anytime");
        assert_eq!(spec["effects"][0]["frequency"], "once_per_game");
        assert_eq!(
            spec["effects"][0]["conditions"][0]["predicate"],
            "room_count"
        );
        assert_eq!(spec["effects"][0]["conditions"][0]["params"]["min"], 5);
        assert_eq!(spec["effects"][0]["steps"][0]["operation"], "build_room");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 1);
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["free"], true);
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["counts_as_build_rooms_action"],
            false
        );
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        let test_case_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(
            test_case_ids,
            vec![
                "D087-4-rooms-no-action",
                "D087-5-rooms-grant-free-room",
                "D087-6-rooms-grant-free-room",
                "D087-used-once-no-second-use",
                "D087-not-a-build-rooms-action"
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
                .unwrap_or_else(|| panic!("D087 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
        assert!(crate::registry::build_default_registry()
            .expect("default registry builds")
            .get_by_external(CARD)
            .is_some());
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

    /// D087-5-rooms-grant-free-room + D087-used-once-no-second-use: a wooden
    /// five-room house grants exactly one free room in the before-work
    /// window, and the grant is consumed for the rest of the game.
    #[test]
    fn d087_grants_the_free_room_once_from_five_wood_rooms_in_the_before_work_window() {
        let mut game = game_with_d087(House::Wood, 5);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );

        let action = room_action(7);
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
                payload: AnytimePayload::FarmCells(vec![3, 7]),
            },
        );

        game.apply_free(0, action.clone())
            .expect("D087 builds its free room");
        let player = &game.public.players[0];
        assert_eq!(player.rooms(), 6);
        assert_eq!(player.farm[7].tile, Tile::Room);
        assert_eq!(player.house, House::Wood);
        assert_supplies_unchanged(&game);
        assert_eq!(game.public.workers_placed[0], 0);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
        assert!(game.legal_anytime_actions(0).is_empty());
        game.validate().expect("valid game state after D087");

        // D087-used-once-no-second-use: the once-per-game grant is spent.
        assert_rejected(&mut game, action);
        assert_eq!(game.public.players[0].rooms(), 6);
    }

    /// D087-6-rooms-grant-free-room: a clay six-room house still satisfies
    /// the condition in the after-work window; the new room takes the
    /// current house material.
    #[test]
    fn d087_grants_the_free_room_from_six_clay_rooms_in_the_after_work_window() {
        let mut game = game_with_d087(House::Clay, 6);
        game.public.work_quota[0] = 2;
        game.commit_worker_placement(0, Space::DayLaborer);
        game.public.round_placement_history.retained_work_turn_for = Some(0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnAfterWork
        );

        let action = room_action(8);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action)
            .expect("D087 builds after work on its owner's turn");
        let player = &game.public.players[0];
        assert_eq!(player.rooms(), 7);
        assert_eq!(player.farm[8].tile, Tile::Room);
        assert_eq!(player.house, House::Clay);
        assert_supplies_unchanged(&game);
        game.validate().expect("valid game state after D087");
    }

    /// D087-4-rooms-no-action plus site and turn guards: four rooms never
    /// grant the action, the site must be unused and orthogonally adjacent
    /// to a room, and another player's turn is outside both windows.
    #[test]
    fn d087_is_blocked_below_five_rooms_on_illegal_sites_or_off_turn() {
        // D087-4-rooms-no-action.
        let mut under_five = game_with_d087(House::Wood, 4);
        assert!(under_five.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut under_five, room_action(7));
        assert_eq!(under_five.public.players[0].rooms(), 4);
        assert_supplies_unchanged(&under_five);

        // The site must be unused and orthogonally adjacent to a room.
        let mut illegal_site = game_with_d087(House::Wood, 5);
        assert!(!illegal_site
            .legal_anytime_actions(0)
            .contains(&room_action(4)));
        assert_rejected(&mut illegal_site, room_action(4));
        assert_eq!(illegal_site.public.players[0].rooms(), 5);

        // Another player's turn is outside both declared windows.
        let mut other_turn = game_with_d087(House::Wood, 5);
        other_turn.public.active_player = 1;
        assert_eq!(other_turn.current_action_window(0), ActionWindow::Closed);
        assert!(other_turn.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut other_turn, room_action(7));
    }

    /// D087-not-a-build-rooms-action: the free room is not taking a Build
    /// Rooms action (BGA bug #77890). The anytime dispatch places no worker,
    /// creates no Build Rooms pending decision (A149-style
    /// `AfterWorkerSpaceBuildRooms` triggers fire only from `WorkerPlaced`
    /// events, which this path never emits), and pays no resources.
    #[test]
    fn d087_free_room_is_not_a_build_rooms_action() {
        // A149 旅立ちの一団 is the in-repo "on Build Rooms action" grant
        // card. Its real definition rides along in the card set with only
        // its 4-player prerequisite stripped, so the effect stays active in
        // this two-player fixture and the engine would see its trigger if a
        // real Build Rooms action were taken.
        let mut a149 = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A149")
            .expect("A149 definition");
        a149.effects
            .retain(|effect| !matches!(effect, CardEffect::Prerequisite { .. }));
        assert_eq!(a149.effects.len(), 1);
        let mut game = game_with_d087_and_extra(House::Wood, 5, vec![a149]);
        game.public.players[0].played_cards.push("A149".to_owned());
        assert!(game.pending.is_none());
        assert_eq!(game.public.workers_placed[0], 0);

        game.apply_free(0, room_action(7))
            .expect("D087 builds its free room");
        assert_eq!(game.public.players[0].rooms(), 6);
        // No Build Rooms action was taken: no worker was placed on the
        // 増築 (HouseRedevelopment) space, no Build Rooms decision is
        // pending, and no work turn was retained.
        assert_eq!(game.public.workers_placed[0], 0);
        assert!(game.pending.is_none());
        assert!(game
            .public
            .round_placement_history
            .retained_work_turn_for
            .is_none());
        assert_supplies_unchanged(&game);
        game.validate().expect("valid game state after D087");
    }

    /// Representative trigger regression for「あなたの家が5部屋以上になり次第」:
    /// the `minimum_rooms: 5` gate reads the owner's live room count, so D087
    /// grants nothing at four rooms (even on an otherwise legal build site)
    /// and opens immediately when a fifth room is added. The granted room is
    /// one free room of the current house material, once per game, including
    /// a stone house (`stone_only: false`).
    #[test]
    fn d087_trigger_follows_the_live_room_count_from_four_to_five() {
        let mut game = game_with_d087(House::Stone, 4);
        assert!(game.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut game, room_action(2));
        assert_eq!(game.public.players[0].rooms(), 4);
        assert_eq!(game.public.card_uses_game.get(CARD), None);

        // Crossing the threshold through ordinary play enables the anytime
        // grant on the live state; `card_text` does not require D087 to be
        // played only after the house already has five rooms.
        game.public.players[0].farm[2].tile = Tile::Room;
        assert_eq!(game.public.players[0].rooms(), 5);
        let action = room_action(7);
        assert!(game.legal_anytime_actions(0).contains(&action));

        game.apply_free(0, action.clone())
            .expect("D087 builds its free room once the fifth room exists");
        let player = &game.public.players[0];
        assert_eq!(player.rooms(), 6);
        assert_eq!(player.farm[7].tile, Tile::Room);
        assert_eq!(player.house, House::Stone);
        assert_supplies_unchanged(&game);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
        assert!(game.legal_anytime_actions(0).is_empty());
        assert_rejected(&mut game, action);
        game.validate().expect("valid game state after D087");
    }

    #[test]
    fn d087_real_saved_game_use_must_match_logged_replay() {
        use crate::engine::{Action, Detail};
        use Space::*;
        let mut set = card_set_for_game(2, true);
        // Use the current pool when available; otherwise add exactly the
        // canonical card definition as an explicitly supplemental test deal.
        if set.definition(CARD).is_none() {
            set.definitions.push(card_definition());
        }
        assert_eq!(set.definition(CARD), Some(&card_definition()));
        let mut hands = vec![vec![CARD.to_owned()], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|d| d.kind == kind && d.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let fixed = seat == 0 && kind == CardKind::Occupation;
                hand.extend(
                    pool.by_ref()
                        .take(if fixed { 6 } else { 7 })
                        .map(|d| d.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 87,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let take = |space| Action {
            space,
            detail: Detail::None,
        };
        game.apply(Action {
            space: Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        for space in [Fishing, Forest, ClayPit] {
            game.apply(take(space)).unwrap();
        }
        while game.public.players[0].supply.wood < 15
            || game.public.players[0].supply.reed < 6
        {
            assert!(game.public.round < 10);
            for space in [Forest, Fishing, ReedBank, ClayPit] {
                game.apply(take(space)).unwrap();
            }
        }
        assert_eq!(game.public.players[0].rooms(), 2);
        game.apply(Action {
            space: FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1, 6, 10],
                stables: vec![],
            },
        })
        .unwrap();
        game.apply(take(Fishing)).unwrap();
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.players[0].rooms(), 5);
        assert!(!game.public.card_uses_game.contains_key(CARD));
        let supply = game.public.players[0].supply.clone();
        let workers = game.public.workers_placed[0];
        let action = room_action(7);
        assert!(game.legal_anytime_actions(0).contains(&action));
        game.apply_free(0, action.clone()).unwrap();
        assert_eq!(game.public.players[0].rooms(), 6);
        assert_eq!(game.public.players[0].supply, supply);
        assert_eq!(game.public.workers_placed[0], workers);
        assert_eq!(game.public.card_uses_game.get(CARD), Some(&1));
        assert!(!game.legal_anytime_actions(0).contains(&room_action(8)));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
        let mut forged = game.clone();
        assert_eq!(forged.public.card_uses_game.remove(CARD), Some(1));
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved D087 game use"), "{error}");
    }
}
