// B085 作手 (Farm Hand) - per-card definition (Issue #3608).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row B085, card_text):
//   「畑タイル4枚を2×2に置いているとき、「厩の建設」アクションを使ったら、
//     ゲーム中1度だけ2×2の中心に厩を1軒建設できる。この厩は人物1人分の
//     住む場所となり、家畜は飼えない。」
// Own-words summary: while four field tiles stand in a 2x2 arrangement,
// using the Build Stables action lets the owner build one stable in the
// centre of the 2x2, once per game. That stable houses one person and no
// animals.
//
// Sources checked 2026-12-27:
// - Ledger card_text above (project authoritative transcription).
// - Unofficial Compendium v4.1 B085 entry (spec JSON reference, unofficial):
//   build a stable in the centre of the 2x2 with a Build Stables action,
//   optional, once per game; notes that card effects that merely build a
//   stable (Stable Deliveryman etc.) do not qualify.
// - BGA Agricola wiki card page (unofficial, agricola.cloudfree.jp ?p=3172 /
//   cardlist_253): same printed text; commentary agrees that only the
//   Build Stables action (not minor-improvement stable builds) triggers it.
// No official ruling text was found that contradicts the printed text, so
// no interpretation beyond the printed wording is introduced.
//
// Implementation shape:
// - The centre of a 2x2 field arrangement is not one of the 15 farmyard
//   cells, and a stable written onto a field cell would fail state
//   validation ("stable placed on room/field"), so the centre stable is
//   modelled with the project's existing off-cell mechanisms: one stable
//   is consumed from the personal four-stable stock
//   (`stables_removed_from_stock`, the D-4 budget) and the D-4
//   card-housing latch for "B085" adds exactly +1 person capacity via
//   `Player::housing_capacity()` without changing physical rooms, field
//   tiles, or animal placement (no cell can receive an animal for it).
// - The trigger lives in the engine post-work hook
//   (`src/engine/card_hooks.rs`, beside the E040/D165 hooks): the owner
//   must already have B085 in play, must have used the Build Stables
//   action (Farm Expansion building at least one stable) in this action,
//   a 2x2 field arrangement must still stand, the latch must be absent
//   (once per game), and one unbuilt stable must remain in stock. The
//   printed "may" is settled deterministically by the engine policy
//   (build whenever the conditions hold), matching the fixed-policy
//   precedent for optional grants without a decision window; the latch
//   keeps the effect to once per game either way.
// - The definition rides the legacy `HardCluster2Card::B085FarmHand`
//   effect vocabulary (its on-play arm is a no-op, as before) so no new
//   effect variant is introduced. The arm and the 2x2 helper in
//   `src/hard_cluster_2_ops.rs` remain for serde/replay compatibility;
//   the definition itself left `cluster_two_cards()` and this file is
//   canonical (build.rs -> all_per_card_definitions() -> band-A chain).
//
// Registration/spec: data/bga-card-specs/B085.json (review.status
// bga_checked, test ids B085-normal / B085-no-2x2 / B085-once-per-game) and
// data/bga-card-tests/B085.json. The ledger CSV keeps its pre-existing
// implementation_status; flipping it belongs to the batch step that owns
// the CSV, so this change does not edit the ledger.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Player;

/// Card id latch / played-area marker for B085.
pub(crate) const B085_CARD_ID: &str = "B085";

/// Returns the CardDefinition for B085 作手 (Farm Hand).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: B085_CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HardCluster2Card {
            kind: crate::hard_cluster_2_ops::HardCluster2CardKind::B085FarmHand,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Builds the B085 centre stable for `player` when every printed
/// condition holds; returns whether the stable was built.
///
/// Conditions, in order: the owner used the Build Stables action in this
/// action (`used_build_stables_action`), B085 is already in the owner's
/// played area, the once-per-game latch is still absent, four field
/// tiles still stand in a 2x2 arrangement, and one unbuilt stable
/// remains in the personal stock. On success one stock stable is
/// consumed and the "B085" card-housing latch is inserted, raising
/// person capacity by exactly 1 with no animal capacity. Every failure
/// path leaves the player untouched.
pub(crate) fn maybe_build_center_stable(
    player: &mut Player,
    used_build_stables_action: bool,
) -> bool {
    if !used_build_stables_action || !center_stable_ready(player) {
        return false;
    }
    if player.remove_stables_from_stock(1).is_err() {
        return false;
    }
    player.grant_card_housing(B085_CARD_ID);
    true
}

