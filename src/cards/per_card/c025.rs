// C025 - per-card definition (Issue #3454).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row C025 `card_text`, the
// authoritative transcription):
//   In the work phase, if your last action space used is an accumulation
//   space, immediately afterwards gain a "Bake Bread" action.
//
// Identity (ledger row + data/bga-card-specs/C025.json): minor improvement,
// cost wood:2, no prerequisite, 1 printed point, played-area destination,
// eligible at 2/3/4 players.
//
// Sources: the ledger card_text is the primary source. Cross-checks recorded
// in the spec JSON are secondary/non-official (third-party BGA wiki page
// p=3064, Unofficial Compendium v4.1 C025 entry, BGA bug #87102 reply that
// the standard Bake Bread action requires a baking improvement). No
// Lookout-issued ruling specific to C025 was located; the reading below
// follows the printed text plus those secondary cross-checks.
//
// Mechanism: the new `CardEffect::AfterLastAccumulationSpaceBakeBread`
// variant. The condition scan (`worker_condition_holds`) requires both
// `worker_is_last` (the engine's after-worker hook computes it against the
// owner's work quota, gated on the owner history snapshot) and
// `Space::is_accumulation_space` (player-count/cards aware; MeetingPlace
// excluded in the Revised Edition card game, animal markets included).
// The executor reuses the shared `handle_after_worker_space_bake_bread`
// handler (the A024/B025 shape) and stamps the engine's `worker_is_last`
// verdict into the pending context. That stamp is the last-worker half of
// the C025-specific source proof checked by
// `registered_legacy_bake_pending`, which binds this pending to the
// canonical Web route (farmland_bake offer for the human owner, typed
// pre-harvest preview, headless default for CPU seats) exactly like the
// A024/B025 legacy bake offers. The offer is created only when the owner
// can actually bake (grain in supply plus a baking improvement), so an
// owner who cannot bake gets no meaningless decision.
//
// Spec note: data/bga-card-specs/C025.json records this reading as resolved
// rule semantics with two unregistered vocabulary items
// (`worker_placement_ordinal(n='last', scope='owner')` and the
// `any_accumulation_space` selector). Both are now expressed natively by
// the engine predicates above.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C025".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 1,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::AfterLastAccumulationSpaceBakeBread],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::engine::{
        action_grant_tests::{draft, take},
        Action, Detail,
    };
    use crate::model::{Game, Improvement, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    #[test]
    fn definition_and_pool() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition("C025").unwrap();
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 2)]);
            assert_eq!(card.points, 1);
            assert_eq!(card.effects, card_definition().effects);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    fn setup(players: usize, owner: usize, grain: u32, fireplace: bool) -> Game {
        let mut game = draft("C025", players);
        game.cards.hands[0].retain(|id| id != "C025");
        game.cards.hands[1].retain(|id| id != "C025");
        game.public.players[owner].played_cards.push("C025".into());
        if fireplace {
            game.public.improvement_market.retain(|i| *i != Improvement::Fireplace2);
            game.public.players[owner].improvements.push(Improvement::Fireplace2);
        }
        game.public.players[owner].supply.grain = grain;
        game
    }

    // Round 1, 2 players, each with 2 workers: placement order is
    // P0(1), P1(1), P0(2=last), P1(2=last).
    fn expect_bake_offer(game: &mut Game, space: Space, transition: Transition) {
        let Transition::Paused(pending) = transition else {
            panic!("expected bake offer after {space:?}");
        };
        assert_eq!(pending.player, 0);
        assert!(
            matches!(pending.kind, PendingKind::BakeBread { ref source_card, trigger_space, .. } if source_card == "C025" && trigger_space == space)
        );
        // The executor stamps the last-worker proof the canonical Web
        // route is bound to (see `registered_legacy_bake_pending`).
        assert_eq!(pending.context["worker_is_last"], serde_json::json!(true));
        let _ = game;
    }

    #[test]
    fn last_accumulation_space_offers_optional_baking() {
        for confirmed in [true, false] {
            let mut game = setup(2, 0, 1, true);
            take(&mut game, Space::DayLaborer); // P0 worker 1 of 2 (not last)
            assert!(game.pending.is_none(), "no offer: not the last worker");
            take(&mut game, Space::Fishing); // P1 worker 1 of 2
            let transition = game.apply_with_decisions(Action { space: Space::Forest, detail: Detail::None }).unwrap();
            expect_bake_offer(&mut game, Space::Forest, transition);
            let food = game.public.players[0].supply.food;
            game.resolve_pending_and_resume(PendingResolution::BakeBread { confirmed }).unwrap();
            let supply = &game.public.players[0].supply;
            assert_eq!((supply.grain, supply.food), if confirmed { (0, food + 2) } else { (1, food) });
        }
    }

    #[test]
    fn registered_legacy_recognition_requires_genuine_proof() {
        use crate::baking_capability::registered_legacy_bake_pending;

        let mut game = setup(2, 0, 1, true);
        take(&mut game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        let transition = game.apply_with_decisions(Action { space: Space::Forest, detail: Detail::None }).unwrap();
        let Transition::Paused(pending) = transition else {
            panic!("expected C025 bake offer");
        };
        // A major oven only (no registered minor slot): the C025 source
        // proof still binds the canonical route, because C025 has no
        // Farmland-triggered generic offer to fall back on.
        assert!(registered_legacy_bake_pending(&game, &pending));

        // Forged last-worker proof: recognition must fail closed.
        let mut forged = game.clone();
        forged.pending_mut().unwrap().context["worker_is_last"] = serde_json::json!(false);
        assert!(!registered_legacy_bake_pending(&forged, forged.pending().unwrap()));

        // Forged non-accumulation trigger space: recognition must fail.
        let mut forged = game.clone();
        forged.pending_mut().unwrap().kind = PendingKind::BakeBread {
            source_card: "C025".into(),
            trigger_space: Space::DayLaborer,
        };
        assert!(!registered_legacy_bake_pending(&forged, forged.pending().unwrap()));

        // Held typed route (bake-exchange card C061 played) with a physical
        // oven: the executor's can_bake_bread gate creates this pending, so
        // recognition must accept it even though can_open_typed_bake_grant
        // is false; resolution then falls back to the physical max bake.
        // Regression test for the independent-review P1 on PR #4366.
        let mut held_game = setup(2, 0, 1, true);
        held_game.public.players[0].played_cards.push("C061".into());
        assert!(
            !crate::baking_capability::can_open_typed_bake_grant(
                held_game.card_set.card_set(),
                &held_game.public.players[0],
            ),
            "precondition: C061 must hold the typed route closed"
        );
        take(&mut held_game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut held_game, Space::Fishing); // P1 worker 1 of 2
        let held_transition = held_game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(held_pending) = held_transition else {
            panic!("expected C025 bake offer with held typed route");
        };
        assert!(registered_legacy_bake_pending(&held_game, &held_pending));
    }

    #[test]
    fn non_last_accumulation_space_does_not_offer() {
        let mut game = setup(2, 0, 1, true);
        take(&mut game, Space::Forest); // P0 worker 1 of 2 (not last)
        assert!(game.pending.is_none(), "accumulation space but not last: no offer");
    }

    #[test]
    fn last_non_accumulation_space_does_not_offer() {
        let mut game = setup(2, 0, 1, true);
        take(&mut game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        take(&mut game, Space::GrainSeeds); // P0 worker 2 of 2 (last, not accumulation)
        assert!(game.pending.is_none(), "last but not accumulation: no offer");
    }

    #[test]
    fn unplayed_and_non_owner_and_unable_to_bake_do_not_offer() {
        // Not played at all: the owner's last accumulation space resolves
        // without an offer.
        let mut game = draft("C025", 2);
        game.cards.hands[0].retain(|id| id != "C025");
        game.public.improvement_market.retain(|i| *i != Improvement::Fireplace2);
        game.public.players[0].improvements.push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::Fishing);
        take(&mut game, Space::Forest);
        assert!(game.pending.is_none(), "C025 not played: no offer");

        // Owned by P1: P0's last accumulation space does not offer to P0.
        let mut game = setup(2, 1, 1, true);
        take(&mut game, Space::DayLaborer); // P0 worker 1 of 2
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        take(&mut game, Space::Forest); // P0 worker 2 of 2 (last, not owner)
        assert!(game.pending.is_none(), "owner is the other seat: no offer for P0");

        // Owner cannot bake (no grain / no baking improvement): no offer,
        // and the placement resolves normally.
        for (grain, fireplace) in [(0, true), (1, false)] {
            let mut game = setup(2, 0, grain, fireplace);
            take(&mut game, Space::DayLaborer);
            take(&mut game, Space::Fishing);
            game.apply(Action { space: Space::Forest, detail: Detail::None }).unwrap();
            assert!(game.pending.is_none(), "cannot bake: no pending offer");
        }
    }

    #[test]
    fn real_play_then_headless_last_forest_bakes_once_and_save_roundtrips() {
        let mut game = draft("C025", 2);
        // Fixture prerequisites are set before the first recorded event, so
        // the save below starts from exactly this state.
        game.public.players[0].supply.wood = 2;
        game.public.improvement_market.retain(|i| *i != Improvement::Fireplace2);
        game.public.players[0].improvements.push(Improvement::Fireplace2);
        game.public.players[0].supply.grain = 1;
        let wood_before = game.public.players[0].supply.wood;
        // Play C025 through the normal improvement path at MeetingPlace,
        // paying its printed wood:2 cost.
        game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: "C025".into() } }).unwrap();
        assert!(game.public.players[0].played_cards.iter().any(|id| id == "C025"));
        assert_eq!(game.public.players[0].supply.wood, wood_before - 2);
        // P0 already used worker 1 to play the minor; P1 takes, then P0's
        // remaining (last) worker takes Forest headlessly.
        take(&mut game, Space::Fishing); // P1 worker 1 of 2
        let food = game.public.players[0].supply.food;
        game.apply(Action { space: Space::Forest, detail: Detail::None }).unwrap();
        assert!(game.pending.is_none());
        let supply = &game.public.players[0].supply;
        assert_eq!((supply.grain, supply.food), (0, food + 2));
        // Fixture edits (extra improvement in hand, grain/wood top-ups)
        // precede the first recorded event, so organic event replay from
        // the prestate cannot reconstruct them; the save round-trip is the
        // honest check here (full canonical save/replay is covered by the
        // Web tests for the round-7 pre-harvest route).
        let saved = game.save_json().expect("save");
        let restored = serde_json::from_str::<Game>(&saved).expect("deserialize the save");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
