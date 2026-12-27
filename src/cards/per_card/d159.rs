// D159 葦売り (Reed Seller) - per-card definition (Issue #3729).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D159
// `card_text`): 「いつでも葦 1を食料3 3に換えてよい。他のプレイヤーはその葦を食料3 2で買い取ることにより、これを防ぐことができる。複数のプレイヤーが名乗り出た場合、誰かを選ぶ。」
// ("At any time you may exchange 1 reed for 3 food. Another player may
// prevent this by buying that reed for 2 food. If multiple players
// volunteer, choose one.")
//
// Identity (ledger row + data/bga-card-specs/D159.json): occupation, no
// play cost, no printed prerequisite beyond 4-player-only eligibility
// (ledger/spec `eligible_2/3: no`, `eligible_4: yes`; Consul Dirigens
// eligibility), 0 printed points, `post_play = played_area`.
//
// Sources, by kind (recorded in docs/rule-decisions.md 2026-12-14 section 2
// and data/bga-card-specs/D159.json):
// - Secondary (non-official): Unofficial Compendium v4.1 (compiled rulings).
//   It confirms the official English name Reed Seller, Dulcinaria Deck,
//   4-player occupation, 0 VP, and the anytime conversion + 2-food buyout
//   prevention semantics.
// - Secondary (non-official): BGA forum t=43330 lists D159 among
//   permanently disabled (playable = no) cards on BGA; the BGA wiki
//   /unimplemented/ page is the ledger row's transcription source.
// - Official-primary corroboration: none found. The 2016 revised
//   Lookout rules do not contain this Dulcinaria-deck card, and no printed
//   card / official errata for D159 was consulted, so the 2-food buyout
//   price and the choose-one-buyer rule rest on secondary sources only
//   and are NOT presented as official rulings.
//
// Implemented scope (the existing V10 vocabulary, no new variant):
// the 1 reed -> 3 food conversion rides `AnytimeActionKind::Exchange` on
// the shared own-turn windows, unlimited, like D162/B069/D046. The
// printed "anytime" beyond the owner's own turn and the synchronous
// other-player buyout interrupt protocol (the docs/vocab-design/
// anytime-free-actions.md V12 gap, U8) have no engine window yet: the
// execute path stamps a Custom decision queue (owner asks, then each
// other player with 2+ food is asked in clockwise order, then the owner
// chooses among volunteers) — see engine/anytime.rs `declare_d159` and
// model/pending_resume.rs `apply_d159_reed_seller`. That queue is the
// minimal wiring behind the printed text; whether it may also fire
// during feeding/harvest sub-windows or on another player's turn stays
// unresolved in the spec JSON and is not guessed here.
//
// Registration: build.rs collects this file into
// `all_per_card_definitions()`, which the verified presets chain into
// the default registry / 4-player pool exactly once (D155 precedent).
// Spec/ledger status sync stays with the batch step that owns the
// ledger CSV (D124/D155 precedent): this file does not touch either.