/// Whether the owner currently holds B085, has not yet used its once-per-game
/// centre stable, still has four fields in a 2x2 block and one unbuilt stable
/// left in stock. The Build Stables action itself is judged by the caller.
pub(crate) fn center_stable_ready(player: &Player) -> bool {
    if !player.played_cards.iter().any(|id| id == B085_CARD_ID) {
        return false;
    }
    if player.card_housing_latches.contains(B085_CARD_ID) {
        return false;
    }
    let cluster = player
        .farm
        .as_slice()
        .try_into()
        .ok()
        .is_some_and(crate::hard_cluster_2_ops::b085_has_2x2_field_cluster);
    cluster && player.available_stables() > 0
}

#[cfg(test)]
mod tests {
    use super::{card_definition, maybe_build_center_stable, B085_CARD_ID};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardEffect, CardKind,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player, Space, Tile};

    const CARD: &str = B085_CARD_ID;
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B085.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B085.json"
    ));

    /// Cells of a 2x2 field arrangement (top-left corner of the farm).
    const FIELDS_2X2: [usize; 4] = [0, 1, 5, 6];

    fn plow_2x2(player: &mut Player) {
        for &idx in &FIELDS_2X2 {
            player.farm[idx].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            player.farm[idx].stable = false;
        }
    }

    fn owner_with_2x2(played: bool) -> Player {
        let mut player = Player::new(0, 0);
        plow_2x2(&mut player);
        if played {
            player.played_cards.push(CARD.to_owned());
        }
        player
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b085_definition_matches_ledger_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::HardCluster2Card {
                kind: crate::hard_cluster_2_ops::HardCluster2CardKind::B085FarmHand,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B085 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "作手");
        assert_eq!(spec["identity"]["name_en"], "Farm Hand");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B085 contract");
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
        assert_eq!(
            contract,
            vec!["B085-normal", "B085-no-2x2", "B085-once-per-game"]
        );
        assert_eq!(tests["cases"][0]["expected"]["person_capacity"], 1);
        assert_eq!(tests["cases"][0]["expected"]["animal_capacity"], 0);
    }

    #[test]
    fn b085_is_collected_exactly_once_into_every_game_pool() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect B085 exactly once"
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A chain must register B085 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found: Vec<_> = set.definitions.iter().filter(|c| c.id == CARD).collect();
            assert_eq!(found.len(), 1, "game set for {players}p contains B085 once");
            assert_eq!(found[0].effects, card_definition().effects);
        }
    }

    // ---------------- helper condition matrix ----------------

    /// Success half of the contract: played card + 2x2 fields + Build
    /// Stables action builds the centre stable exactly once, raising
    /// person capacity by 1 (no room tile, no animal capacity, one stock
    /// stable consumed). Every missing condition leaves things untouched.
    #[test]
    fn b085_helper_matrix_builds_once_and_rejects_every_missing_condition() {
        // Success: latch inserted, +1 person capacity, rooms unchanged,
        // one personal-stock stable consumed, no farm stable created.
        let mut player = owner_with_2x2(true);
        let capacity_before = player.housing_capacity();
        let rooms_before = player.rooms();
        assert!(maybe_build_center_stable(&mut player, true));
        assert!(player.card_housing_latches.contains(CARD));
        assert_eq!(player.housing_capacity(), capacity_before + 1);
        assert_eq!(player.rooms(), rooms_before, "the centre stable is not a room tile");
        assert_eq!(player.stables_removed_from_stock, 1);
        assert_eq!(player.occupied_stables(), 0, "no physical farm cell gains a stable");
        assert_eq!(player.animal_count(crate::model::Animal::Sheep), 0);
        assert_eq!(player.animal_count(crate::model::Animal::Boar), 0);
        assert_eq!(player.animal_count(crate::model::Animal::Cattle), 0);

        // Once per game: a second Build Stables action builds nothing.
        assert!(!maybe_build_center_stable(&mut player, true));
        assert_eq!(player.housing_capacity(), capacity_before + 1);
        assert_eq!(player.stables_removed_from_stock, 1);

        // Not a Build Stables action: nothing happens even with the 2x2.
        let mut wrong_action = owner_with_2x2(true);
        assert!(!maybe_build_center_stable(&mut wrong_action, false));
        assert!(wrong_action.card_housing_latches.is_empty());
        assert_eq!(wrong_action.stables_removed_from_stock, 0);

        // Card not in play: nothing happens.
        let mut unplayed = owner_with_2x2(false);
        assert!(!maybe_build_center_stable(&mut unplayed, true));
        assert!(unplayed.card_housing_latches.is_empty());
        assert_eq!(unplayed.stables_removed_from_stock, 0);

        // No 2x2 arrangement (only three of the four fields): nothing.
        let mut three_fields = Player::new(0, 0);
        three_fields.played_cards.push(CARD.to_owned());
        for &idx in &[0usize, 1, 5] {
            three_fields.farm[idx].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert!(!maybe_build_center_stable(&mut three_fields, true));
        assert!(three_fields.card_housing_latches.is_empty());
        assert_eq!(three_fields.stables_removed_from_stock, 0);

        // Personal stock exhausted: the centre stable cannot be taken.
        let mut no_stock = owner_with_2x2(true);
        no_stock.stables_removed_from_stock = 4;
        assert!(!maybe_build_center_stable(&mut no_stock, true));
        assert!(no_stock.card_housing_latches.is_empty());
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player full-catalog game (B085 is printed for 2/3/4) where
    /// seat 0 has B085 in play and can pay for any build here.
    fn game_with_b085_played() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some(), "B085 must be in the pool");
        let config = Config {
            players: 2,
            seed: 85,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        owner.supply.wood = 12;
        plow_2x2(owner);
        game.public.start_player = 0;
        game.public.active_player = 0;
        game
    }

    fn build_stables(cells: &[usize]) -> Action {
        Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: cells.to_vec(),
            },
        }
    }

    fn place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("ordinary placement");
    }

    /// Advance through a real round boundary: the FarmExpansion space is
    /// taken for the rest of the round in which it was used, so the second
    /// Build Stables action must happen in a later round. A direct
    /// `public.round` write is rejected, but `start_round` re-derives the
    /// active player from `start_player` (pinned to seat 0 in the fixture)
    /// and clears the per-round used spaces.
    fn advance_to_round(game: &mut Game, target: u8) {
        while game.public.round < target {
            game.start_round().expect("round start must succeed");
        }
        debug_assert_eq!(game.public.active_player, 0, "seat 0 stays to move");
    }

    /// Contract B085-normal through the ordinary game path: using the
    /// Build Stables action with a standing 2x2 builds the centre
    /// stable once (+1 person capacity, no animal capacity on any cell,
    /// the four field tiles untouched, normal stables still buildable).
    #[test]
    fn b085_normal_builds_centre_stable_on_build_stables_action() {
        let mut game = game_with_b085_played();
        let capacity_before = game.public.players[0].housing_capacity();
        let rooms_before = game.public.players[0].rooms();

        game.apply(build_stables(&[2])).expect("build one normal stable");

        let owner = &game.public.players[0];
        assert!(owner.card_housing_latches.contains(CARD), "centre stable built");
        assert_eq!(owner.housing_capacity(), capacity_before + 1);
        assert_eq!(owner.rooms(), rooms_before);
        assert_eq!(owner.occupied_stables(), 1, "only the ordinary stable stands on a cell");
        assert_eq!(owner.stables_removed_from_stock, 1, "centre stable consumed from stock");
        assert_eq!(owner.available_stables(), 2);
        for &idx in &FIELDS_2X2 {
            assert!(
                matches!(owner.farm[idx].tile, Tile::Field { .. }),
                "field tile {idx} is untouched"
            );
            assert!(!owner.farm[idx].stable, "no stable is written onto a field cell");
        }
        assert!(
            owner.farm.iter().all(|cell| cell.stable_animal.is_none() && cell.stable_extra == 0),
            "the centre stable holds no animals"
        );
    }

    /// Contract B085-no-2x2 through the ordinary game path: only three
    /// fields of the square stand, so the Build Stables action builds
    /// the ordinary stable and nothing more.
    #[test]
    fn b085_no_2x2_builds_nothing_extra() {
        let mut game = game_with_b085_played();
        game.public.players[0].farm[6].tile = Tile::Empty;
        let capacity_before = game.public.players[0].housing_capacity();

        game.apply(build_stables(&[2])).expect("ordinary stable still builds");

        let owner = &game.public.players[0];
        assert_eq!(owner.occupied_stables(), 1);
        assert!(!owner.card_housing_latches.contains(CARD));
        assert_eq!(owner.housing_capacity(), capacity_before);
        assert_eq!(owner.stables_removed_from_stock, 0);
    }

    /// Contract B085-once-per-game through the ordinary game path: after
    /// the centre stable stands, a second Build Stables action in the next
    /// round (with the 2x2 still in place) builds only the ordinary stable.
    #[test]
    fn b085_once_per_game_second_build_stables_action_adds_nothing() {
        let mut game = game_with_b085_played();
        let capacity_before = game.public.players[0].housing_capacity();

        game.apply(build_stables(&[2])).expect("first Build Stables action");
        advance_to_round(&mut game, 2);
        assert_eq!(game.public.active_player, 0, "seat 0 reaches its next turn");
        game.apply(build_stables(&[3])).expect("second Build Stables action");

        let owner = &game.public.players[0];
        assert_eq!(owner.occupied_stables(), 2, "both ordinary stables stand");
        assert_eq!(owner.housing_capacity(), capacity_before + 1, "still exactly one centre stable");
        assert_eq!(owner.stables_removed_from_stock, 1, "no second stock stable consumed");
    }

    /// A non-Build-Stables action with the 2x2 standing builds nothing,
    /// and so does a Build Stables action by an owner who has not played
    /// B085.
    #[test]
    fn b085_ignores_other_actions_and_unplayed_owner() {
        // Other action: Grain Seeds with the 2x2 standing.
        let mut game = game_with_b085_played();
        let capacity_before = game.public.players[0].housing_capacity();
        place(&mut game, Space::GrainSeeds);
        let owner = &game.public.players[0];
        assert!(!owner.card_housing_latches.contains(CARD));
        assert_eq!(owner.housing_capacity(), capacity_before);
        assert_eq!(owner.stables_removed_from_stock, 0);

        // Unplayed owner: B085 still in hand/deck, Build Stables action.
        let mut game = game_with_b085_played();
        game.public.players[0]
            .played_cards
            .retain(|id| id != CARD);
        let capacity_before = game.public.players[0].housing_capacity();
        game.apply(build_stables(&[2])).expect("ordinary stable builds");
        let owner = &game.public.players[0];
        assert_eq!(owner.occupied_stables(), 1);
        assert!(!owner.card_housing_latches.contains(CARD));
        assert_eq!(owner.housing_capacity(), capacity_before);
        assert_eq!(owner.stables_removed_from_stock, 0);
    }

    #[test]
    fn b085_actual_r5_headless_stable_build_preserves_rooms_and_replay() {
        let set = card_set_for_game(2, true);
        let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let n = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(n).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 85,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        place(&mut game, Space::DayLaborer);
        game.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        })
        .unwrap();
        place(&mut game, Space::Forest);
        for (round, cell, second) in [
            (2, 2, Space::Forest),
            (3, 6, Space::DayLaborer),
            (4, 7, Space::DayLaborer),
        ] {
            assert_eq!(game.public.round, round);
            assert_eq!(game.public.active_player, 0);
            game.apply(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell },
            })
            .unwrap();
            place(&mut game, Space::Fishing);
            place(&mut game, second);
            place(&mut game, Space::ClayPit);
        }
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.active_player, 0);
        let owner = &game.public.players[0];
        assert_eq!(owner.rooms(), 2);
        assert_eq!(owner.occupied_stables(), 0);
        assert_eq!(owner.stables_removed_from_stock, 0);
        assert!(owner.supply.wood >= 2);
        let capacity_before = owner.housing_capacity();
        let wood_before = owner.supply.wood;
        let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
        assert_eq!(loaded.public, game.public);
        // Preserve the existing headless default independently from the
        // unresolved question of interactive owner selection.
        game.apply(build_stables(&[3])).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.rooms(), 2);
        assert_eq!(owner.housing_capacity(), capacity_before + 1);
        assert_eq!(owner.occupied_stables(), 1);
        assert_eq!(owner.stables_removed_from_stock, 1);
        assert_eq!(owner.available_stables(), 2);
        assert_eq!(owner.supply.wood, wood_before - 2);
        for cell in [1, 2, 6, 7] {
            assert!(matches!(owner.farm[cell].tile, Tile::Field { .. }));
        }
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }
}