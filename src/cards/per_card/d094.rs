// D094 恐妻家 (Henpecked Husband) - per-card definition (Issue #3451).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D094
// `card_text`):
//   2番目の人物で「部屋の建設」アクションを行うたび、アクションスペース
//   「集会所」以外にいる1番目の人物を家に戻す。
// ("Each time you take a Build Rooms action with the 2nd person placed this
// round, return the 1st person placed this round home, unless it is on the
// Meeting Place action space.")\n
//
// This matches the BGA wiki entry and the Agricola compendium wording
// ("return the first person you placed home, unless it is on the \"Meeting
// Place\" action space"), cross-checked against the ledger card_text. The
// earlier spec JSON draft said "from the Meeting Place", which was the
// opposite of the printed text and has been corrected in
// data/bga-card-specs/D094.json.
//
// Identity (ledger row + spec): occupation, no play cost, no prerequisite,
// 0 printed points, eligible in 2/3/4-player games, post_play = played_area.
//
// Effect: when the owner performs the Build Rooms action with their 2nd
// worker placed this round, the 1st worker placed this round is returned
// home (ReturnHomeSpacePolicy::VacateSpace — the space empties once nobody
// is left in it and may be used again the same round). Recall from
// MeetingPlace is forbidden (`worker_relocation::can_retrieve_worker_from`
// with `allow_meeting_place = false`), matching the printed
// 「集会所以外」 reading. At most one return per round per owner, tracked
// via `public.card_uses["D094:once_per_round:{player}"]` (cleared at round
// start). The engine dispatch lives inline in
// `src/engine/card_hooks.rs::apply_post_work_card_effects` (Commit mode
// only), exactly like D150, because the effect needs the just-placed
// worker's round-1 placement ordinal and the pre-placement worker counter.
// Registry proxy arms keep the generic scan inert.
//
// Sources:
// - data/bga-card-base-ledger.csv row D094 (authoritative card_text).
// - data/bga-card-specs/D094.json and data/bga-card-tests/D094.json
//   (corrected to the ledger/BGA interpretation).
// - agricola.cloudfree.jp/?p=2827 and /cardlist_en/ (third-party, checked
//   2026-11-20).
// - reedstonefood.com/agricola/compendium (unofficial, checked 2026-12-26;
//  used only to cross-check the printed wording, not to decide it).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D094 恐妻家 (Henpecked Husband).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D094".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::ReturnFirstPersonOnSecondBuildRoom],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, CardEffect,
        CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    const CARD: &str = "D094";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D094.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D094.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d094_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the card has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::ReturnFirstPersonOnSecondBuildRoom]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D094 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "恐妻家");
        assert_eq!(spec["identity"]["name_en"], "Henpecked Husband");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(
                spec["bga"]["eligibility"][players], "yes",
                "the card is eligible for {players} players"
            );
        }
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_room_construction");
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "none");
        assert_eq!(
            effect["steps"][0]["params"]["action"],
            "return_first_person_unless_meeting_place",
            "the ledger card_text returns the 1st person at spaces other than Meeting Place"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D094 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec![
                "D094-second-person-build-room-returns-first",
                "D094-second-person-build-room-first-at-meeting-place-no-effect",
                "D094-first-person-build-room-no-effect",
                "D094-third-person-build-room-no-effect",
                "D094-second-person-build-stable-only-no-effect",
            ]
        );
    }

    #[test]
    fn d094_effect_meta_is_registered() {
        let meta = effect_meta(&card_definition().effects[0]);
        assert_eq!(meta.phase, TriggerPhase::After);
        assert_eq!(meta.tag, "return_first_person_on_second_build_room");
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d094_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D094 exactly once"
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D094 in the per-card collector"),
            card_definition(),
            "the collector keeps the printed definition"
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D094 in default registry");
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        // Eligible in 2, 3 and 4 player games (ledger eligible_2/3/4 = yes).
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            assert!(
                set.definition(CARD).is_some(),
                "D094 must join the {players}-player game card set"
            );
        }
    }

    // ---------------- real-engine behaviour ----------------

    fn cap_key() -> String {
        "D094:once_per_round:0".to_owned()
    }

    /// Two-player game with D094 in seat 0's played area. The deal keeps its
    /// untouched composition: D094 is removed from the dealt hands/undealt
    /// piles first so the seed's deal stays deterministic. Seat 0 is given
    /// ample building resources so a Build Rooms placement can commit.
    fn setup() -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 94,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("valid card-enabled game");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.start_player = 0;
        game.public.active_player = 0;
        assert_eq!(game.public.round, 1, "with_cards already opened round 1");
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        owner.supply.wood = 20;
        owner.supply.clay = 20;
        owner.supply.reed = 20;
        owner.supply.stone = 20;
        owner.supply.food = 20;
        game
    }

    fn place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|error| panic!("placing on {space:?} must succeed: {error}"));
    }

    /// Seat 0's 1st placement this round: Forest. The turn rotates to seat 1.
    fn place_first_on_forest(game: &mut Game) {
        assert_eq!(game.public.active_player, 0);
        assert!(
            game.available_spaces().contains(&Space::Forest),
            "Forest must be available for the first placement"
        );
        place(game, Space::Forest);
        assert_eq!(game.public.active_player, 1, "turn rotates after each placement");
    }

    /// Seat 0's 2nd placement this round: Build Rooms, building 1 wood room.
    fn place_second_on_build_room(game: &mut Game) {
        game.public.active_player = 0;
        let cell = game
            .detail_hints(Space::FarmExpansion)
            .room_cells
            .first()
            .copied()
            .expect("a Build Rooms room site must be available");
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![cell],
                stables: vec![],
            },
        })
        .unwrap_or_else(|error| panic!("the 2nd placement (build room) must succeed: {error}"));
    }

    /// Seat 0's 2nd placement this round: the Farm Expansion space, but building
    /// ONLY a stable (no room). This is the "Build Stables" action, NOT the
    /// "Build Rooms" action, so it must NOT trigger the D094 recall.
    fn place_second_on_build_stable_only(game: &mut Game) {
        game.public.active_player = 0;
        let cell = game
            .detail_hints(Space::FarmExpansion)
            .stable_cells
            .first()
            .copied()
            .expect("a Build Rooms stable site must be available");
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![cell],
            },
        })
        .unwrap_or_else(|error| panic!("the 2nd placement (build stable only) must succeed: {error}"));
    }

    /// Contract case D094-second-person-build-room-returns-first: the 2nd
    /// worker placed on Build Rooms builds a room and returns the 1st worker
    /// home, leaving only the 2nd worker net placed and the 1st worker's
    /// previous space released for reuse.
    #[test]
    fn d094_second_worker_on_build_room_returns_the_first_worker() {
        let mut game = setup();
        place_first_on_forest(&mut game);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::Forest));

        place_second_on_build_room(&mut game);

        assert_eq!(
            game.public.players[0].rooms(),
            3,
            "the build room action must add a room"
        );
        assert_eq!(
            game.public.workers_placed[0],
            1,
            "the 1st worker returned home leaves the 2nd net placed"
        );
        assert!(
            !game.public.used.contains(&Space::Forest),
            "the returned worker's space must be released for reuse this round"
        );
        assert!(
            !game.public.used_by_player[0].contains(&Space::Forest),
            "the returned worker's per-player used set must be released"
        );
        assert!(
            game.public.card_uses.contains_key(&cap_key()),
            "the once-per-round cap must be recorded after the firing"
        );
        assert_eq!(game.public.round, 1, "the round continues: placement is not complete");
    }

    /// Contract case D094-first-person-build-room-no-effect: the FIRST worker
    /// placed on Build Rooms must not trigger the return — the effect fires
    /// only with the 2nd person.
    #[test]
    fn d094_first_worker_on_build_room_is_a_no_op() {
        let mut game = setup();
        place_second_on_build_room(&mut game);

        assert_eq!(
            game.public.players[0].rooms(),
            3,
            "the room must still be built"
        );
        assert_eq!(
            game.public.workers_placed[0],
            1,
            "the 1st worker is not returned"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "no return effect fires for the 1st person"
        );
    }

    /// Contract case D094-third-person-build-room-no-effect: the 2nd worker
    /// placed on a non-Build-Rooms space must not trigger the return.
    #[test]
    fn d094_second_worker_on_other_space_is_a_no_op() {
        let mut game = setup();
        place_first_on_forest(&mut game);
        game.public.active_player = 0;
        let before_reed = game.public.players[0].supply.reed;
        place(&mut game, Space::ReedBank);

        assert_eq!(
            game.public.players[0].supply.reed,
            before_reed + 1,
            "the plain accumulation placement still pays the pile"
        );
        assert_eq!(
            game.public.workers_placed[0],
            2,
            "no worker is returned"
        );
        assert!(!game.public.card_uses.contains_key(&cap_key()));
    }

    /// Meeting-place recall (ledger 「集会所以外」): when the 1st worker
    /// placed this round is on MeetingPlace, the return is forbidden even
    /// when the 2nd worker performs Build Rooms — the room is built but the
    /// 1st worker stays on MeetingPlace and the cap is not recorded.
    #[test]
    fn d094_first_worker_on_meeting_place_is_not_returned() {
        let mut game = setup();
        let minor = game
            .cards
            .hands[0]
            .iter()
            .find(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|d| d.kind == CardKind::MinorImprovement)
            })
            .cloned()
            .expect("seat 0's hand must contain a minor improvement");
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: minor.clone(),
            },
        })
        .expect("the first placement (meeting place minor) must succeed");
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::MeetingPlace));

        place_second_on_build_room(&mut game);

        assert_eq!(
            game.public.players[0].rooms(),
            3,
            "the build room action must still add a room"
        );
        assert_eq!(
            game.public.workers_placed[0],
            2,
            "the Meeting-Placed 1st worker is NOT returned"
        );
        assert!(
            game.public.used.contains(&Space::MeetingPlace),
            "the Meeting-Place space is still used"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "the forbidden recall must not consume the round cap"
        );
    }

    /// P1 boundary (card-acceptance-policy.md §0/§2.4): building ONLY a stable
    /// on the Farm Expansion space with the 2nd worker must NOT trigger the
    /// recall. The printed text ("部屋の建設" = room construction) and the
    /// official wording ("use a 'Build Rooms' action") require an actual room;
    /// the Build Stables action is distinct from the Build Rooms action.
    #[test]
    fn d094_second_worker_builds_only_stable_is_a_no_op() {
        let mut game = setup();
        // 1st worker on Forest (a legal non-Meeting-Place space, so a buggy
        // broad trigger would wrongly return it).
        place_first_on_forest(&mut game);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(game.public.used.contains(&Space::Forest));

        place_second_on_build_stable_only(&mut game);

        assert_eq!(
            game.public.players[0].occupied_stables(),
            1,
            "the stable must still be built"
        );
        assert_eq!(
            game.public.workers_placed[0],
            2,
            "no worker is returned when only a stable is built"
        );
        assert!(
            game.public.used.contains(&Space::Forest),
            "the 1st worker stays on Forest (no recall)"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "building only a stable must not fire the recall"
        );
    }

    /// Contract case D094-third-person-build-room-no-effect: the 3rd worker
    /// placed this round (worker_ordinal == 3) builds a room but must NOT
    /// trigger the recall, which is gated to exactly the 2nd placement.
    #[test]
    fn d094_third_worker_on_build_room_is_a_no_op() {
        let mut game = setup();
        // Give seat 0 a third family member/worker so a 3rd placement is legal
        // this round (work_quota[0] <= family is a validated invariant).
        game.public.players[0].family = 3;
        game.public.work_quota[0] = 3;
        place_first_on_forest(&mut game);
        game.public.active_player = 0;
        place(&mut game, Space::ReedBank);
        assert_eq!(game.public.workers_placed[0], 2);

        place_second_on_build_room(&mut game);

        assert_eq!(
            game.public.players[0].rooms(),
            3,
            "the room must still be built"
        );
        assert_eq!(
            game.public.workers_placed[0],
            3,
            "the 3rd worker is not returned (effect is gated to the 2nd)"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "no return effect fires for the 3rd person"
        );
    }

    /// The recalled 1st worker becomes available for exactly one re-placement
    /// this round, the printed room cost is charged once (no double
    /// consumption), and the work phase is not prematurely ended.
    #[test]
    fn d094_returned_worker_is_replaced_once_without_double_cost() {
        let mut game = setup();
        place_first_on_forest(&mut game);
        let wood_before = game.public.players[0].supply.wood;
        let reed_before = game.public.players[0].supply.reed;
        place_second_on_build_room(&mut game);

        assert_eq!(
            wood_before - game.public.players[0].supply.wood,
            5,
            "one wood room charges 5 wood once"
        );
        assert_eq!(
            reed_before - game.public.players[0].supply.reed,
            2,
            "one wood room charges 2 reed once"
        );
        assert_eq!(game.public.players[0].rooms(), 3);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(!game.public.used.contains(&Space::Forest));
        assert!(game.public.card_uses.contains_key(&cap_key()));
        assert!(game.pending.is_none(), "no round-end decision is fabricated");

        // The released worker can be placed once more this round; the recall
        // itself must not fire a second time.
        let wood_after_room = game.public.players[0].supply.wood;
        let reed_after_room = game.public.players[0].supply.reed;
        game.public.active_player = 0;
        place(&mut game, Space::ReedBank);
        assert_eq!(
            game.public.workers_placed[0],
            2,
            "the returned worker is re-placed once"
        );
        assert_eq!(
            game.public.players[0].supply.wood, wood_after_room,
            "re-placement must not charge a second room cost"
        );
        assert_eq!(
            game.public.players[0].supply.reed,
            reed_after_room + 1,
            "re-placement only settles its own Reed Bank pile"
        );
        assert_eq!(game.public.card_uses.get(&cap_key()), Some(&1));
    }

    /// Another seat's Build Rooms placement must never fire seat 0's D094,
    /// even when seat 0's 1st worker is on a recallable space.
    #[test]
    fn d094_other_seat_build_room_is_a_no_op() {
        let mut game = setup();
        game.public.players[1].supply.wood = 20;
        game.public.players[1].supply.reed = 20;
        place_first_on_forest(&mut game);
        assert_eq!(game.public.active_player, 1);
        place(&mut game, Space::ReedBank);

        game.public.active_player = 1;
        let cell = game
            .detail_hints(Space::FarmExpansion)
            .room_cells
            .first()
            .copied()
            .expect("a Build Rooms room site must be available");
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![cell],
                stables: vec![],
            },
        })
        .unwrap_or_else(|error| panic!("the other seat's build room must succeed: {error}"));

        assert_eq!(game.public.players[1].rooms(), 3);
        assert_eq!(game.public.workers_placed[0], 1, "owner loses no worker");
        assert!(
            game.public.used.contains(&Space::Forest),
            "owner's 1st worker stays where it was placed"
        );
        assert!(
            !game.public.card_uses.contains_key(&cap_key()),
            "the owner's once-per-round cap must stay unrecorded"
        );
    }

    /// The recall cap and placement history survive a save/replay serde round
    /// trip, so a reloaded game neither forgets nor repeats the recall.
    #[test]
    fn d094_save_and_replay_preserves_recall_state() {
        let mut game = setup();
        place_first_on_forest(&mut game);
        place_second_on_build_room(&mut game);
        let saved = serde_json::to_string(&game).expect("serialize game after D094 recall");
        let mut reloaded: Game = serde_json::from_str(&saved).expect("restore saved game");

        for g in [&game, &reloaded] {
            assert_eq!(g.public.players[0].rooms(), 3);
            assert_eq!(g.public.workers_placed[0], 1);
            assert!(!g.public.used.contains(&Space::Forest));
            assert_eq!(g.public.card_uses.get(&cap_key()), Some(&1));
        }

        // Replacing the returned worker from the restored state stays
        // consistent with continuing the original state.
        game.public.active_player = 0;
        reloaded.public.active_player = 0;
        place(&mut game, Space::ReedBank);
        place(&mut reloaded, Space::ReedBank);
        assert_eq!(
            reloaded.public.workers_placed, game.public.workers_placed,
            "replayed continuation matches the original"
        );
        assert_eq!(reloaded.public.card_uses, game.public.card_uses);
        assert_eq!(reloaded.public.used, game.public.used);
    }
}
