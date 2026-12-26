// A092 養父母 (Adoptive Parents) - per-card definition (Issue #3339).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (authoritative source for this issue: the ledger
// `card_text` in data/bga-card-base-ledger.csv row A092):
//   「食料1を払えば、このラウンドで増えた新しい家族1人もアクションを行える。その場合、新しい家族は新生児に含めない。」
// That is: paying 1 food lets one new family member gained this round take
// an action, and that member does not count as a newborn. Occupation, no
// play cost, no prerequisite, 0 printed points, played area.
//
// Mechanism:
// - `CardEffect::AdoptNewbornPayToActSameRound { food_cost: 1 }` rides the
//   owner's own after-worker step. The engine hook
//   `Game::a092_adopt_newborn_offer` opens the optional decision at the
//   tail of `apply_post_work_card_effects` (`PostWorkMode::Commit`), i.e.
//   after the family-growth action resolved and before the placement
//   commits (`ChainStep::FinishPlacement`) -- the D093 shape. The offer
//   opens only when the newborn count rose on THIS placement (compared
//   against the pre-action player snapshot) and the owner can pay 1 food.
// - Accepting pays the 1 food, clears one newborn flag (the member now
//   requires the adult 2-food rate at this round's harvest feeding),
//   expands the round quota by one and queues an immediate repeat turn
//   for the owner through `immediate_extra_worker_player`, so the member
//   places again inside the same work phase. The quota expansion uses the
//   `PublicState::granted_persons` bound (`quota <= family + granted`),
//   so every validator invariant stays exact. Declining keeps the
//   newborn flag (1 food at harvest) and spends nothing; the one-shot
//   headless path declines by default (`pending.rs`).
// - The generic dispatch never resolves the effect: `card_events::conditions`
//   answers `false`, `resolve_effect` routes it to `resolve_after_worker`,
//   which only no-ops it, and both legacy projections (the on-play
//   projection in `cards::apply_on_play_with_receipts` and `card_events::legacy`)
//   list it as an explicit no-op. The registry still indexes the variant
//   under `EventKind::WorkerPlaced` through its `card_effect_meta` row.
//
// Rule sources (docs/rule-decisions.md 2026-12-04 A092 entry): the official
// Lookout Revised Edition rulebook p.3 (the A092 card text), confirmed by
// the unofficial Compendium v4.1 A092 entry and BGA bug report #48234 on
// same-round offspring activation timing. The former spec gap -- the
// missing per-member action-window foundation -- is closed by this wiring:
// the newborn flag, the 1-food payment window (right after the growth
// placement, before it commits) and the extra same-round placement are
// now a formal engine contract pinned by the tests below.
//
// Spec: data/bga-card-specs/A092.json; contract cases:
// data/bga-card-tests/A092.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for A092 養父母 (Adoptive Parents).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area.
/// The printed 1-food same-round adoption is resolved by the engine's
/// inline post-work offer (see the file header).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AdoptNewbornPayToActSameRound { food_cost: 1 }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::pending::Transition;
    use crate::hints::feeding_hints;
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution};

    const CARD: &str = "A092";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A092.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A092.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a092_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the card has no play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AdoptNewbornPayToActSameRound { food_cost: 1 }]
        );
    }

    #[test]
    fn a092_spec_and_contract_describe_the_one_food_adoption() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A092 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "養父母");
        assert_eq!(spec["identity"]["name_en"], "Adoptive Parents");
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
        assert_eq!(effect["conditions"][0]["predicate"], "family_grown_this_round");
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(
            effect["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 1 })
        );
        assert_eq!(effect["steps"][1]["operation"], "grant_action");
        assert_eq!(effect["steps"][1]["params"]["counts_as_newborn"], false);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_family_growth_this_round");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([]),
            "the engine foundation gap is closed by the post-work offer wiring"
        );

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("A092 contract");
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
        assert_eq!(cases, spec_ids, "the spec and the contract list the same cases");
        assert_eq!(
            cases,
            vec![
                "A092-normal",
                "A092-not-triggered",
                "A092-boundary",
                "A092-decline",
            ]
        );
        // A092-normal: 1 food buys the same-round action and newborn removal.
        let normal = &contract["cases"][0];
        assert_eq!(normal["setup"]["owner_food"], 2);
        assert_eq!(
            normal["expected"],
            serde_json::json!({
                "owner_food_delta": -1,
                "member_acts_this_round": true,
                "counts_as_newborn": false
            })
        );
        // A092-not-triggered: without the card the newborn rule applies.
        let not_triggered = &contract["cases"][1];
        assert_eq!(not_triggered["expected"]["member_acts_this_round"], false);
        assert_eq!(not_triggered["expected"]["counts_as_newborn"], true);
        // A092-boundary: 0 food means the early action is not offered.
        let boundary = &contract["cases"][2];
        assert_eq!(boundary["setup"]["owner_food"], 0);
        assert_eq!(boundary["expected"]["member_acts_this_round"], false);
        assert_eq!(boundary["expected"]["counts_as_newborn"], true);
    }

    #[test]
    fn a092_effect_meta_is_registered() {
        let meta = effect_meta(&card_definition().effects[0]);
        assert_eq!(meta.phase, TriggerPhase::After);
        assert_eq!(meta.tag, "adopt_newborn_pay_to_act_same_round");
    }

    #[test]
    fn a092_is_collected_and_reaches_the_game_card_sets() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect A092 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A092 must join the game card set");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
            assert_eq!(
                card.effects,
                vec![CardEffect::AdoptNewbornPayToActSameRound { food_cost: 1 }]
            );
        }
    }

    // ---------------- engine flow ----------------

    /// Two-player card-enabled game where seat 0 already owns the played A092
    /// (or not, when `with_card` is false), holds `food` food and has one
    /// free room for the newborn gained on the Family Growth action. A092 is
    /// removed from the dealt hands and the undealt pile first so the seed's
    /// deal keeps its untouched composition (the D093 fixture pattern).
    /// `Game::with_cards` already opens round 1, so the fixture only pins
    /// the seat order: seat 0 moves first.
    fn game_with_a092(seed: u64, food: u32, with_card: bool) -> Game {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
        )
        .expect("valid card-enabled game");
        // With the card: take A092 out of the deal and put it on the
        // owner's played area. Without it: leave the deal untouched, so the
        // card partition stays exact (validate rejects a card that is in no
        // zone with "card partition is missing an implemented card").
        if with_card {
            for hand in game.cards.hands.iter_mut() {
                hand.retain(|id| id != CARD);
            }
            game.cards.undealt.retain(|id| id != CARD);
        }
        game.public.start_player = 0;
        game.public.active_player = 0;
        // The growth spaces only join the board once their round card is
        // revealed (`space_pool` extends the revealed cards). Reveal the
        // stage-order prefix through FamilyGrowthWithRoom (the D150 fixture
        // pattern) so `revealed.len() == round` and the revealed/hidden
        // partition stay exact: `Game::validate` rejects any mismatch with
        // "round/revealed count mismatch".
        for round_card in crate::model::RoundCard::ALL {
            if !game.public.revealed.contains(&round_card) {
                game.public.revealed.push(round_card);
            }
            if round_card == crate::model::RoundCard::FamilyGrowthWithRoom {
                break;
            }
        }
        game.hidden_round_deck
            .retain(|card| !game.public.revealed.contains(card));
        game.public.round = game.public.revealed.len() as u8;
        assert_eq!(
            game.public.revealed.len(),
            usize::from(game.public.round),
            "the fixture keeps revealed.len() == round"
        );
        assert_eq!(
            game.public.round, 5,
            "the reveal prefix through FamilyGrowthWithRoom is stage 2 (round 5)"
        );
        assert_eq!(game.public.active_player, 0, "seat 0 starts the work phase");
        let owner = &mut game.public.players[0];
        if with_card {
            owner.played_cards.push(CARD.to_owned());
        }
        // One free room: the growth action may proceed and the adopted
        // member may also act later this round.
        owner.house = crate::model::House::Wood;
        owner.extra_housing = owner.extra_housing.saturating_add(1);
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

    fn resolve_confirmed(game: &mut Game, confirmed: bool) -> Result<Transition, String> {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": confirmed }),
        })
    }

    fn assert_no_a092_offer(transition: &Transition, what: &str) {
        if let Transition::Paused(decision) = transition {
            assert!(
                !decision.is_a092_adopt_newborn_offer(),
                "A092 must not offer its payment {what}"
            );
        }
    }

    /// Seat 0 takes Family Growth (gaining the round's newcomer) and the
    /// printed offer opens: 1 food buys the same-round action.
    fn open_a092_offer(game: &mut Game) -> Box<PendingDecision> {
        match place(game, Space::FamilyGrowthWithRoom) {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("A092 must offer its printed optional payment"),
        }
    }

    /// A092-normal (offer half): after the growth action the engine offers
    /// paying 1 food, and the growth placement has not committed yet
    /// (the FinishPlacement pause).
    #[test]
    fn a092_offers_the_one_food_payment_after_family_growth() {
        let mut game = game_with_a092(3391, 2, true);
        let decision = open_a092_offer(&mut game);

        assert_eq!(decision.player, 0);
        match &decision.kind {
            PendingKind::Custom { source_card, payload } => {
                assert_eq!(source_card, CARD);
                assert_eq!(payload["type"], "a092_adopt_newborn");
                assert_eq!(payload["food_cost"], 1);
            }
            other => panic!("unexpected A092 decision kind: {other:?}"),
        }
        assert!(
            !game.public.used.contains(&Space::FamilyGrowthWithRoom),
            "the paused placement commits after the answer (FinishPlacement)"
        );
        assert_eq!(
            game.public.players[0].newborns, 1,
            "the newcomer is on the board as a newborn while the offer is open"
        );
        assert_eq!(
            feeding_hints(&game.public.players[0]).owed_food, 5,
            "2 adults * 2 + 1 newborn * 1 - the newborn rate applies before adoption"
        );
    }

    /// A092-normal: accepting pays 1 food, clears the newborn flag, expands
    /// the round quota by one and gives the owner an immediate repeat turn,
    /// so the adopted member acts this same round.
    #[test]
    fn a092_accepting_pays_one_food_and_the_new_member_acts() {
        let mut game = game_with_a092(3392, 2, true);
        let decision = open_a092_offer(&mut game);
        assert!(decision.is_a092_adopt_newborn_offer());

        let transition =
            resolve_confirmed(&mut game, true).expect("paying 1 food must succeed");

        assert_eq!(transition, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 3, "the growth itself stands");
        assert_eq!(owner.newborns, 0, "the adopted member is not a newborn");
        assert_eq!(owner.supply.food, 1, "2 - 1 printed food");
        assert_eq!(
            game.public.work_quota[0], 3,
            "the round quota expands by the adopted placement"
        );
        assert_eq!(
            game.public.workers_placed[0], 1,
            "only the growth placement is on the board so far"
        );
        assert_eq!(
            game.public.active_player, 0,
            "the adopted member acts immediately in the same round"
        );
        assert_eq!(
            feeding_hints(owner).owed_food, 6,
            "3 members at the adult rate: the adopted member requires 2 food"
        );
        assert!(!game.has_pending());
        game.validate()
            .expect("valid game state after the adoption");

        // The adopted member really places a worker this round.
        assert_eq!(place(&mut game, Space::Forest), Transition::Completed);
        assert_eq!(&game.public.workers_placed, &[2, 0]);
        assert_eq!(game.public.active_player, 1);
        game.validate()
            .expect("valid game state after the adopted placement");
    }

    /// A092-decline / A092-not-triggered (decline half): declining the printed
    /// 「〜できる」 changes nothing -- no food is spent, the member stays a
    /// newborn and no extra placement is granted.
    #[test]
    fn a092_declining_keeps_the_newborn_and_spends_nothing() {
        let mut game = game_with_a092(3393, 2, true);
        let decision = open_a092_offer(&mut game);
        assert!(decision.is_a092_adopt_newborn_offer());

        let transition =
            resolve_confirmed(&mut game, false).expect("declining must succeed");

        assert_eq!(transition, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.family, 3);
        assert_eq!(owner.newborns, 1, "the member still counts as a newborn");
        assert_eq!(owner.supply.food, 2, "declining spends nothing");
        assert_eq!(game.public.work_quota[0], 2, "no extra placement is granted");
        assert_eq!(
            feeding_hints(owner).owed_food, 5,
            "2 adults * 2 + 1 newborn * 1"
        );
        assert_eq!(game.public.active_player, 1);
        game.validate().expect("valid game state after the decline");
    }

    /// A092-boundary: with 0 food the payment is impossible, so the engine
    /// never opens the decision and the growth completes normally.
    #[test]
    fn a092_without_food_never_offers() {
        let mut game = game_with_a092(3394, 0, true);

        let transition = place(&mut game, Space::FamilyGrowthWithRoom);

        assert_eq!(
            transition,
            Transition::Completed,
            "the effect is unusable without 1 food"
        );
        assert_no_a092_offer(&transition, "without the printed food");
        assert!(!game.has_pending());
        let owner = &game.public.players[0];
        assert_eq!(owner.newborns, 1);
        assert_eq!(owner.supply.food, 0);
        game.validate().expect("valid game state without the food");
    }

    /// A092-not-triggered: without the card the normal newborn rule applies --
    /// the growth grants no same-round action and no extra quota.
    #[test]
    fn a092_without_the_card_the_newborn_stays_dormant() {
        let mut game = game_with_a092(3395, 2, false);

        let transition = place(&mut game, Space::FamilyGrowthWithRoom);

        assert_eq!(transition, Transition::Completed);
        assert_no_a092_offer(&transition, "without the card");
        assert!(!game.has_pending());
        let owner = &game.public.players[0];
        assert_eq!((owner.family, owner.newborns), (3, 1));
        assert_eq!(owner.supply.food, 2);
        assert_eq!(game.public.work_quota[0], 2);
        assert_eq!(game.public.active_player, 1);
        game.validate().expect("valid game state without the card");
    }

    /// A092 only fires on the round's new member: a non-growth placement by
    /// the owner (even with a newborn already on the books) never opens the
    /// offer, because the newborn delta of that placement is zero.
    #[test]
    fn a092_does_not_offer_on_non_growth_placements() {
        let mut game = game_with_a092(3396, 2, true);
        // A newborn already gained this round (e.g. by an earlier growth the
        // owner declined to adopt): the next placement must stay silent.
        game.public.players[0].newborns = 1;

        let transition = place(&mut game, Space::Forest);

        assert_eq!(transition, Transition::Completed);
        assert_no_a092_offer(&transition, "on a non-growth placement");
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, 2);
        game.validate().expect("valid game state after a plain placement");
    }

    /// The one-shot headless path (`Game::apply`) resolves the printed
    /// optional with its decline default: no food is spent, the newborn
    /// flag stands and the simulation never stalls on the decision.
    #[test]
    fn a092_headless_path_declines_by_default() {
        let mut game = game_with_a092(3397, 2, true);

        headless_place(&mut game, Space::FamilyGrowthWithRoom);

        let owner = &game.public.players[0];
        assert_eq!((owner.family, owner.newborns), (3, 1));
        assert_eq!(owner.supply.food, 2, "the headless default spends nothing");
        assert_eq!(game.public.work_quota[0], 2);
        assert!(!game.has_pending());
        game.validate().expect("valid game state on the headless path");
    }
}
