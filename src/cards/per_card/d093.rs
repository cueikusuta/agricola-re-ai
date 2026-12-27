// D093 羊調査員 (Sheep Inspector) - per-card definition (Issue #3458).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, authoritative):
//   各労働フェイズに1回、人物のアクションを完了した後で、羊1と食料2を払って
//   すでに配置している他の人物を家に戻すことができる。
//
// Cost: none (ledger `cost` empty, spec play.cost []), no prerequisite, 0
// printed points, eligible in 2/3/4-player games, stays in the played area
// (spec post_play destination `played_area`).
//
// Mechanism:
// - `CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { sheep_cost: 1,
//   food_cost: 2 }` rides the owner's own after-worker step. The engine hook
//   `Game::d093_return_placed_person_home_offer` opens the optional decision at
//   the tail of `apply_post_work_card_effects` (`PostWorkMode::Commit`), i.e.
//   after the owner completed one of their own people's actions and before the
//   placement commits (`ChainStep::FinishPlacement`).
// - Accepting pays the printed cost (1 sheep from the farm via
//   `remove_animals_from_any_location`, 2 food from supply) and returns the
//   chosen person home through `retrieve_worker_mid_round` with
//   `ReturnHomeSpacePolicy::VacateSpace`, which also decrements
//   `public.workers_placed`, so that person is placeable again in the same work
//   phase. The official Lookout "15 Years of Agricola" appendix states that an
//   action space whose last person leaves during the work phase counts as
//   unoccupied again (recorded in the PR body; the engine's older
//   `KeepBlocked` cards are unchanged).
// - The Meeting Place is never offered: the same appendix keeps that space at
//   one person per round and forbids any card effect from reopening it, which
//   matches `can_retrieve_worker_from(.., allow_meeting_place = false)`.
// - 「各労働フェイズに1回」 is enforced by
//   `public.card_uses["D093:once_per_work_phase:<player>"]`, recorded on
//   acceptance only. A round holds exactly one work phase (the ledger is
//   cleared at round start), so the spec's `frequency: once_per_round` is the
//   same period as the printed 「各労働フェイズに1回」.
// - The generic dispatch never resolves the effect: `card_events::conditions`
//   answers `false`, `resolve_effect` routes it to `resolve_after_worker`,
//   which only no-ops it, and both legacy projections (the on-play projection
//   in `cards::apply_on_play_with_receipts` and `card_events::legacy`) list it
//   as an explicit no-op. The registry still indexes the variant under
//   `EventKind::WorkerPlaced` through its `card_effect_meta` row.
//
// Known boundary (recorded, not guessed): the offer opens only on the normal
// work-action path. Placements granted by other cards
// (`undeployed_person_ops::deploy_undeployed_person`) call the post-work hook in
// non-pausing mode and skip every pause-based offer (B094 ships with the same
// boundary), so D093 stays dormant there.
//
// Sources: ledger row D093 in `data/bga-card-base-ledger.csv`, spec
// `data/bga-card-specs/D093.json` (BGA card wiki ja/en cross-check), test
// contract `data/bga-card-tests/D093.json`, and the official Lookout
// "15 Years of Agricola" anniversary appendix (space-reopening rule).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for D093 羊調査員 (Sheep Inspector).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D093".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerOptionalReturnPlacedPersonHome {
            sheep_cost: 1,
            food_cost: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Space};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};

    const CARD: &str = "D093";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D093.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D093.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d093_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the card has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerOptionalReturnPlacedPersonHome {
                sheep_cost: 1,
                food_cost: 2,
            }]
        );
    }

    #[test]
    fn d093_spec_and_contract_describe_the_optional_payment() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D093 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "羊調査員");
        assert_eq!(spec["identity"]["name_en"], "Sheep Inspector");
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
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["optional"], true);
        // A round holds exactly one work phase, so the spec's per-round period
        // is the printed 「各労働フェイズに1回」.
        assert_eq!(effect["frequency"], "once_per_round");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(effect["steps"][0]["params"]["kind"], "choice");
        let option = &effect["steps"][0]["params"]["options"][0];
        assert_eq!(option["action"], "return_placed_person_home");
        assert_eq!(option["cost"], serde_json::json!({ "sheep": 1, "food": 2 }));

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("D093 contract");
        let cases: Vec<&str> = contract["cases"]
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
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec![
                "D093-return-person-pay-cost",
                "D093-cannot-pay-cost",
                "D093-once-per-work-phase",
            ]
        );

        // D093-return-person-pay-cost: 1 sheep + 2 food buys one placement back.
        let pay = &contract["cases"][0];
        assert_eq!(pay["setup"]["sheep"], 1);
        assert_eq!(pay["setup"]["food"], 2);
        assert_eq!(
            pay["expected"],
            serde_json::json!({
                "person_returned": true,
                "people_placed_delta": -1,
                "sheep_delta": -1,
                "food_delta": -2,
            })
        );
        // D093-cannot-pay-cost: without the printed cost the effect is unusable.
        let cannot_pay = &contract["cases"][1];
        assert_eq!(cannot_pay["setup"]["sheep"], 0);
        assert_eq!(cannot_pay["expected"]["person_returned"], false);
        assert_eq!(cannot_pay["expected"]["reason"], "insufficient resources");
        // D093-once-per-work-phase: the second attempt in the same phase is
        // refused.
        let once = &contract["cases"][2];
        assert_eq!(once["expected"]["first_use_allowed"], true);
        assert_eq!(once["expected"]["second_use_allowed"], false);
    }

    #[test]
    fn d093_effect_meta_is_registered() {
        let meta = effect_meta(&card_definition().effects[0]);
        assert_eq!(meta.phase, TriggerPhase::After);
        assert_eq!(meta.tag, "after_worker_optional_return_placed_person_home");
    }

    #[test]
    fn d093_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D093 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D093 must join the game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    // ---------------- engine flow ----------------

    /// Two-player card-enabled game where seat 0 already owns the played D093,
    /// keeps `sheep` sheep on the farm (0 or 1, the printed cost is 1) and holds
    /// `food` food. D093 is removed from the dealt hands and the undealt pile
    /// first so the seed's deal keeps its untouched composition (the D021/A048
    /// fixture pattern). Round 1 has no harvest, so the sheep and the food
    /// survive the whole work phase.
    fn game_with_d093(seed: u64, sheep: u32, food: u32) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("valid card-enabled game");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        // `Game::with_cards` already opens round 1: `from_card_state` ends with
        // `start_round`, which fills the accumulations, clears `used` and sets
        // the work quota, so the fixture must not start a second round. It only
        // pins the seat order, because the scenario needs the card's owner to
        // move first (`start_player` is drawn from the seed).
        game.public.start_player = 0;
        game.public.active_player = 0;
        assert_eq!(game.public.round, 1, "with_cards already opened round 1");
        assert_eq!(game.public.active_player, 0, "seat 0 starts the work phase");
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        if sheep > 0 {
            // A pet is the simplest farm location; the shared removal helper
            // `remove_animals_from_any_location` covers it.
            owner.pet = Some(Animal::Sheep);
        }
        owner.supply.food = food;
        game
    }

    fn place(game: &mut Game, space: Space) -> Transition {
        game.apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|error| panic!("placing on {space:?} must succeed: {error}"))
    }

    fn headless_place(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap_or_else(|error| panic!("headless {space:?} must succeed: {error}"));
    }

    fn resolve_space(game: &mut Game, space: serde_json::Value) -> Result<Transition, String> {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "space": space }),
        })
    }

    fn assert_no_d093_offer(transition: &Transition, what: &str) {
        if let Transition::Paused(decision) = transition {
            assert!(
                !decision.is_d093_return_placed_person_home_offer(),
                "D093 must not offer its payment {what}"
            );
        }
    }

    /// Seat 0 on the Forest, seat 1 on the Clay Pit, then seat 0 on the Reed
    /// Bank: the owner's second placement of the round is the one whose
    /// after-worker hook may open the D093 offer, with the Forest person as the
    /// only returnable candidate.
    fn open_d093_offer(game: &mut Game) -> Box<PendingDecision> {
        assert_eq!(place(game, Space::Forest), Transition::Completed);
        assert_eq!(game.public.active_player, 1);
        assert_eq!(place(game, Space::ClayPit), Transition::Completed);
        assert_eq!(game.public.active_player, 0);
        match place(game, Space::ReedBank) {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("D093 must offer its printed optional payment"),
        }
    }

    /// D093-return-person-pay-cost (offer half): after the owner completes an
    /// action, the engine offers the printed 「羊1と食料2」 payment and names the
    /// owner's other placed person as the only candidate.
    #[test]
    fn d093_offers_the_optional_payment_after_an_own_action() {
        let mut game = game_with_d093(9351, 1, 4);
        let decision = open_d093_offer(&mut game);

        assert_eq!(decision.player, 0);
        match &decision.kind {
            PendingKind::Custom { source_card, payload } => {
                assert_eq!(source_card, CARD);
                assert_eq!(payload["type"], "d093_return_placed_person_home");
                assert_eq!(payload["sheep_cost"], 1);
                assert_eq!(payload["food_cost"], 2);
                assert_eq!(payload["candidates"], serde_json::json!(["forest"]));
            }
            other => panic!("unexpected D093 decision kind: {other:?}"),
        }
        assert!(
            !game.public.used.contains(&Space::ReedBank),
            "the paused placement commits after the answer (FinishPlacement)"
        );
        assert_eq!(
            game.public.workers_placed[0], 1,
            "only the earlier Forest placement is on the board"
        );
    }

    /// D093-return-person-pay-cost: accepting pays 1 sheep and 2 food, returns
    /// the chosen person home (`workers_placed` drops by one) and reopens the
    /// vacated space, so the owner may place that person again in the same work
    /// phase.
    #[test]
    fn d093_accepting_pays_the_printed_cost_and_reopens_the_space() {
        let mut game = game_with_d093(9352, 1, 4);
        let decision = open_d093_offer(&mut game);
        assert!(decision.is_d093_return_placed_person_home_offer());
        let food_before = game.public.players[0].supply.food;
        let sheep_before = game.public.players[0].animal_count(Animal::Sheep);

        let transition = resolve_space(&mut game, serde_json::json!("forest"))
            .expect("paying 1 sheep and 2 food must succeed");

        assert_eq!(transition, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.food,
            food_before - 2,
            "the printed cost takes 2 food"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            sheep_before - 1,
            "the printed cost takes 1 sheep from the farm"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            0,
            "the single farmed sheep paid for the placement"
        );
        assert_eq!(
            game.public.workers_placed[0], 1,
            "the returned person is placeable again (the Reed Bank person stays)"
        );
        assert!(
            !game.public.used.contains(&Space::Forest),
            "the space whose last person left counts as unoccupied again"
        );
        assert!(
            game.available_spaces().contains(&Space::Forest),
            "the reopened space is available for a new placement"
        );
        assert_eq!(
            game.public.card_uses.get("D093:once_per_work_phase:0"),
            Some(&1),
            "the once-per-work-phase cap is recorded on acceptance"
        );
        assert!(!game.has_pending());
        game.validate().expect("valid game state after the payment");
    }

    /// Declining the printed 「〜できる」 changes nothing and does not consume
    /// the once-per-work-phase budget.
    #[test]
    fn d093_declining_keeps_the_state_and_the_budget() {
        let mut game = game_with_d093(9353, 1, 4);
        let decision = open_d093_offer(&mut game);
        assert!(decision.is_d093_return_placed_person_home_offer());
        let food_before = game.public.players[0].supply.food;
        let sheep_before = game.public.players[0].animal_count(Animal::Sheep);

        let transition = resolve_space(&mut game, serde_json::Value::Null)
            .expect("declining must succeed");

        assert_eq!(transition, Transition::Completed);
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            sheep_before
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(
            game.public.used.contains(&Space::Forest),
            "a declined payment leaves the earlier placement in place"
        );
        assert!(
            !game.public.card_uses.contains_key("D093:once_per_work_phase:0"),
            "a declined offer is not a use"
        );
        game.validate().expect("valid game state after the decline");
    }

    /// D093-cannot-pay-cost: with 0 sheep the payment is impossible, so the
    /// engine never opens the decision and the action completes normally.
    #[test]
    fn d093_without_the_printed_cost_never_offers() {
        let mut game = game_with_d093(9354, 0, 1);
        assert_eq!(place(&mut game, Space::Forest), Transition::Completed);
        assert_eq!(place(&mut game, Space::ClayPit), Transition::Completed);

        let transition = place(&mut game, Space::ReedBank);

        assert_eq!(
            transition,
            Transition::Completed,
            "the effect is unusable without 1 sheep and 2 food"
        );
        assert_no_d093_offer(&transition, "without the printed cost");
        assert!(!game.has_pending());
        assert_eq!(game.public.workers_placed[0], 2);
        assert_eq!(game.public.players[0].supply.food, 1);
        game.validate().expect("valid game state without the cost");
    }

    /// D093-once-per-work-phase: the second use in the same work phase is
    /// refused even though the cost is still affordable and another placed
    /// person is still on the board.
    #[test]
    fn d093_is_limited_to_once_per_work_phase() {
        let mut game = game_with_d093(9355, 1, 4);
        open_d093_offer(&mut game);
        resolve_space(&mut game, serde_json::json!("forest"))
            .expect("the first use in the work phase must succeed");
        assert_eq!(game.public.card_uses.get("D093:once_per_work_phase:0"), Some(&1));
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 0);
        // A second sheep would not help: the cap is checked before the cost.
        game.public.players[0].pet = Some(Animal::Sheep);
        game.public.players[0].supply.food = 4;

        assert_eq!(game.public.active_player, 1);
        assert_eq!(place(&mut game, Space::Fishing), Transition::Completed);
        assert_eq!(game.public.active_player, 0);
        // The Forest is free again (the returned person's space), and the
        // Reed Bank person would be a legal candidate, but the printed
        // 「各労働フェイズに1回」 is already spent.
        let second = place(&mut game, Space::Forest);
        assert_no_d093_offer(&second, "a second time in the same work phase");
    }

    /// The Meeting Place is never a candidate: the official appendix allows one
    /// person there per round and forbids card effects from reopening it. With
    /// the owner's only other placement on that space the offer stays closed.
    #[test]
    fn d093_never_returns_a_person_from_the_meeting_place() {
        let mut game = game_with_d093(9356, 1, 4);
        assert_eq!(place(&mut game, Space::MeetingPlace), Transition::Completed);
        assert_eq!(place(&mut game, Space::ClayPit), Transition::Completed);

        let transition = place(&mut game, Space::ReedBank);

        assert_no_d093_offer(&transition, "for the Meeting Place");
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(
            game.public.used.contains(&Space::MeetingPlace),
            "the Meeting Place stays used"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Sheep),
            1,
            "an unopened offer pays nothing"
        );
    }

    /// Headless one-shot `apply` cannot represent a pause, so the printed
    /// optional resolves with its deterministic decline default (the B027 /
    /// D027 / A048 precedent) and the action completes without a payment.
    #[test]
    fn d093_headless_apply_declines_the_optional_payment() {
        let mut game = game_with_d093(9357, 1, 4);
        let food_before = game.public.players[0].supply.food;
        headless_place(&mut game, Space::Forest);
        headless_place(&mut game, Space::ClayPit);

        headless_place(&mut game, Space::ReedBank);

        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(!game.public.card_uses.contains_key("D093:once_per_work_phase:0"));
        game.validate().expect("valid game state after the headless decline");
    }

    /// A tampered answer naming a space that was not offered is refused and the
    /// whole decision is rolled back (the person stays placed, nothing is paid).
    #[test]
    fn d093_rejects_a_space_that_was_not_offered() {
        let mut game = game_with_d093(9358, 1, 4);
        open_d093_offer(&mut game);
        let food_before = game.public.players[0].supply.food;

        let result = resolve_space(&mut game, serde_json::json!("clay_pit"));

        assert!(
            matches!(&result, Err(error) if error.contains("was not offered")),
            "only the offered candidates are legal: {result:?}"
        );
        assert!(game.has_pending(), "the decision is still open");
        assert_eq!(game.public.players[0].supply.food, food_before);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 1);
        assert_eq!(game.public.workers_placed[0], 1);
        assert!(
            game.public.used.contains(&Space::Forest),
            "the refused answer returns no person"
        );
    }

    /// The payment is only offered to the card's owner: seat 1 never owns the
    /// played card and its placements open nothing.
    #[test]
    fn d093_does_not_offer_for_other_players() {
        let mut game = game_with_d093(9359, 1, 4);
        // Give seat 1 the same resources so only ownership can distinguish them.
        game.public.players[1].pet = Some(Animal::Sheep);
        game.public.players[1].supply.food = 4;
        assert_eq!(place(&mut game, Space::Forest), Transition::Completed);

        let transition = place(&mut game, Space::ClayPit);

        assert_eq!(transition, Transition::Completed);
        assert_no_d093_offer(&transition, "for a player who does not own the card");
        assert_eq!(game.public.workers_placed[1], 1);
        assert_eq!(game.public.players[1].supply.food, 4);
    }
}
