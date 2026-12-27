// B128 配管工 (Plumber) - per-card definition (Issue #3712).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): each time the owner uses the Major Improvement action
// space, they may afterwards take a Renovate action that costs 2 fewer clay
// (for a wooden house) or 2 fewer stone (for a clay house).
//
// Cost/prerequisite/points agree between the ledger row (no cost, no
// prerequisite, 0 printed points) and data/bga-card-specs/B128.json. The
// ledger's `eligible_2: no` / `eligible_3: yes` / `eligible_4: yes`
// (Consul Dirigens rules sheet) is encoded by the leading
// `MinimumPlayers(3)` prerequisite, the A139/A140 pattern; the spec JSON is
// the same record, so the 2-player deal pool never deals the card. The card
// stays in the owner's played area (spec post_play `played_area`).
//
// Vocabulary: the trigger rides the after-worker route (registry index
// EventKind::WorkerPlaced, src/card_events/conditions.rs, and the dispatch in
// src/card_events/resolve/after_worker.rs). The tail variant
// `CardEffect::AfterWorkerSpaceGrantRenovation` hands the offer to the shared
// card-triggered renovation decision via
// `engine::renovation_offer(..., RenovateCost::MaterialDiscount { amount: 2 },
// None)`: the pause carries `PendingKind::RenovationPayment` /
// `PendingKind::Renovate` with `source_card: "B128"`, and
// `settle_renovation_decision` pays through the canonical
// `renovation_payment`. The discount therefore applies to that single offer
// (house material saturating at zero, reed unchanged), never as a permanent
// modifier on the player.
//
// The ledger and the spec keep `implementation_status: not_started` for this
// wave (the status flip belongs to the ledger-owning batch step, B168
// precedent), so this file changes neither record.
//
// Sources: the ledger row's third-party BGA wiki page
// (https://agricola.cloudfree.jp/?p=3129, JA, checked 2026-11-09) plus the
// English list cross-check; spec review.status is `bga_checked` with no
// unresolved fields. No official Lookout card text was consulted (see the
// spec's review notes), so the printed wording above is the ledger's own
// transcription, not a verified official quotation.
//
// Spec: data/bga-card-specs/B128.json. Test contract:
// data/bga-card-tests/B128.json (B128-normal / B128-declined /
// B128-other-space).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for B128 配管工 (Plumber).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B128".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            // Only 3- and 4-player games deal this card (ledger eligible_2
            // `no`).
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            // 「大きい進歩を使うたびに、その後でレンガ2または石材2安く改築できる。」
            CardEffect::AfterWorkerSpaceGrantRenovation {
                space: Space::MajorImprovement,
                discount: 2,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::card_definition;
    use crate::card_events::dispatch_after_worker;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardDefinition,
        CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination, RenovateCost,
    };
    use crate::model::{Config, Game, House, Player, Space};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution, Transition};
    use crate::registry::{build_default_registry, EventKind};

    const CARD: &str = "B128";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B128.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B128.json"
    ));

    fn b128_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards(),
        }
    }

    /// Drive the production after-worker dispatcher for `actor` using the
    /// given space. `pause` is the dispatcher's pause-permitted flag.
    fn dispatch(
        players: &mut [Player],
        space: Space,
        pause: bool,
    ) -> (Transition, Option<PendingDecision>) {
        let set = b128_set();
        let mut cards = crate::cards::CardState {
            hands: vec![Vec::new(), Vec::new(), Vec::new()],
            ..Default::default()
        };
        let mut market: Vec<crate::model::Improvement> = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let mut event_budget = 64u32;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending: Option<PendingDecision> = None;
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        let transition = dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut cards,
            players,
            &mut market,
            &mut delayed_well,
            1,
            0,
            &used_spaces,
            &mut accumulations,
            &animal_accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            pause,
            &mut BTreeMap::new(),
        )
        .expect("the after-worker dispatch resolves");
        (transition, pending)
    }

    /// Three seats with B128 in seat 0's played area (the owner). `clay` and
    /// `reed` set the owner's supply; every other seat stays empty so no
    /// other card can fire.
    fn players_with(clay: u32, reed: u32) -> Vec<Player> {
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(CARD.to_owned());
        owner.supply.clay = clay;
        owner.supply.reed = reed;
        vec![owner, Player::new(1, 0), Player::new(2, 0)]
    }

    fn renovation_decision(pending: &PendingDecision) -> (String, RenovateCost, bool) {
        match &pending.kind {
            PendingKind::RenovationPayment {
                source_card,
                cost,
                ordinary,
                ..
            } => (source_card.clone(), *cost, *ordinary),
            // `engine::renovation_offer` hands out the plain offer when the
            // payment needs no interactive step; only payable offers reach it.
            PendingKind::Renovate {
                source_card, cost, ..
            } => (source_card.clone(), *cost, true),
            other => panic!("expected the shared renovation decision, got {other:?}"),
        }
    }

    /// Definition parity with the ledger row, the spec JSON and the test
    /// contract: occupation, no cost, no printed prerequisite, 0 points,
    /// played area, and one optional twice-cheaper renovation on every Major
    /// Improvement use, restricted to 3+ players.
    #[test]
    fn b128_definition_matches_the_printed_card() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B128 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "配管工");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(effect["conditions"][0]["params"]["space"], "major_improvement");
        assert_eq!(effect["steps"][0]["operation"], "discount_cost");
        assert_eq!(effect["steps"][0]["params"]["good"], "clay_or_stone");
        assert_eq!(effect["steps"][0]["params"]["amount"], 2);
        assert_eq!(effect["steps"][0]["params"]["scope"], "renovation");
        assert_eq!(effect["steps"][1]["operation"], "grant_action");
        assert_eq!(effect["steps"][1]["params"]["action"], "renovation");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("B128 contract");
        assert_eq!(contract["card_id"], CARD);
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["B128-normal", "B128-declined", "B128-other-space"]);

        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerSpaceGrantRenovation {
                    space: Space::MajorImprovement,
                    discount: 2,
                },
            ]
        );
        assert_eq!(card.effects[0].public_tag(), "prerequisite");
        assert_eq!(card.effects[1].public_tag(), "after_worker_space_grant_renovation");
    }

    /// Registration and player-count eligibility: build.rs collects this file
    /// exactly once, the default registry indexes the effect under
    /// WorkerPlaced, and the `MinimumPlayers(3)` guard keeps the card out of
    /// the 2-player deal pool while 3- and 4-player games deal it.
    #[test]
    fn b128_is_collected_and_dealt_only_from_three_players() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == CARD)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(verified_band_a_cards()
            .iter()
            .any(|card| card.id == CARD));

        let registry = build_default_registry().expect("the default registry builds");
        let card_id = registry
            .card_id(CARD)
            .expect("B128 must be registered in the default registry");
        let entry = registry
            .get_by_external(CARD)
            .expect("B128 must stay catalogued");
        assert_eq!(entry.to_card_definition(), card_definition());
        assert!(
            registry
                .event_candidates(EventKind::WorkerPlaced)
                .contains(&card_id),
            "the after-worker effect must be indexed for worker placement"
        );

        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_some());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
    }

    /// B128-normal: the Major Improvement use opens the shared renovation
    /// decision with the 2-resource discount, and accepting it renovates a
    /// two-room wooden house for 0 clay (the printed discount) plus the
    /// normal 1 reed.
    #[test]
    fn b128_major_improvement_use_offers_the_discounted_renovation() {
        // 0 clay + 1 reed: only the discount makes the renovation legal.
        let mut players = players_with(0, 1);
        assert!(!crate::engine::can_renovate_with_cost(&players[0], RenovateCost::Normal, None));
        assert!(crate::engine::can_renovate_with_cost(
            &players[0],
            RenovateCost::MaterialDiscount { amount: 2 },
            None
        ));

        let (transition, pending) = dispatch(&mut players, Space::MajorImprovement, true);
        assert!(matches!(transition, Transition::Paused(_)));
        let pending = pending.expect("B128 must pause for the optional renovation");
        assert_eq!(pending.player, 0);
        let (source_card, cost, ordinary) = renovation_decision(&pending);
        assert_eq!(source_card, CARD);
        assert_eq!(cost, RenovateCost::MaterialDiscount { amount: 2 });
        assert!(ordinary, "the discounted renovation is payable right now");

        let set = b128_set();
        let mut owner = players[0].clone();
        crate::engine::settle_renovation_decision_with_e123_stack(
            &mut owner,
            &set,
            cost,
            None,
            &PendingResolution::Renovate { confirmed: true },
            &mut Default::default(),
        )
        .expect("the discounted renovation pays");
        assert_eq!(owner.house, House::Clay);
        assert_eq!((owner.supply.clay, owner.supply.reed), (0, 0));
    }

    /// B128-declined: declining the offer leaves the house and the supply
    /// untouched, and the same renovation costs 2 clay without the card.
    #[test]
    fn b128_declined_grant_leaves_the_house_unchanged() {
        let set = b128_set();
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.reed = 1;
        crate::engine::settle_renovation_decision_with_e123_stack(
            &mut owner,
            &set,
            RenovateCost::MaterialDiscount { amount: 2 },
            None,
            &PendingResolution::Renovate { confirmed: false },
            &mut Default::default(),
        )
        .expect("declining is a no-op");
        assert_eq!(owner.house, House::Wood);
        assert_eq!((owner.supply.clay, owner.supply.reed), (2, 1));

        // The ordinary renovation of the same house pays the full material.
        let mut ordinary = owner.clone();
        crate::engine::settle_renovation_decision_with_e123_stack(
            &mut ordinary,
            &set,
            RenovateCost::Normal,
            None,
            &PendingResolution::Renovate { confirmed: true },
            &mut Default::default(),
        )
        .expect("the ordinary renovation pays");
        assert_eq!(ordinary.house, House::Clay);
        assert_eq!((ordinary.supply.clay, ordinary.supply.reed), (0, 0));
    }

    /// The clay-to-stone renovation is discounted on the stone, matching the
    /// printed 「レンガ2または石材2安く」 (one material, never the reed).
    #[test]
    fn b128_stone_renovation_discounts_the_stone() {
        let set = b128_set();
        let mut players = players_with(0, 1);
        players[0].house = House::Clay;
        assert!(crate::engine::can_renovate_with_cost(
            &players[0],
            RenovateCost::MaterialDiscount { amount: 2 },
            None
        ));

        let (_, pending) = dispatch(&mut players, Space::MajorImprovement, true);
        let pending = pending.expect("B128 must pause for the stone renovation");
        let (_, cost, _) = renovation_decision(&pending);
        assert_eq!(cost, RenovateCost::MaterialDiscount { amount: 2 });
        let mut owner = players[0].clone();
        crate::engine::settle_renovation_decision_with_e123_stack(
            &mut owner,
            &set,
            cost,
            None,
            &PendingResolution::Renovate { confirmed: true },
            &mut Default::default(),
        )
        .expect("the discounted stone renovation pays");
        assert_eq!(owner.house, House::Stone);
        assert_eq!((owner.supply.stone, owner.supply.reed), (0, 0));
    }

    /// B128-other-space: only the Major Improvement space triggers the grant.
    #[test]
    fn b128_grants_nothing_outside_the_major_improvement_space() {
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::ClayPit,
            Space::MeetingPlace,
        ] {
            let mut players = players_with(0, 1);
            let (transition, pending) = dispatch(&mut players, space, true);
            assert!(
                matches!(transition, Transition::Completed),
                "{space:?} must not pause for B128"
            );
            assert!(pending.is_none(), "{space:?} must not offer the grant");
            assert_eq!(players[0].house, House::Wood);
        }
    }

    /// The grant re-arms on every use of the space (printed 「使うたびに」).
    #[test]
    fn b128_offers_the_grant_on_every_use() {
        for _ in 0..2 {
            let mut players = players_with(0, 1);
            let (_, pending) = dispatch(&mut players, Space::MajorImprovement, true);
            let pending = pending.expect("each use offers the grant again");
            let (source_card, _, _) = renovation_decision(&pending);
            assert_eq!(source_card, CARD);
        }
    }

    /// An unpayable renovation resolves without a decision (no reed means the
    /// discounted renovation is not payable), and the one-shot headless path
    /// declines the optional action instead of pausing.
    #[test]
    fn b128_unpayable_or_headless_use_resolves_without_a_decision() {
        let mut broke = players_with(0, 0);
        assert!(!crate::engine::can_renovate_with_cost(
            &broke[0],
            RenovateCost::MaterialDiscount { amount: 2 },
            None
        ));
        let (transition, pending) = dispatch(&mut broke, Space::MajorImprovement, true);
        assert!(matches!(transition, Transition::Completed));
        assert!(pending.is_none(), "an impossible offer must not pause");
        assert_eq!(broke[0].house, House::Wood);

        let mut headless = players_with(0, 1);
        let (transition, pending) = dispatch(&mut headless, Space::MajorImprovement, false);
        assert!(matches!(transition, Transition::Completed));
        assert!(pending.is_none(), "the one-shot headless path declines the optional grant");
        assert_eq!((headless[0].supply.clay, headless[0].supply.reed), (0, 1));
    }

    /// The discount is a property of the offered action, not a permanent
    /// modifier: after the granted renovation the owner's ordinary renovation
    /// is back to the full printed material.
    #[test]
    fn b128_discount_applies_only_to_the_offered_renovation() {
        let set = b128_set();
        let mut owner = Player::new(0, 0);
        owner.supply.clay = 2;
        owner.supply.reed = 2;
        crate::engine::settle_renovation_decision_with_e123_stack(
            &mut owner,
            &set,
            RenovateCost::MaterialDiscount { amount: 2 },
            None,
            &PendingResolution::Renovate { confirmed: true },
            &mut Default::default(),
        )
        .expect("the discounted wooden renovation pays");
        assert_eq!(owner.house, House::Clay);
        // No stone yet: the discounted clay-to-stone renovation would be
        // legal, the ordinary one is not.
        assert!(crate::engine::can_renovate_with_cost(
            &owner,
            RenovateCost::MaterialDiscount { amount: 2 },
            None
        ));
        assert!(!crate::engine::can_renovate_with_cost(&owner, RenovateCost::Normal, None));
        // With the full 2 stone the ordinary renovation is payable again, so
        // nothing about the granted discount leaked into the player.
        owner.supply.stone = 2;
        assert!(crate::engine::can_renovate_with_cost(&owner, RenovateCost::Normal, None));
    }

    /// End-to-end: a real 3-player game where the owner buys the 2-clay
    /// fireplace and then renovates with 0 clay left, which only the printed
    /// discount allows.
    #[test]
    fn b128_carries_the_discount_through_a_real_game_turn() {
        let mut definitions = vec![card_definition()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..30 {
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
        let config = Config {
            players: 3,
            seed: 128,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards(config, CardSet { definitions }).expect("3-player B128 game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        // Reveal the Major Improvement space (B120 live-test precedent) so the
        // printed action is legal on the round track.
        game.public.round = 2;
        game.public.revealed = vec![crate::model::RoundCard::MajorImprovement];
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;

        let transition = game
            .apply_with_decisions(crate::engine::Action {
                space: Space::MajorImprovement,
                detail: crate::engine::Detail::Buy {
                    improvement: crate::model::Improvement::Fireplace2,
                    instant_bake: 0,
                },
            })
            .expect("buying the fireplace is legal");
        let Transition::Paused(decision) = transition else {
            panic!("B128 must offer the renovation after the Major Improvement use");
        };
        let (source_card, cost, _) = renovation_decision(&decision);
        assert_eq!(source_card, CARD);
        assert_eq!(cost, RenovateCost::MaterialDiscount { amount: 2 });
        assert_eq!(game.public.players[0].supply.clay, 0);

        game.resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
            .expect("the discounted renovation resolves");
        assert_eq!(game.public.players[0].house, House::Clay);
        assert_eq!(
            (
                game.public.players[0].supply.clay,
                game.public.players[0].supply.reed,
            ),
            (0, 0)
        );
    }
}
