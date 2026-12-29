// B069 陶工市 (Potters Market) - per-card definition (wave 1a, Issue #3010).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「いつでもレンガ3と食料2を払ってもよい。そうしたなら、この先2ラウンド
//     スペースに野菜1ずつ置く。各ラウンドのはじめにその野菜を得る。」
// At any time the owner may pay 3 clay and 2 food. If they do, 1 vegetable is
// placed on each of the next 2 round spaces, and each vegetable is gained at
// the beginning of its round.
//
// Cost: 2 wood, 1 printed point, stays in the played area (ledger columns and
// data/bga-card-specs/B069.json agree). The effect is existing vocabulary, no
// new engine surface, the D046 ペレット圧縮機 shape with a different cost,
// payload and target count:
// - the payment + placement rides the V10 anytime free action
//   `AnytimeActionKind::PlaceOnFutureRoundSpaces` (types.rs pins B069 as the
//   HardCommitImmediate example: the placement mutates shared round-space
//   state irreversibly, like D013 renovation);
// - `frequency: Unlimited` mirrors the printed いつでも...払ってもよい with no
//   per-round cap; repeat uses stack on the same future rounds
//   (`schedule_round_space_delivery` accumulates), which the B069-repeatable
//   contract case pins;
// - `RoundSpaceTargets::Offsets([1, 2])` resolves to the next two rounds and
//   rounds past 14 are dropped by the shared resolve/schedule rules
//   (docs/vocab-design/future-round-deliveries.md §4.4; Official Revised
//   Rules p.9-10 per the spec references), which the B069-round-13-cap
//   contract case pins;
// - the round-start gain is the shared
//   `CardEffect::StartRoundCollectOwnRoundSpace` pair used by A044/B018/D046,
//   so each placed vegetable is delivered when its round opens.
//
// The two own-turn windows follow the D046/B032/D162 declaration shape: the
// engine opens OwnTurnBeforeWork (and the retained-work OwnTurnAfterWork
// continuation) until the harvest sub-window wiring lands (Issue #2636), so
// the printed timing on other players' turns stays deferred exactly as for
// the sibling anytime cards. Spec: data/bga-card-specs/B069.json, test
// contract: data/bga-card-tests/B069.json (B069-normal / B069-not-activated /
// B069-round-13-cap / B069-repeatable).

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B069 陶工市 (Potters Market).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B069".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 1,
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
                    cost: vec![(Good::Clay, 3), (Good::Food, 2)],
                    payload: RoundSpacePayload::Good {
                        good: Good::Vegetable,
                        amount: 1,
                    },
                    targets: RoundSpaceTargets::Offsets(vec![1, 2]),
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
        can_play, card_set_for_game, verified_band_a_cards, verified_band_b_cards,
        verified_basic_card_set, AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind,
        CardEffect, CardKind, CommitBoundary, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{ActionWindow, AnytimePayload, FreeAction};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload};

    const CARD: &str = "B069";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B069.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B069.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b069_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "B069");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
        assert_eq!(definition.points, 1);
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
                        assert_eq!(*cost, vec![(Good::Clay, 3), (Good::Food, 2)]);
                        assert_eq!(
                            *payload,
                            RoundSpacePayload::Good {
                                good: Good::Vegetable,
                                amount: 1,
                            }
                        );
                        assert_eq!(*targets, RoundSpaceTargets::Offsets(vec![1, 2]));
                        assert!(
                            !allow_batch_quantity,
                            "one use is one printed payment of 3 clay + 2 food; repeats are separate uses"
                        );
                    }
                    other => panic!("unexpected B069 anytime action: {other:?}"),
                }
            }
            other => panic!("unexpected B069 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B069 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "陶工市");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 2 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 2);
        let anytime = &effects[0];
        assert_eq!(anytime["trigger"], "anytime");
        assert_eq!(anytime["optional"], true);
        assert_eq!(anytime["frequency"], "unlimited");
        assert_eq!(anytime["decision_owner"], "owner");
        assert_eq!(anytime["steps"][0]["operation"], "spend_resource",);
        assert_eq!(
            anytime["steps"][0]["params"],
            serde_json::json!({ "good": "clay", "amount": 3 })
        );
        assert_eq!(anytime["steps"][1]["operation"], "spend_resource");
        assert_eq!(
            anytime["steps"][1]["params"],
            serde_json::json!({ "good": "food", "amount": 2 })
        );
        assert_eq!(
            anytime["steps"][2]["params"]["kind"],
            "place_on_round_spaces"
        );
        assert_eq!(anytime["steps"][2]["params"]["good"], "vegetable");
        assert_eq!(anytime["steps"][2]["params"]["amount"], 1);
        assert_eq!(anytime["steps"][2]["params"]["rounds"], 2);
        assert_eq!(effects[1]["trigger"], "round_start");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("B069 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec![
                "B069-normal",
                "B069-not-activated",
                "B069-round-13-cap",
                "B069-repeatable",
            ]
        );
    }

    #[test]
    fn b069_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain B069 at every count.
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == CARD),
            "verified_band_b_cards chains no per-card definitions"
        );
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("B069 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 2)]);
            assert_eq!(card.points, 1);
        }
    }

    // ---------------- play path ----------------

    /// The printed play cost is 2 wood; no prerequisite is printed.
    #[test]
    fn b069_play_costs_two_wood() {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let def = set.definition(CARD).expect("B069 in the set");
        let mut player = Player::new(0, 0);
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "no wood must refuse the play"
        );
        player.supply.wood = 1;
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "1 wood is not the printed 2-wood cost"
        );
        player.supply.wood = 2;
        assert!(
            can_play(&set, def, &player, 5, 0),
            "the printed 2-wood cost allows the play"
        );
    }

    // ---------------- effect contract ----------------

    /// Two-player game where seat 0 owns B069 and sits to move in the
    /// pre-work window. B069 is kept out of the dealt hands so the fixture
    /// stays deterministic.
    fn game_with_b069() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 69,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        // Pin the start player to seat 0 so the B069 owner sits to move at
        // every advanced round start: `start_round` re-derives
        // `active_player` from `start_player`, so without this pin the owner
        // would rotate out of the own-turn window across the advances.
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        // Keep the card-points invariant (validate_card_points) true for the
        // fixture's manually played area, like the b041 scenario fixture.
        game.public.players[0].card_points += card_definition().points;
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

    /// The anytime placement of effect index 1 (0 is the round-start collect).
    fn b069_move() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    /// How many B069 vegetables are scheduled on `round`'s space.
    fn b069_vegetables(game: &Game, player: usize, round: u8) -> u32 {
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
                                    good: Good::Vegetable,
                                    amount: 1,
                                }
                    })
                    .count() as u32
            })
            .unwrap_or(0)
    }

    /// Pin the owner's stock to the contract setup values (the 2-player setup
    /// grants starting food, so the contract assertions read absolute counts).
    fn stock_owner(game: &mut Game, clay: u32, food: u32) {
        let owner = &mut game.public.players[0];
        owner.supply.clay = clay;
        owner.supply.food = food;
        owner.supply.vegetable = 0;
    }

    /// Contract B069-normal: paying 3 clay + 2 food in round 5 places
    /// 1 vegetable on the round 6 and round 7 spaces.
    #[test]
    fn b069_contract_normal_pays_and_places_on_the_next_two_rounds() {
        let mut game = game_with_b069();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 3, 2);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        assert!(
            game.legal_anytime_actions(0).contains(&b069_move()),
            "the placement must be offered with 3 clay + 2 food"
        );
        game.apply_free(0, b069_move())
            .expect("B069 placement must succeed");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "3 clay paid");
        assert_eq!(owner.supply.food, 0, "2 food paid");
        assert_eq!(b069_vegetables(&game, 0, 6), 1, "round 6 holds 1 vegetable");
        assert_eq!(b069_vegetables(&game, 0, 7), 1, "round 7 holds 1 vegetable");
    }

    /// Contract B069-not-activated: with fewer than 3 clay the action is
    /// neither offered nor applicable, and a failed use rolls back.
    #[test]
    fn b069_contract_not_activated_needs_full_clay_and_food() {
        let mut game = game_with_b069();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 2, 2);
        assert!(
            !game.legal_anytime_actions(0).contains(&b069_move()),
            "no offer without the full printed payment"
        );
        let hash_before = game.state_hash();
        assert!(game.apply_free(0, b069_move()).is_err());
        assert_eq!(game.state_hash(), hash_before, "failed use must roll back");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 2);
        assert_eq!(owner.supply.food, 2);
        assert_eq!(b069_vegetables(&game, 0, 6), 0);
        assert_eq!(b069_vegetables(&game, 0, 7), 0);

        // 2 food short is the same refusal.
        let mut game = game_with_b069();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 3, 1);
        assert!(!game.legal_anytime_actions(0).contains(&b069_move()));
        assert!(game.apply_free(0, b069_move()).is_err());
    }

    /// The printed "anytime" timing also opens on another player's turn.
    #[test]
    fn b069_is_accepted_on_another_players_turn() {
        let mut game = game_with_b069();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 3, 2);
        game.public.active_player = 1;
        assert!(game.legal_anytime_actions(0).contains(&b069_move()));
        game.apply_free(0, b069_move())
            .expect("B069 is printed at any time, including another player's turn");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0);
        assert_eq!(owner.supply.food, 0);
        assert_eq!(b069_vegetables(&game, 0, 6), 1);
        assert_eq!(b069_vegetables(&game, 0, 7), 1);
    }

    /// Contract B069-round-13-cap: activating in round 13 places 1 vegetable
    /// on round 14 only — no round 15 space exists — while the printed
    /// payment is paid in full; in round 14 nothing is offered any more and
    /// the round-14 vegetable is gained at that round start.
    #[test]
    fn b069_contract_round_13_places_only_round_14() {
        let mut game = game_with_b069();
        advance_to_round(&mut game, 13);
        stock_owner(&mut game, 3, 2);
        assert!(game.legal_anytime_actions(0).contains(&b069_move()));
        game.apply_free(0, b069_move())
            .expect("B069 placement must succeed in round 13");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "the full payment is still due");
        assert_eq!(owner.supply.food, 0);
        assert_eq!(
            b069_vegetables(&game, 0, 14),
            1,
            "round 14 holds 1 vegetable"
        );
        assert_eq!(
            b069_vegetables(&game, 0, 15),
            0,
            "no round 15 space exists to place on"
        );

        advance_to_round(&mut game, 14);
        assert!(
            !game.legal_anytime_actions(0).contains(&b069_move()),
            "no future round space remains in round 14"
        );
        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.vegetable, 1,
            "the round-start dispatch gains the round-14 vegetable"
        );
        assert_eq!(b069_vegetables(&game, 0, 14), 0, "the delivery is consumed");
    }

    /// Contract B069-repeatable: activating twice in round 5 stacks
    /// 2 vegetables on round 6 and 2 on round 7.
    #[test]
    fn b069_contract_repeatable_uses_stack() {
        let mut game = game_with_b069();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 6, 4);
        game.apply_free(0, b069_move())
            .expect("first use in the round");
        assert!(
            game.legal_anytime_actions(0).contains(&b069_move()),
            "いつでも has no per-round cap: a second use stays legal"
        );
        game.apply_free(0, b069_move())
            .expect("second use in the same round");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "both uses paid their 3 clay");
        assert_eq!(owner.supply.food, 0, "both uses paid their 2 food");
        assert_eq!(
            b069_vegetables(&game, 0, 6),
            2,
            "round 6 stacks 2 vegetables"
        );
        assert_eq!(
            b069_vegetables(&game, 0, 7),
            2,
            "round 7 stacks 2 vegetables"
        );
    }

    /// 各ラウンドのはじめにその野菜を得る: the placed vegetables are gained
    /// at the round starts of their rounds, per round and per card marker.
    #[test]
    fn b069_round_start_collects_the_placed_vegetables() {
        let mut game = game_with_b069();
        advance_to_round(&mut game, 5);
        stock_owner(&mut game, 3, 2);
        game.apply_free(0, b069_move())
            .expect("B069 placement must succeed");
        assert_eq!(game.public.players[0].supply.vegetable, 0);

        game.start_round().expect("round start must succeed");
        assert_eq!(game.public.round, 6);
        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.vegetable, 1,
            "round 6's start delivers its 1 vegetable"
        );
        assert_eq!(
            b069_vegetables(&game, 0, 6),
            0,
            "round 6's marker is consumed"
        );
        assert_eq!(
            b069_vegetables(&game, 0, 7),
            1,
            "round 7 keeps its vegetable for its own round start"
        );
    }
}
