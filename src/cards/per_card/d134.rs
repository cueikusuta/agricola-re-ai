// D134 牡蠣食べ (Oyster Eater) - per-card definition (Issue #3516).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row D134
// `card_text`, paraphrased here in my own words): each time the 「漁」
// (Fishing) accumulation space is used, the owner gains 1 bonus point; in
// exchange the owner must skip placing the next person that round, and that
// person may be placed on a later turn in the same round. The trigger is ANY
// player's Fishing use (the owner's own use included): the BGA wiki card
// page https://agricola.cloudfree.jp/?p=2787 (third-party wiki, unofficial,
// checked 2026-11-14 per data/bga-card-specs/D134.json) and the BGA forum
// thread https://forum.boardgamearena.com/viewtopic.php?t=33519 (unofficial)
// both state the Fishing-use trigger; the skip half says only "your next
// person", i.e. the owner's. The BGA forum follow-up about another skip
// card (D053 Tea House) does not engage D134, so the two skips are read as
// independent duties. The 2026-12-27 user-approved ruling confirms the bonus
// point is still paid even when the owner has no person left to place that
// round, and the engine's unconditional trigger matches it.
//
// Identity (ledger row + data/bga-card-specs/D134.json): occupation, no play
// cost, no printed prerequisite (`play.prerequisites` is `[]`), 0 printed
// points, `post_play = played_area`. NOT printed at 2 players (ledger/spec
// `eligible_2: no`, `eligible_3/4: yes`; Consul Dirigens eligibility), declared
// as the leading `Prerequisite { MinimumPlayers(3) }` exactly like D133 -
// the deal pool takes player-count eligibility from the ledger columns and
// the prerequisite records the same rule on the definition itself. (The
// spec JSON's claim that the Fishing space does not exist at 2 players is
// wrong for this engine: `Space::BASE` includes Fishing at every count, so
// the gate comes only from the printed card-pool eligibility.)
//
// Implemented half: the bonus point rides the new
// `CardEffect::AfterAnyWorkerBonusPoints { space: Space::Fishing, amount: 1 }`
// vocabulary (enum-tail variant, so existing serde variants, saved-game
// bytes and `CardSet::content_hash` for unaffected cards stay identical),
// resolved by the existing all-players after-worker scan
// `dispatch_after_worker_any_player` after the actor's own effects - the
// same position `AfterAnyWorkerGain` takes. The generic phase scan no-ops
// this variant, so the owner earns the point exactly once per Fishing use,
// whichever seat used Fishing. A non-owner's Fishing use never pays the
// actor, only the D134 owner.
//
// The companion skip duty is wired into the live work phase for D134:
// whenever the trigger fires, the owner's `special_ops` records one deferred
// skip for the round. `next_worker_or_round` consumes that debt the next
// time clockwise rotation would reach the owner, moving straight to the next
// seat without spending the skipped person, who stays available later in
// the round. The debt clears at round start. This per-card counter is
// independent of the generic `worker_placement_ops::TurnOrderException` /
// `turn_flow_ops::apply_skip_next_placement` helpers (D053 still has its own
// separate gap).
//
// Spec: data/bga-card-specs/D134.json (`review.status = bga_checked`,
// test cases `D134-opponent-uses-fishing-gain-point`,
// `D134-skip-next-placement`, `D134-multiple-fishing-combo`,
// `D134-no-person-left-gain-point`); contract:
// data/bga-card-tests/D134.json. The spec keeps
// `implementation_status: in_progress` pending separate acceptance review.
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so D134 joins the default registry
// and the 3-/4-player deal pools without touching any band file.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for D134 牡蠣食べ (Oyster Eater).
///
/// Occupation, no cost, 0 printed points; the leading `MinimumPlayers(3)`
/// prerequisite records the ledger's 2-player ineligibility. Whenever ANY
/// player uses the Fishing space, the owner gains 1 bonus point - see the
/// file header for the live skip wiring and the sources.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D134".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterAnyWorkerBonusPoints {
                space: Space::Fishing,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, play,
        CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Player, Space};

    const CARD: &str = "D134";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D134.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D134.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d134_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterAnyWorkerBonusPoints { space, amount },
            ] => {
                assert_eq!(*space, Space::Fishing, "printed: the 「漁」 space");
                assert_eq!(*amount, 1, "printed: 1 bonus point per Fishing use");
            }
            other => panic!("unexpected D134 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D134 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_en"], "Oyster Eater");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        // The 2026-12-27 rulings resolved the semantics; the skip wiring is
        // implemented here, with acceptance sync still tracked separately.
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "in_progress");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D134 contract");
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
            vec![
                "D134-opponent-uses-fishing-gain-point",
                "D134-skip-next-placement",
                "D134-multiple-fishing-combo",
                "D134-no-person-left-gain-point",
            ],
            "all printed contract cases must stay"
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d134_is_collected_into_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D134 reaches the default registry and the 3-/4-player
        // deal pools, while the printed 2-player ineligibility keeps it out
        // of the 2-player pool.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D134 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D134 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
    }

    // ---------------- play path ----------------

    #[test]
    fn d134_plays_for_no_cost_and_stays_in_the_played_area() {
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
        .expect("playing D134 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0, "playing the card itself pays no point");
    }

    // ---------------- real-engine behaviour ----------------

    /// A three-player game with D134 optionally in seat 0's played area (the
    /// printed eligibility starts at 3 players). The set is padded with inert
    /// cards so `CardSet::validate` and the deal stay deterministic; seat 0
    /// receives a Lessons occupation route is NOT used - the card is placed
    /// directly into the played area (D133 fixture shape) because this test
    /// isolates the Fishing trigger, not the meta action that plays it.
    fn setup(owned: bool) -> Game {
        let mut definitions = vec![card_definition()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 3,
                seed: 134,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("3p D134 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        if owned {
            game.public.players[0].played_cards.push(CARD.into());
        }
        game
    }

    fn place(game: &mut Game, seat: usize, space: Space) {
        assert_eq!(game.public.active_player, seat, "seat {seat} must move");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("the placement must be legal");
    }

    /// The D134 owner uses Fishing themselves: +1 bonus point, and the
    /// Fishing payout still lands in the supply. The opening seat is
    /// driven off the engine's active player (it varies between runs),
    /// so advance with empty spaces until the owner (seat 0) moves.
    #[test]
    fn d134_owner_using_fishing_gains_one_bonus_point() {
        let mut game = setup(true);
        game.start_round().expect("round 1 must start");
        let points_before = game.public.players[0].bonus_points;

        let fillers = [
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Forest,
            Space::ReedBank,
        ];
        while game.public.active_player != 0 {
            let available = game.available_spaces();
            let space = *fillers
                .iter()
                .find(|s| available.contains(s))
                .expect("a filler space still available");
            let active = game.public.active_player;
            place(&mut game, active, space);
        }
        let food_before = game.public.players[0].supply.food;
        // The exact pile is engine state: read it before placing, and
        // expect the whole accumulation (never `+ 1` blindly - round 1
        // adds 1, but the live pile can exceed the printed base).
        let fishing_pile = game.public.accumulations.get(&Space::Fishing).copied().unwrap_or(0);
        place(&mut game, 0, Space::Fishing);

        let owner = &game.public.players[0];
        assert_eq!(
            owner.bonus_points,
            points_before + 1,
            "the owner's Fishing use pays the printed bonus point (bonus_points ledger; card_points stays the printed-points sum)"
        );
        assert_eq!(
            owner.supply.food,
            food_before + fishing_pile,
            "the Fishing accumulation pile still lands in full"
        );
        game.validate().expect("state stays valid");
    }

    /// Contract case D134-opponent-uses-fishing-gain-point: ANOTHER seat's
    /// Fishing use pays the D134 owner (seat 0) and nobody else; the actor
    /// gains only the Fishing payout, no point. The opponent seat is the
    /// next non-owner seat the engine puts on move: drive placements off
    /// the active player until a non-owner moves, then that seat fishes.
    #[test]
    fn d134_opponent_using_fishing_pays_the_owner_not_the_actor() {
        let mut game = setup(true);
        game.start_round().expect("round 1 must start");
        let owner_before = game.public.players[0].bonus_points;

        let fillers = [Space::DayLaborer, Space::Forest, Space::GrainSeeds, Space::ReedBank];
        while game.public.active_player != 0 {
            let available = game.available_spaces();
            let space = *fillers
                .iter()
                .find(|s| available.contains(s))
                .expect("a filler space still available");
            let active = game.public.active_player;
            place(&mut game, active, space);
        }
        let owner_space = *fillers
            .iter()
            .find(|s| game.available_spaces().contains(s))
            .expect("a filler space still available");
        place(&mut game, 0, owner_space);
        let actor = game.public.active_player;
        assert_ne!(actor, 0, "the next mover is an opponent");
        let actor_before = game.public.players[actor].bonus_points;
        place(&mut game, actor, Space::Fishing);

        assert_eq!(
            game.public.players[0].bonus_points,
            owner_before + 1,
            "an opponent's Fishing use pays the owner 1 bonus point"
        );
        assert_eq!(
            game.public.players[actor].bonus_points,
            actor_before,
            "the Fishing user gains no bonus point"
        );
        assert!(
            game.public.players[actor].supply.food >= 1,
            "round-1 Fishing pays 1 food"
        );
        game.validate().expect("state stays valid");
    }

    /// Contract case D134-no-person-left-gain-point: the owner still gains
    /// the bonus point when no person remains for them that round. Exhaust
    /// seat 0's quota after their first placement, then let an opponent use
    /// Fishing; the owner's point must still land.
    #[test]
    fn d134_bonus_point_paid_when_owner_has_no_person_left() {
        let mut game = setup(true);
        game.start_round().expect("round 1 must start");
        let fillers = [Space::DayLaborer, Space::GrainSeeds, Space::Forest, Space::ReedBank];
        while game.public.active_player != 0 {
            let available = game.available_spaces();
            let space = *fillers
                .iter()
                .find(|s| available.contains(s))
                .expect("a filler space still available");
            let active = game.public.active_player;
            place(&mut game, active, space);
        }
        let owner_space = *fillers
            .iter()
            .find(|s| game.available_spaces().contains(s))
            .expect("a filler space still available");
        place(&mut game, 0, owner_space);
        let placed = game.public.workers_placed[0];
        game.public.work_quota[0] = placed;
        let points_before = game.public.players[0].bonus_points;
        let actor = game.public.active_player;
        assert_ne!(actor, 0, "the next mover is an opponent");
        assert!(
            game.available_spaces().contains(&Space::Fishing),
            "Fishing must still be available"
        );
        place(&mut game, actor, Space::Fishing);

        assert_eq!(
            game.public.players[0].bonus_points,
            points_before + 1,
            "the owner still gains the point with no person left to place"
        );
        assert_eq!(
            game.public.workers_placed[0],
            game.public.work_quota[0],
            "the owner's quota stays exhausted"
        );
    }

    /// A non-Fishing use (any seat, any space) pays nothing: the trigger is
    /// the printed Fishing space only. Drive the placements off the
    /// active player so the test does not depend on the opening seat.
    #[test]
    fn d134_non_fishing_use_pays_nothing() {
        let mut game = setup(true);
        game.start_round().expect("round 1 must start");
        let before = game.public.players[0].bonus_points;

        let first = game.public.active_player;
        place(&mut game, first, Space::DayLaborer);
        let second = game.public.active_player;
        place(&mut game, second, Space::Forest);

        assert_eq!(
            game.public.players[0].bonus_points,
            before,
            "only the Fishing space triggers the printed point"
        );
    }

    /// Contract case D134-multiple-fishing-combo: each Fishing use in the
    /// round pays its own point (two uses across two rounds, one per seat,
    /// both credit the owner). The printed skip duty is tracked separately
    /// in the spec JSON and is not asserted here.
    #[test]
    fn d134_each_fishing_use_pays_its_own_point_across_rounds() {
        let mut game = setup(true);
        game.start_round().expect("round 1 must start");
        // First Fishing use: whoever the engine puts on move fishes, and
        // the point still lands on the owner (seat 0).
        let first = game.public.active_player;
        place(&mut game, first, Space::Fishing);
        assert_eq!(game.public.players[0].bonus_points, 1);

        // Advance through round 1 by driving placements off the engine's
        // own active player rather than assuming a fixed seat rotation or
        // worker count (CI runs have shown the round counter rolling
        // sooner than a fixed filler count predicts): stop as soon as the
        // engine opens round 2. Detail-free spaces only: Farmland would
        // demand plow details. Each space takes one worker per round, so
        // the filler list rotates through distinct spaces.
        let filler_spaces = [
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Forest,
            Space::ReedBank,
            Space::ClayPit,
        ];
        while game.public.round == 1 {
            let available = game.available_spaces();
            let space = *filler_spaces
                .iter()
                .find(|s| available.contains(s))
                .expect("a filler space still available");
            let active = game.public.active_player;
            place(&mut game, active, space);
        }
        assert_eq!(game.public.round, 2, "round 1 ends and round 2 opens");

        // Fishing re-accumulates in round 2. The owner (seat 0) fishes
        // again as soon as Fishing is structurally available to them:
        // drive placements off the active player with detail-free filler
        // spaces until seat 0 is on move AND Fishing is in the available
        // set (available_spaces is the engine's own legality menu, so
        // this cannot place into an illegal space). The filler list must
        // outlast whichever seat order the engine chooses.
        let round2_fillers = [
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Forest,
            Space::ReedBank,
            Space::ClayPit,
            Space::MeetingPlace,
        ];
        let mut guard = 0usize;
        while game.public.active_player != 0
            || !game.available_spaces().contains(&Space::Fishing)
        {
            guard += 1;
            assert!(guard <= 12, "the owner must reach Fishing within the round");
            let available = game.available_spaces();
            let space = *round2_fillers
                .iter()
                .find(|s| available.contains(s))
                .expect("a filler space still available");
            let active = game.public.active_player;
            place(&mut game, active, space);
        }
        place(&mut game, 0, Space::Fishing);
        assert_eq!(
            game.public.players[0].bonus_points,
            2,
            "the second Fishing use pays a second printed point"
        );
        assert_eq!(game.public.players[2].bonus_points, 0);
    }

    /// The point is the owner's card effect: without D134 in play, Fishing
    /// uses pay nobody a point. Drive the placement off the active
    /// player so the test does not depend on the opening seat.
    #[test]
    fn d134_fishing_without_ownership_pays_no_point() {
        let mut game = setup(false);
        game.start_round().expect("round 1 must start");

        let first = game.public.active_player;
        place(&mut game, first, Space::Fishing);

        assert_eq!(game.public.players[0].bonus_points, 0, "no card, no point");
        assert_eq!(game.public.players[1].bonus_points, 0);
        assert_eq!(game.public.players[2].bonus_points, 0);
    }

    /// Contract case D134-skip-next-placement: after a Fishing use, the
    /// owner's next work turn is skipped and their remaining person is not
    /// spent, so they can still place later in the round.
    #[test]
    fn d134_fishing_use_skips_owner_next_placement_turn_and_keeps_person() {
        let mut game = setup(true);
        game.start_round().expect("round 1 must start");
        // Put the owner's clockwise predecessor on move, so the next normal
        // turn would be seat 0's own.
        game.public.active_player = 2;
        place(&mut game, 2, Space::Fishing);

        assert_eq!(game.public.players[0].bonus_points, 1);
        assert_eq!(
            game.public.players[0].special_ops.d134_skip_next_placements,
            0,
            "the pending skip is consumed when the owner's turn comes up"
        );
        assert_eq!(
            game.public.workers_placed[0], 0,
            "the skipped owner keeps the person for a later turn"
        );
        assert_eq!(
            game.public.active_player, 1,
            "clockwise rotation skips past the owner to the next seat"
        );
        assert_eq!(game.public.workers_placed[2], 1);
        game.validate().expect("state stays valid");
    }

    fn game_with_pending_skip() -> Game {
        let set = card_set_for_game(3, true);
        let mut hands = vec![vec![CARD.to_owned()], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD)
                .map(|card| card.id.clone());
            for hand in &mut hands {
                let target = if kind == CardKind::Occupation { 7 } else { 14 };
                hand.extend(ids.by_ref().take(target - hand.len()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 134,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.start_round().unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap();
        place(&mut game, 1, Space::Fishing);
        assert_eq!(game.public.players[0].bonus_points, 1);
        assert_eq!(game.public.players[0].special_ops.d134_skip_next_placements, 1);
        game
    }

    #[test]
    fn d134_pending_skip_replays_and_is_consumed_once() {
        let mut original = game_with_pending_skip();
        let mut restored = Game::load_json(&original.save_json().unwrap()).unwrap();
        for game in [&mut original, &mut restored] {
            assert_eq!(game.public.players[0].special_ops.d134_skip_next_placements, 1);
            place(game, 2, Space::Forest);
            assert_eq!(game.public.players[0].special_ops.d134_skip_next_placements, 0);
            assert_eq!(game.public.workers_placed[0], 1);
            place(game, 1, Space::DayLaborer);
            place(game, 2, Space::GrainSeeds);
            assert_eq!(game.public.active_player, 0);
        }
        assert_eq!(restored.save_json().unwrap(), original.save_json().unwrap());
        Game::load_json(&restored.save_json().unwrap()).unwrap();
    }

    #[test]
    fn d134_rejects_restamped_skip_and_point_edits() {
        let game = game_with_pending_skip();
        for (owner, other) in [(0, 0), (2, 0), (0, 1), (1, 1)] {
            let mut edited = game.clone();
            edited.public.players[0].special_ops.d134_skip_next_placements = owner;
            edited.public.players[1].special_ops.d134_skip_next_placements = other;
            assert_eq!(edited.state_hash(), game.state_hash());
            let error = Game::load_json(&edited.save_json().unwrap()).unwrap_err();
            assert!(error.contains("D134 skip debt"), "{error}");
        }
        let mut edited = game;
        edited.public.players[0].bonus_points = 0;
        let error = Game::load_json(&edited.save_json().unwrap()).unwrap_err();
        assert!(error.contains("bonus points"), "{error}");
    }

    #[test]
    fn d134_legacy_v5_fixture_rejects_injected_skip_without_integrity_stamp() {
        let fixture = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/v5/cards_2p_seed7_r3.json"
        ));
        let mut game = Game::load_json(fixture).unwrap();
        assert!(game.log.integrity_hash.is_none());
        let hash = game.state_hash();
        game.public.players[1].special_ops.d134_skip_next_placements = 1;
        assert_eq!(game.state_hash(), hash);
        let error = Game::load_json(&serde_json::to_string(&game).unwrap()).unwrap_err();
        assert!(error.contains("D134 skip debt"), "{error}");
    }
}
