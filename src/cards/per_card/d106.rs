// D106 ウイスキー蒸留者 (Whisky Distiller) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「いつでも、小麦1を支払ってよい。そうするなら、現在のラウンドに2を足し、
//     対応するラウンドスペースに食料4を置く。このラウンドのはじめにその
//     食料を得る。」
// At any time the owner may pay 1 grain. If they do, add 2 to the current
// round and place 4 food on that round space; gain the food at the start
// of that round.
//
// Identity (ledger row + data/bga-card-specs/D106.json): occupation, no
// play cost, no printed prerequisite, 0 printed points, `played_area`,
// eligible at 2, 3, and 4 players (D-deck 85-126 range).
//
// Effect: the existing V10 anytime vocabulary, the same shape as B069:
// - the payment + placement rides
//   `AnytimeActionKind::PlaceOnFutureRoundSpaces` with cost 1 grain,
//   payload 4 food and `RoundSpaceTargets::Offsets([2])` (the round space
//   two rounds ahead);
// - `frequency: Unlimited` mirrors the printed いつでも...払ってよい with
//   no per-round cap; repeat uses stack on the same future round;
// - a target round past 14 has no round space, so the placement is
//   discarded rather than clamped onto round 14 (contract case
//   D106-round-boundary-14), while the printed 1-grain payment is still
//   made — the D106 branch in `src/engine/anytime.rs`, mirroring the
//   pre-existing `anytime_free_action_ops::apply_whisky_distiller_action`
//   pure-domain helper;
// - the round-start gain is the shared
//   `CardEffect::StartRoundCollectOwnRoundSpace` pair used by B069/D046.
//
// The two own-turn windows follow the B069/D046 declaration shape: the
// engine opens OwnTurnBeforeWork (and the retained-work OwnTurnAfterWork
// continuation) until the harvest sub-window wiring lands (Issue #2636).
// Spec: data/bga-card-specs/D106.json, test contract:
// data/bga-card-tests/D106.json (D106-basic-reservation /
// D106-round-boundary-14). Split from PR #3141 (D106 only).

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for D106 ウイスキー蒸留者 (Whisky Distiller).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D106".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    AnytimeWindowKind::HarvestFeeding,
                    AnytimeWindowKind::HarvestBeforeBreeding,
                    AnytimeWindowKind::OtherPlayerTurn,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::PlaceOnFutureRoundSpaces {
                    cost: vec![(Good::Grain, 1)],
                    payload: RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 4,
                    },
                    targets: RoundSpaceTargets::Offsets(vec![2]),
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_a_cards, verified_basic_card_set, AnytimeActionKind, AnytimeFrequency,
        AnytimeWindowKind, CardEffect, CardKind, CommitBoundary, PostPlayDestination,
        RoundSpaceTargets,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload};

    const CARD: &str = "D106";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D106.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D106.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d106_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D106");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::Anytime(spec), CardEffect::StartRoundCollectOwnRoundSpace] => {
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                        AnytimeWindowKind::HarvestFeeding,
                        AnytimeWindowKind::HarvestBeforeBreeding,
                        AnytimeWindowKind::OtherPlayerTurn,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                assert!(!spec.triggers_downstream);
                match &spec.action {
                    AnytimeActionKind::PlaceOnFutureRoundSpaces {
                        cost,
                        payload,
                        targets,
                        allow_batch_quantity,
                    } => {
                        assert_eq!(*cost, vec![(Good::Grain, 1)]);
                        assert_eq!(
                            *payload,
                            RoundSpacePayload::Good {
                                good: Good::Food,
                                amount: 4,
                            }
                        );
                        assert_eq!(*targets, RoundSpaceTargets::Offsets(vec![2]));
                        assert!(
                            !allow_batch_quantity,
                            "one use is one printed payment of 1 grain; repeats are separate uses"
                        );
                    }
                    other => panic!("unexpected D106 anytime action: {other:?}"),
                }
            }
            other => panic!("unexpected D106 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D106 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "ウイスキー蒸留者");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2);
        let anytime = &effects[0];
        assert_eq!(anytime["trigger"], "anytime");
        assert_eq!(anytime["optional"], true);
        assert_eq!(anytime["frequency"], "unlimited");
        assert_eq!(anytime["decision_owner"], "owner");
        assert_eq!(anytime["steps"][0]["operation"], "spend_resource");
        assert_eq!(
            anytime["steps"][0]["params"],
            serde_json::json!({ "good": "grain", "amount": 1 })
        );
        assert_eq!(anytime["steps"][1]["params"]["kind"], "place_on_round_spaces");
        assert_eq!(anytime["steps"][1]["params"]["good"], "food");
        assert_eq!(anytime["steps"][1]["params"]["amount"], 4);
        assert_eq!(anytime["steps"][1]["params"]["schedule"]["offsets"], serde_json::json!([2]));
        assert_eq!(
            anytime["steps"][1]["params"]["schedule"]["overflow"],
            "discard"
        );
        assert_eq!(effects[1]["trigger"], "round_start");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D106 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["D106-basic-reservation", "D106-round-boundary-14"]);
    }

    #[test]
    fn d106_is_registered_for_two_three_and_four_players() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == CARD),
            "the per-card chain must carry D106 into the band-A fixtures"
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D106 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D106 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play path ----------------

    /// The printed play cost is none and no prerequisite is printed: an
    /// empty-handed player may play the occupation.
    #[test]
    fn d106_play_is_free() {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let def = set.definition(CARD).expect("D106 in the set");
        let player = Player::new(0, 0);
        assert!(
            can_play(&set, def, &player, 5, 0),
            "no play cost and no prerequisite are printed"
        );
    }

    // ---------------- effect contract ----------------

    /// Two-player game where seat 0 owns D106 and sits to move in the
    /// pre-work window. D106 is kept out of the dealt hands so the fixture
    /// stays deterministic.
    fn game_with_d106() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 106,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        // Pin the start player to seat 0 so the D106 owner sits to move at
        // every advanced round start: `start_round` re-derives
        // `active_player` from `start_player`.
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game
    }

    /// Advance through real round boundaries: a direct `public.round` write
    /// is rejected with "round/revealed count mismatch", `start_round` is not.
    fn advance_to_round(game: &mut Game, target: u8) {
        while game.public.round < target {
            game.start_round().expect("round start must succeed");
        }
        debug_assert_eq!(game.public.active_player, 0, "seat 0 stays to move");
    }

    /// The anytime placement of effect index 0 (1 is the round-start collect).
    fn d106_move() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    /// How many D106 food markers are scheduled on `round`'s space.
    fn d106_food(game: &Game, player: usize, round: u8) -> u32 {
        game.public.players[player]
            .round_space_deliveries
            .get(&round)
            .map(|entries| {
                entries
                    .iter()
                    .filter(|delivery| {
                        delivery.card_id == CARD
                            && delivery.action.is_none()
                            && delivery.payload
                                == RoundSpacePayload::Good {
                                    good: Good::Food,
                                    amount: 4,
                                }
                    })
                    .count() as u32
            })
            .unwrap_or(0)
    }

    /// Pin the owner's stock to absolute counts (the 2-player setup grants
    /// starting goods, so the contract assertions read absolute counts).
    fn stock_owner(game: &mut Game, grain: u32, food: u32) {
        let owner = &mut game.public.players[0];
        owner.supply.grain = grain;
        owner.supply.food = food;
    }

    /// Contract D106-basic-reservation: paying 1 grain in round 5 places
    /// 4 food on the round 7 space (current round + 2).
    #[test]
    fn d106_contract_basic_reservation_pays_and_places_two_rounds_ahead() {
        let mut game = game_with_d106();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 1, 0);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        assert!(
            game.legal_anytime_actions(0).contains(&d106_move()),
            "the placement must be offered with 1 grain"
        );
        game.apply_free(0, d106_move()).expect("D106 placement must succeed");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 0, "1 grain paid");
        assert_eq!(owner.supply.food, 0, "the food is not gained yet");
        assert_eq!(d106_food(&game, 0, 6), 0, "round 6 holds nothing");
        assert_eq!(d106_food(&game, 0, 7), 1, "round 7 holds 4 food");
        assert_eq!(d106_food(&game, 0, 8), 0, "round 8 holds nothing");
    }

    /// Without the printed 1 grain the action is neither offered nor
    /// applicable, and a failed use rolls back.
    #[test]
    fn d106_not_activated_without_grain() {
        let mut game = game_with_d106();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 0, 0);
        assert!(
            !game.legal_anytime_actions(0).contains(&d106_move()),
            "no offer without the printed 1 grain"
        );
        let hash_before = game.state_hash();
        assert!(game.apply_free(0, d106_move()).is_err());
        assert_eq!(game.state_hash(), hash_before, "failed use must roll back");
        assert_eq!(d106_food(&game, 0, 7), 0);
    }

    /// The printed "anytime" timing also opens on another player's turn.
    #[test]
    fn d106_is_accepted_on_another_players_turn() {
        let mut game = game_with_d106();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 1, 0);
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).contains(&d106_move()));
        game.apply_free(0, d106_move())
            .expect("D106 is printed at any time, including another player's turn");
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(d106_food(&game, 0, 7), 1);
    }

    /// Contract D106-round-boundary-14: activating in round 13 targets
    /// round 15, which does not exist, so the placement is discarded
    /// (never clamped onto round 14) while the printed payment is still
    /// made. Round 14 behaves the same way.
    #[test]
    fn d106_contract_round_boundary_discards_past_round_14() {
        let mut game = game_with_d106();
        advance_to_round(&mut game, 13);
        stock_owner(&mut game, 1, 0);
        assert!(
            game.legal_anytime_actions(0).contains(&d106_move()),
            "the printed payment stays available at the boundary"
        );
        game.apply_free(0, d106_move()).expect("round 13 use must succeed");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 0, "the 1 grain is still paid");
        assert!(
            owner.round_space_deliveries.is_empty(),
            "round 15 does not exist: the placement is discarded, not clamped"
        );

        let mut game = game_with_d106();
        advance_to_round(&mut game, 14);
        stock_owner(&mut game, 1, 0);
        assert!(game.legal_anytime_actions(0).contains(&d106_move()));
        game.apply_free(0, d106_move()).expect("round 14 use must succeed");
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert!(game.public.players[0].round_space_deliveries.is_empty());
    }

    /// いつでも has no per-round cap: activating twice in round 5 stacks
    /// two 4-food markers on round 7.
    #[test]
    fn d106_repeatable_uses_stack() {
        let mut game = game_with_d106();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 2, 0);
        game.apply_free(0, d106_move()).expect("first use in the round");
        assert!(
            game.legal_anytime_actions(0).contains(&d106_move()),
            "a second use stays legal"
        );
        game.apply_free(0, d106_move()).expect("second use in the same round");
        assert_eq!(game.public.players[0].supply.grain, 0, "both uses paid");
        assert_eq!(d106_food(&game, 0, 7), 2, "round 7 stacks two markers");
    }

    /// このラウンドのはじめにその食料を得る: the placed 4 food are gained
    /// at the start of round 7, not earlier.
    #[test]
    fn d106_round_start_collects_the_placed_food() {
        let mut game = game_with_d106();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 1, 0);
        game.apply_free(0, d106_move()).expect("D106 placement must succeed");
        assert_eq!(game.public.players[0].supply.food, 0);

        game.start_round().expect("round start must succeed");
        assert_eq!(game.public.round, 6);
        assert_eq!(game.public.players[0].supply.food, 0, "nothing due in round 6");
        assert_eq!(d106_food(&game, 0, 7), 1, "round 7 keeps its food");

        game.start_round().expect("round start must succeed");
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.players[0].supply.food, 4, "round 7 delivers 4 food");
        assert_eq!(d106_food(&game, 0, 7), 0, "the delivery is consumed");
    }
}