use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CardRequirement, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D159 葦売り (Reed Seller).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D159".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::Exchange {
                    rates: vec![AnytimeExchangeRate {
                        cost: vec![(Good::Reed, 1)],
                        gain: vec![(Good::Food, 3)],
                    }],
                    allow_batch_quantity: true,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, AnytimeActionKind,
        AnytimeFrequency, AnytimeWindowKind, CardDefinition, CardEffect, CardKind,
        CardRequirement, CardSet, CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::model::{Config, Game, Good};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D159";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D159.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D159.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d159_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Anytime(spec),
            ] => {
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(
                    spec.commit_boundary,
                    CommitBoundary::HardCommitImmediate,
                    "the buyout can move goods between players irreversibly"
                );
                assert!(spec.allowed_windows.contains(&AnytimeWindowKind::OwnTurnBeforeWork));
                assert!(spec.allowed_windows.contains(&AnytimeWindowKind::OwnTurnAfterWork));
                match &spec.action {
                    AnytimeActionKind::Exchange { rates, allow_batch_quantity } => {
                        assert_eq!(rates.len(), 1, "one printed exchange rate");
                        assert_eq!(rates[0].cost, vec![(Good::Reed, 1)]);
                        assert_eq!(rates[0].gain, vec![(Good::Food, 3)]);
                        assert!(*allow_batch_quantity);
                    }
                    other => panic!("unexpected D159 action: {other:?}"),
                }
            }
            other => panic!("unexpected D159 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D159 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["review"]["status"], "needs_resolution",
            "the V12 interrupt protocol stays unresolved in the spec (AGENTS.md sec.3)"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D159 contract");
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
                "D159-reed-to-food",
                "D159-other-player-block",
                "D159-multiple-bidders-choice"
            ],
            "all three printed cases must stay"
        );
    }

    #[test]
    fn d159_is_collected_into_the_generated_per_card_registration() {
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
                .expect("D159 in the per-card collector"),
            card_definition()
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D159 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::No);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(entry.to_card_definition(), card_definition());
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    // ---------------- real-engine behaviour ----------------

    /// A four-player game with D159 in seat 0's played area. Supplies are
    /// seeded absolutely so the runs read as the contract setups.
    fn setup(owner_reed: u32, owner_food: u32, others_food: [u32; 3]) -> Game {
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
                players: 4,
                seed: 159,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("4p D159 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.into());
        game.public.players[0].supply.reed = owner_reed;
        game.public.players[0].supply.food = owner_food;
        for (seat, food) in others_food.iter().enumerate() {
            game.public.players[seat + 1].supply.food = *food;
        }
        game
    }

    fn declare() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 1,
            payload: AnytimePayload::Simple,
        }
    }

    fn resolve(game: &mut Game, payload: serde_json::Value) -> Transition {
        game.resolve_pending_and_resume(PendingResolution::Custom { payload })
            .expect("D159 decision must resolve")
    }

    fn declined() -> serde_json::Value {
        serde_json::json!({"action": "decline"})
    }

    /// Contract case D159-reed-to-food: with no other player volunteering,
    /// the owner converts 1 reed into 3 food (nobody else can afford the
    /// buyout, so no buyout offer is even stamped).
    #[test]
    fn d159_reed_to_food_converts_when_nobody_blocks() {
        let mut game = setup(1, 0, [0, 0, 0]);
        assert_eq!(game.current_action_window(0), crate::engine::ActionWindow::OwnTurnBeforeWork);
        assert!(game.legal_anytime_actions(0).contains(&declare()));
        let transition = game
            .apply_free_with_transition(0, declare())
            .expect("D159 declaration must succeed");
        assert!(matches!(transition, Transition::Completed), "no volunteers means no pause: {transition:?}");
        let owner = &game.public.players[0].supply;
        assert_eq!(owner.reed, 0);
        assert_eq!(owner.food, 3);
    }

    /// Contract case D159-other-player-block: seat 1 buys the reed for 2
    /// food; the owner receives those 2 food and the buyer the reed, and
    /// the 1 -> 3 conversion never happens.
    #[test]
    fn d159_other_player_block_buys_the_reed_for_two_food() {
        let mut game = setup(1, 0, [2, 0, 0]);
        let transition = game
            .apply_free_with_transition(0, declare())
            .expect("D159 declaration must succeed");
        assert!(matches!(transition, Transition::Paused(_)));
        // The owner is asked first whether to sell at all.
        assert_eq!(game.pending().expect("pending").player, 0);
        let transition = resolve(&mut game, serde_json::json!({"action": "offer_reed"}));
        assert!(matches!(transition, Transition::Paused(_)));
        // Only seat 1 can afford buying, so the queue goes straight to them.
        assert_eq!(game.pending().expect("pending").player, 1);
        let transition = resolve(&mut game, serde_json::json!({"action": "volunteer"}));
        assert!(matches!(transition, Transition::Completed), "the single volunteer is taken directly: {transition:?}");
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.reed, 0);
        assert_eq!(game.public.players[0].supply.food, 2, "owner is paid the 2-food buyout");
        assert_eq!(game.public.players[1].supply.food, 0);
        assert_eq!(game.public.players[1].supply.reed, 1);
    }

    /// Contract case D159-multiple-bidders-choice: seats 1 and 2 both
    /// volunteer; the owner chooses seat 2, and only that sale happens.
    #[test]
    fn d159_multiple_bidders_owner_chooses_one_buyer() {
        let mut game = setup(1, 0, [2, 2, 0]);
        game.apply_free_with_transition(0, declare())
            .expect("D159 declaration must succeed");
        resolve(&mut game, serde_json::json!({"action": "offer_reed"}));
        assert_eq!(game.pending().expect("pending").player, 1);
        resolve(&mut game, serde_json::json!({"action": "volunteer"}));
        assert_eq!(game.pending().expect("pending").player, 2);
        resolve(&mut game, serde_json::json!({"action": "volunteer"}));
        // The owner now chooses among the volunteers [1, 2].
        assert_eq!(game.pending().expect("pending").player, 0);
        let transition = resolve(&mut game, serde_json::json!({"action": "choose_buyer", "buyer": 2}));
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.reed, 0);
        assert_eq!(game.public.players[0].supply.food, 2);
        assert_eq!(game.public.players[1].supply.reed, 0, "the unchosen volunteer keeps their reed-less stock");
        assert_eq!(game.public.players[1].supply.food, 2, "the unchosen volunteer is not charged");
        assert_eq!(game.public.players[2].supply.reed, 1);
        assert_eq!(game.public.players[2].supply.food, 0);
    }

    /// Non-activation: without 1 reed the exchange is neither offered nor
    /// applicable, and the failed use rolls back untouched.
    #[test]
    fn d159_without_reed_is_neither_offered_nor_applicable() {
        let mut game = setup(0, 0, [2, 2, 2]);
        assert!(!game.legal_anytime_actions(0).contains(&declare()));
        let before = game.state_hash();
        assert!(game.apply_free(0, declare()).is_err());
        assert_eq!(game.state_hash(), before, "failed use must roll back");
        assert_eq!(game.public.players[0].supply.food, 0);
    }

    /// Declining at every volunteer step converts the reed instead — but
    /// the printed buyout asks only players who can pay, so with everyone
    /// declining the owner's fallback conversion still applies.
    #[test]
    fn d159_all_decline_converts_to_three_food() {
        let mut game = setup(1, 0, [2, 0, 0]);
        game.apply_free_with_transition(0, declare())
            .expect("D159 declaration must succeed");
        resolve(&mut game, serde_json::json!({"action": "offer_reed"}));
        assert_eq!(game.pending().expect("pending").player, 1);
        let transition = resolve(&mut game, declined());
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.reed, 0);
        assert_eq!(game.public.players[0].supply.food, 3);
        assert_eq!(game.public.players[1].supply.food, 2);
        assert_eq!(game.public.players[1].supply.reed, 0);
    }

    /// The owner may also decline to offer the reed at the first question;
    /// that cancels the declaration without any conversion.
    #[test]
    fn d159_owner_decline_offer_cancels_without_conversion() {
        let mut game = setup(1, 0, [2, 0, 0]);
        game.apply_free_with_transition(0, declare())
            .expect("D159 declaration must succeed");
        let transition = resolve(&mut game, declined());
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(game.public.players[0].supply.reed, 1, "nothing was exchanged");
        assert_eq!(game.public.players[0].supply.food, 0);
    }

    /// Pending offers validate their answers: an unoffered action is
    /// refused and the decision is preserved.
    #[test]
    fn d159_refuses_unoffered_answers_and_preserves_the_decision() {
        let mut game = setup(1, 0, [2, 0, 0]);
        game.apply_free_with_transition(0, declare())
            .expect("D159 declaration must succeed");
        let before = game.state_hash();
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"action": "volunteer"}),
        });
        assert!(result.is_err(), "the owner offer question takes offer_reed/decline only");
        assert_eq!(game.state_hash(), before);
        match &game.pending().expect("pending").kind {
            PendingKind::Custom { source_card, .. } => assert_eq!(source_card, CARD),
            other => panic!("expected a D159 Custom decision, got {other:?}"),
        }
    }

    #[test]
    fn d159_game_save_and_reload_round_trips() {
        let set = card_set_for_game(4, true);
        assert!(set.definition(CARD).is_some());
        let game = Game::with_cards(
            Config {
                players: 4,
                seed: 159,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before, "save/reload preserves state hash");
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
    #[test]
    fn d159_real_ordinary_quote_cannot_bypass_buyout_and_save_replay() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;
        let mut set = card_set_for_game(4, true);
        set.definitions.sort_by_key(|card| card.id != CARD);
        let mut hands = vec![Vec::new(); 4];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(pool.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config { players: 4, seed: 159, additional_action_space_enabled: false },
            set, hands, 0,
        ).unwrap();
        for (space, detail) in [
            (Space::ReedBank, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Lessons, Detail::PlayOccupation {card_id: CARD.into()}),
            (Space::DayLaborer, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::Copse, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        let offered = game.legal_anytime_actions(0);
        assert!(offered.contains(&declare()));
        assert!(game.public.players[0].supply.reed >= 1);
        assert!(game.public.players[1].supply.food >= 2);
        let before = game.public.clone();
        for payload in [AnytimePayload::Quantity(2), AnytimePayload::RateMix(vec![(0, 1)])] {
            let mut invalid = game.clone();
            let action = FreeAction::CardAnytime {card_id: CARD.into(), effect_index: 1, payload};
            assert!(invalid.validate_free(0,&action).is_err());
            assert!(invalid.apply_free_with_transition(0,action).is_err());
            assert_eq!(invalid.public,before);
            assert_eq!(invalid.save_json().unwrap(),game.save_json().unwrap());
        }
        for payload in [AnytimePayload::Simple, AnytimePayload::Quantity(1)] {
            let mut branch = game.clone();
            assert!(matches!(branch.apply_free_with_transition(0, FreeAction::CardAnytime {
                card_id: CARD.into(), effect_index: 1, payload,
            }).unwrap(), Transition::Paused(_)));
            assert_eq!(branch.public, before);
            let saved = branch.save_json().unwrap();
            let mut forged = branch.clone();
            forged.pending.as_mut().unwrap().context["remaining_players"] = serde_json::json!([]);
            assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
            branch = Game::load_json(&saved).unwrap();
            resolve(&mut branch, serde_json::json!({"action":"offer_reed"}));
            assert_eq!(branch.pending().unwrap().player, 1);
            resolve(&mut branch, serde_json::json!({"action":"volunteer"}));
            while branch.has_pending() {
                resolve(&mut branch, declined());
            }
            let owner = &branch.public.players[0];
            let buyer = &branch.public.players[1];
            assert_eq!(owner.supply.reed, before.players[0].supply.reed - 1);
            assert_eq!(owner.supply.food, before.players[0].supply.food + 2);
            assert_eq!(buyer.supply.reed, before.players[1].supply.reed + 1);
            assert_eq!(buyer.supply.food, before.players[1].supply.food - 2);
            assert_eq!(Game::load_json(&branch.save_json().unwrap()).unwrap().public, branch.public);
        }
    }

}
