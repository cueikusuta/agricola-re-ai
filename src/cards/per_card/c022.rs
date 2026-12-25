// C022 籠椅子 (Basket Chair) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, the authoritative
// source for this card):
//   「このカードを出したとき、すぐにこの労働フェイズであなたが最初に配置した人物を
//    このカードに移動することができる。そうしたなら、その後すぐに他の人物を
//    配置できる。」
// When played, you may immediately move the first person you placed in
// this work phase onto this card; if you do, you may then immediately
// place another person. Cost: 1 reed, no prerequisites, 1 printed point,
// eligible in 2/3/4-player games (data/bga-card-specs/C022.json,
// review.status bga_checked; contract data/bga-card-tests/C022.json).
//
// Mechanism: the optional offer is created by the engine's post-play
// hook (`apply_post_play_engine_effects`, `PendingKind::Custom` payload
// type `c022_move_first_person`); the confirmation runs in
// `Game::apply_c022_basket_chair` just before the resume commits the
// current placement — a worker already placed first is retrieved from
// its origin space and hosted on this card (`card_hosted_workers`),
// the extra placement is granted through `immediate_extra_worker_player`
// and consumed by the normal turn rotation, so the extra placement is an
// ordinary legal move. A first person on MeetingPlace is never offered
// (BGA restriction recorded in the spec's review.unresolved_fields).
// The one-shot headless path declines. See `docs/rule-decisions.md`
// (C022 entry) for the mandatory-to-optional decision record.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C022 籠椅子 (Basket Chair).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C022".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 1,
        effects: vec![CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// The after-commit marker key for the Case B confirmation (the playing
// person will be the first placement on commit), consumed by
// `commit_worker_placement` immediately after the placement is recorded.
// It lives in `card_uses`, which is cleared per round and excluded from
// the state hash, so no new serialized state is required.
pub(crate) fn after_commit_marker(player: usize) -> String {
    format!("C022:after_commit:first:{player}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards,
    };
    use crate::engine::action_grant_tests::{draft, replay};
    use crate::engine::{Action, Detail};
    use crate::model::{Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use serde_json::json;

    const CARD: &str = "C022";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C022.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C022.json"
    ));

    // Draft C022 into seat 0's hand at a reproducible early-round start,
    // with a `family`-person household and reeds to pay the printed cost.
    fn opening(family: u8) -> Game {
        let mut game = draft(CARD, 2);
        {
            let hand = &mut game.cards.hands[0];
            if !hand.iter().any(|id| id == CARD) {
                let pos = hand
                    .iter()
                    .position(|id| id == CARD)
                    .expect("draft deals C022 to seat 0");
                hand.swap(0, pos);
            }
        }
        let player = &mut game.public.players[0];
        player.family = family;
        player.supply.reed = player.supply.reed.max(3);
        game.public.work_quota[0] = family;
        game
    }

    fn assert_c022_offer(transition: &Transition) {
        let Transition::Paused(offer) = transition else {
            panic!("the C022 owner should be offered the first-person move");
        };
        assert_eq!(offer.player, 0);
        assert!(
            matches!(&offer.kind, PendingKind::Custom { source_card, .. } if source_card == CARD),
            "unexpected pending kind {:?}",
            offer.kind
        );
    }

    fn fill(game: &mut Game) {
        let legal = game.legal_spaces();
        let space = [
            Space::GrainSeeds,
            Space::Forest,
            Space::ClayPit,
            Space::CattleMarket,
            Space::ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a filler space must stay legal");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    fn until_active(game: &mut Game, seat: usize) {
        while game.public.active_player != seat {
            fill(game);
        }
    }

    fn play_c022(game: &mut Game, space: Space) -> Transition {
        game.apply_with_decisions(Action {
            space,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .unwrap()
    }

    fn hosted_on_c022(game: &Game) -> usize {
        game.public
            .round_placement_history
            .card_hosted_workers
            .iter()
            .filter(|worker| worker.player == 0 && worker.card_id == CARD)
            .count()
    }

    #[test]
    fn c022_definition_matches_spec_and_is_collected_exactly_once() {
        let definition = card_definition();
        let spec: serde_json::Value = serde_json::from_str(SPEC).unwrap();
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(i64::from(definition.points), spec["play"]["printed_points"].as_i64().unwrap());
        assert_eq!(definition.cost, vec![(Good::Reed, 1)], "printed cost is 1 reed");
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayMoveFirstPersonToCardAndExtraTurn]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(definition.use_limit, None);

        let definitions = all_per_card_definitions();
        assert_eq!(
            definitions.iter().filter(|card| card.id == CARD).count(),
            1,
            "C022 collected exactly once"
        );
        let band_c = verified_band_c_cards();
        assert_eq!(
            band_c.iter().filter(|card| card.id == CARD).count(),
            1,
            "C022 in the verified band C set exactly once"
        );
        for players in [2, 3, 4] {
            let set = card_set_for_game(players, true);
            assert!(
                set.definitions.iter().any(|card| card.id == CARD),
                "C022 eligible at {players} players"
            );
        }
        let one = card_set_for_game(1, true);
        assert!(
            !one.definitions.iter().any(|card| card.id == CARD),
            "C022 not eligible in a 1-player set"
        );
    }

    #[test]
    fn c022_contract_cases_are_pinned() {
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).unwrap();
        let case = |id: &str| {
            contract["cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| case["id"] == id)
                .unwrap()
                .clone()
        };
        let normal = case("C022-normal");
        assert_eq!(normal["setup"]["persons_placed_this_phase"], 2);
        assert_eq!(normal["setup"]["unplaced_persons"], 0);
        assert_eq!(normal["expected"]["persons_on_card"], 1);
        assert_eq!(normal["expected"]["free_person_to_place"], 1);
        let boundary = case("C022-boundary");
        assert_eq!(boundary["setup"]["persons_placed_this_phase"], 1);
        assert_eq!(boundary["expected"]["persons_on_card"], 1);
        assert_eq!(boundary["expected"]["free_person_to_place"], 1);
        let points = case("C022-points");
        assert_eq!(points["expected"]["printed_points"], 1);
        assert_eq!(card_definition().points, 1);
    }

    #[test]
    fn c022_case_a_moves_first_placed_person_and_grants_extra_turn() {
        // Contract C022-normal: the first person placed this phase is
        // already on a space when C022 is played with a later person;
        // confirming moves that first person onto the card, vacates the
        // origin space, and the freed person is placed again at once.
        let mut game = opening(3);
        let initial = game.clone();
        until_active(&mut game, 0);
        let origin = [
            Space::GrainSeeds,
            Space::ReedBank,
            Space::ClayPit,
            Space::CattleMarket,
        ]
        .into_iter()
        .find(|space| game.legal_spaces().contains(space))
        .expect("a first-placement space must stay legal");
        game.apply(Action {
            space: origin,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round_placement_history.player_placement_count(0), 1);
        until_active(&mut game, 0);

        let transition = play_c022(&mut game, Space::MajorImprovement);
        assert_c022_offer(&transition);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed": true}),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(hosted_on_c022(&game), 1, "first person hosted on C022");
        assert!(
            !game.public.used.contains(&origin),
            "origin space vacated"
        );
        assert_eq!(game.public.active_player, 0, "same player acts again");
        assert_eq!(
            game.immediate_extra_worker_player, None,
            "extra-turn grant consumed by the rotation"
        );
        assert!(!game.legal_spaces().is_empty(), "extra placement is legal");
        // Serde round-trip (the B150 precedent): the fixture mutates the
        // constructed game, so `load_json`'s from-seed replay cannot be
        // used here; replay from the mutated clone proves the recorded
        // pause + resolution events reproduce the final hash exactly.
        let saved = game.save_json().unwrap();
        let restored: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.state_hash(), game.state_hash());
        replay(initial, &game);
    }

    #[test]
    fn c022_case_b_playing_first_person_moves_themselves() {
        // Contract C022-boundary: only the playing person is placed this
        // phase; confirming moves that same person onto the card and
        // frees them to place again immediately.
        let mut game = opening(2);
        let initial = game.clone();
        until_active(&mut game, 0);
        let transition = play_c022(&mut game, Space::MajorImprovement);
        assert_c022_offer(&transition);
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: json!({"confirmed": true}),
            })
            .unwrap();
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(hosted_on_c022(&game), 1, "playing person hosted on C022");
        assert_eq!(game.public.active_player, 0);
        let saved = game.save_json().unwrap();
        let restored: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(restored.state_hash(), game.state_hash());
        replay(initial, &game);
    }

    #[test]
    fn c022_decline_changes_nothing() {
        let mut game = opening(2);
        until_active(&mut game, 0);
        let transition = play_c022(&mut game, Space::MajorImprovement);
        assert_c022_offer(&transition);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: json!({"confirmed": false}),
        })
        .unwrap();
        assert_eq!(hosted_on_c022(&game), 0, "no worker hosted on decline");
        assert_eq!(game.immediate_extra_worker_player, None);
    }

    #[test]
    fn c022_meeting_place_first_person_is_never_offered() {
        // BGA restriction (recorded in data/bga-card-specs/C022.json): a
        // first person placed on MeetingPlace cannot be moved, so no
        // offer is created at all.
        let mut game = opening(3);
        until_active(&mut game, 0);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .unwrap();
        until_active(&mut game, 0);
        let transition = play_c022(&mut game, Space::MajorImprovement);
        assert!(
            !matches!(transition, Transition::Paused(_)),
            "no C022 offer from MeetingPlace"
        );
    }

    #[test]
    fn c022_headless_default_declines() {
        let mut game = opening(2);
        until_active(&mut game, 0);
        let transition = play_c022(&mut game, Space::MajorImprovement);
        let Transition::Paused(offer) = transition else {
            panic!("C022 offer should pause the play");
        };
        assert!(offer.is_c022_offer());
        assert_eq!(
            offer.headless_default_resolution(),
            Some(PendingResolution::Custom {
                payload: json!({"confirmed": false}),
            })
        );
        assert!(matches!(
            offer.kind.default_resolution(),
            Some(PendingResolution::Custom { .. })
        ));
    }

    #[test]
    fn c022_cannot_play_without_reed() {
        let mut game = opening(2);
        game.public.players[0].supply.reed = 0;
        let set = card_set_for_game(2, true);
        let definition = set.definition(CARD).unwrap();
        assert!(
            !can_play(&set, definition, &game.public.players[0], 1, 0),
            "C022 unplayable without a reed"
        );
    }
}
