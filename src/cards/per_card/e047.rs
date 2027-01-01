// E047 樹液採取器 (Syrup Tap) - per-card definition (Issue #3372).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, authoritative):
//   「アクションスペースから木を得るたびに、次のラウンドのラウンドスペースに
//     食料1を置く。そのラウンドのはじめにその食料を得る。」
// Each time you gain wood from an action space, place 1 food on the next
// round space; gain that food at the start of that round.
//
// Cost: 1 wood + 1 stone (fixed — the ledger `cost: unknown` is the '+'
// formatting, spec `play.cost` and the BGA wiki both read 1 木 + 1 石), 1
// printed point, no prerequisite, eligible at every player count (ledger
// `eligible_*` = unknown, so no count gate applies), stays in the played
// area.
//
// Mechanism (existing vocabulary only, no engine changes):
// - `CardEffect::AfterWorkerSpacePlaceOnRoundSpaces` over the action spaces
//   whose own effect grants wood — `Space::Forest` (3 wood), `Space::Copse`
//   (1), `Space::Grove` (2), A162 森の監督者's `Space::ForestClayGap`
//   (2 clay + 3 wood), and C162 森林所有者's `Space::ForestOwner` (4 wood for
//   owner, 3 wood for visitor) — with `RoundSpaceTargets::Offsets([1])`
//   places 1 food on the next round space. The trigger is space membership,
//   not a stock diff: wood a CARD grants during a work turn does not count
//   as "from an action space" (BGG ruling quoted below), and these spaces
//   refill to their base amount at every round start (`Game::start_round`),
//   so using one normally gains >= 1 wood.
// - `CardEffect::StartRoundCollectOwnRoundSpace` collects the owner's own
//   deliveries at that round's start. `schedule_round_space_delivery`
//   appends, so two wood uses in one round stack two food on the same next
//   round space (both collected together); targets past round 14 are
//   dropped by `schedule_round_space_deliveries` (round > 14 is skipped),
//   so a round-14 gain places nothing.
//
// Known boundaries (recorded, not guessed):
// - When another player visits C162 森林所有者 (`Space::ForestOwner`), the
//   owner passively receives 1 wood from the general supply without placing
//   a worker; that passive share is not dispatched as the owner's
//   `WorkerPlaced` action-space use (recorded boundary).
// - B042 森の宿屋 (`Space::ForestInn`) exchanges 5/7/9 wood for 8 wood plus
//   food (net +3/+1/-1 wood), and C104 コレクター (`Space::Collector`) lets
//   the owner pick wood optionally among 10 goods; neither is tracked by
//   space membership alone.
// - D116 樹木検査人's owner-only +1 wood/round space is registered in
//   `card_action_spaces` but has no reachable `Action` in the engine (no
//   construction site for `Detail::UseCardActionSpace` outside the typed
//   A039/B042/D051 protocol), so it is not listed here; revisit if that
//   protocol gains an action path.
// - Wood granted by a card during the same work turn (e.g. an occupation's
//   on-play gain played through Lessons, Kindling-Gatherer-style effects)
//   does NOT trigger: "No, you are gaining the wood from the card not
//   action space" (BGG thread below). The space-membership trigger
//   excludes those gains by design; a stock-diff trigger would not.
// - C117 補助作業員's orthogonal-adjacent wood passive fires after this
//   dispatch and is a card grant, not an action-space gain — correctly not
//   triggered (same boundary A048 records).
// - A mid-round accumulation move (E166) could in principle leave one of
//   these spaces at 0 wood; the printed text does not address that state
//   and no current test exercises it.
//
// Sources: ledger row E047 (data/bga-card-base-ledger.csv); spec
// data/bga-card-specs/E047.json citing the third-party BGA wiki
// https://agricola.cloudfree.jp/?p=2706 (ja, checked 2026-12-14 — cost
// 1W+1S, 1 VP, effect) and the Agricola Revised Edition Unofficial
// Compendium v4.1 (en, unofficial, checked 2026-12-14 — same cost/VP/
// effect); BGG "Kindling Gatherer + Syrup Tap"
// https://boardgamegeek.com/thread/3448283 (unofficial forum, 2025-01-26 —
// card-granted wood does not count as gained from an action space).
// Test contract: data/bga-card-tests/E047.json (5 cases).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload, Space};

/// Returns the CardDefinition for E047 樹液採取器 (Syrup Tap).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E047".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Stone, 1)],
        points: 1,
        effects: vec![
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![
                    Space::Forest,
                    Space::Copse,
                    Space::Grove,
                    Space::ForestClayGap,
                    Space::ForestOwner,
                ],
                targets: RoundSpaceTargets::Offsets(vec![1]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind,
        PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};

    const CARD: &str = "E047";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E047.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E047.json"
    ));

    /// The contract case ids in file order; the spec must reference exactly
    /// this set (validate_bga_card_specs.py checks both directions).
    const CONTRACT_CASES: [&str; 5] = [
        "E047-wood-gain",
        "E047-round-start",
        "E047-no-wood",
        "E047-double-wood-same-round",
        "E047-round-14-overflow",
    ];

    /// A game whose active seat already has E047 in the played area. The
    /// fixture does not pay the printed cost; the cost itself is pinned by
    /// the definition/spec assertions and `can_play` below.
    fn game_with_e047(players: usize, seed: u64) -> Game {
        let mut game = Game::with_cards(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            card_set_for_game(players, true),
        )
        .expect("valid card-enabled game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let owner = &mut game.public.players[seat];
        owner.played_cards.push(CARD.to_owned());
        owner.card_points += card_definition().points;
        game
    }

    /// Jump straight to `round` by moving cards from the hidden deck onto
    /// the revealed pile. `Game::start_round` reveals with
    /// `hidden_round_deck.pop()` (back of the deck), so this helper pops
    /// from the back too — removing from the front would reveal the wrong
    /// (late-stage) round cards and leave `revealed` inconsistent with the
    /// round, which makes a later `start_round` dispatch fail.
    /// `Game::validate` requires `revealed.len() == round`.
    fn advance_to_round(game: &mut Game, round: u8) {
        while (game.public.revealed.len() as u8) < round {
            let next = game
                .hidden_round_deck
                .pop()
                .expect("enough round cards to reach the target round");
            game.public.revealed.push(next);
        }
        game.public.round = round;
        game.validate().expect("round setup must be valid");
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e047_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1), (Good::Stone, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![
                        Space::Forest,
                        Space::Copse,
                        Space::Grove,
                        Space::ForestClayGap,
                        Space::ForestOwner,
                    ],
                    targets: RoundSpaceTargets::Offsets(vec![1]),
                    payloads: vec![RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ],
            "wood spaces -> 1 food on the next round space, collected at that round start"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("valid E047 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "樹液採取器");
        assert_eq!(spec["identity"]["name_en"], "Syrup Tap");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                { "good": "wood", "amount": 1 },
                { "good": "stone", "amount": 1 }
            ])
        );
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(
            spec["review"]["implementation_status"], "tested",
            "Issue #3372 records the implemented + unit-tested state"
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("valid E047 contract JSON");
        assert_eq!(contract["card_id"], CARD);
        let contract_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(
            contract_ids, CONTRACT_CASES,
            "contract order is the spec order"
        );
        assert_eq!(spec_ids, CONTRACT_CASES, "spec ids must match the contract");
    }

    // Issue #3372 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once in every player-count pool.
    #[test]
    fn e047_is_collected_exactly_once_and_joins_the_game_card_set() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "E047 must be collected exactly once by build.rs"
        );
        let expected = card_definition();
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let matches: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.id == CARD)
                .collect();
            assert_eq!(
                matches.len(),
                1,
                "E047 must register once for {players} players"
            );
            assert_eq!(
                matches[0], &expected,
                "the registered definition is this one"
            );
        }
    }

    /// Fixed 1 wood + 1 stone, no prerequisite, no round gate (rounds 1
    /// and 14 are both legal).
    #[test]
    fn e047_play_costs_one_wood_and_one_stone_with_no_round_gate() {
        let set = card_set_for_game(2, true);
        let card = set.definition(CARD).expect("E047 in the pool");
        let mut player = Player::new(0, 0);
        assert!(
            !can_play(&set, card, &player, 1, 0),
            "an empty supply cannot pay 1 wood + 1 stone"
        );
        player.supply.wood = 1;
        player.supply.stone = 1;
        assert!(can_play(&set, card, &player, 1, 0), "round 1");
        assert!(
            can_play(&set, card, &player, 14, 0),
            "round 14: no round gate"
        );
    }

    // ---------------- effect_only contract cases ----------------

    /// `E047-wood-gain`: round 5, one action-space gain of 2 wood (Forest
    /// carrying 2 wood — the contract's `gain_wood_from_action_space: 2`)
    /// places exactly 1 food on round 6's round space, marked by E047.
    #[test]
    fn e047_wood_gain_places_one_food_on_next_round_space() {
        let mut game = game_with_e047(2, 4705);
        advance_to_round(&mut game, 5);
        let seat = game.public.active_player;
        assert!(game.public.players[seat].round_space_deliveries.is_empty());
        let wood_before = game.public.players[seat].supply.wood;

        game.public.accumulations.insert(Space::Forest, 2);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("forest action must succeed");
        game.validate().expect("valid game state");

        let owner = &game.public.players[seat];
        assert_eq!(
            owner.supply.wood,
            wood_before + 2,
            "the space itself grants its 2 wood"
        );
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![6], "only the next round is marked");
        let deliveries = owner
            .round_space_deliveries
            .get(&6)
            .unwrap_or_else(|| panic!("round 6 must carry the E047 food"));
        assert_eq!(deliveries.len(), 1, "one wood-gain action places one food");
        assert_eq!(
            deliveries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }
        );
        assert_eq!(deliveries[0].card_id, CARD);
    }

    /// `E047-round-start`: the food placed on the next round space is gained
    /// at the start of that round (food_delta = 1) and the marker is
    /// consumed.
    #[test]
    fn e047_round_start_collects_placed_food() {
        let mut game = game_with_e047(2, 4706);
        advance_to_round(&mut game, 5);
        let seat = game.public.active_player;
        game.public.accumulations.insert(Space::Forest, 2);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("forest action must succeed");
        assert_eq!(
            game.public.players[seat]
                .round_space_deliveries
                .get(&6)
                .map(Vec::len),
            Some(1),
            "one food waits on round 6"
        );
        let food_before = game.public.players[seat].supply.food;

        game.start_round().expect("round 6 must start");
        game.validate().expect("valid game state");

        let owner = &game.public.players[seat];
        assert_eq!(
            owner.supply.food,
            food_before + 1,
            "the placed food is gained at the start of its round"
        );
        assert!(
            owner.round_space_deliveries.is_empty(),
            "the marker is consumed with the delivery"
        );
    }

    /// `E047-no-wood`: the Day Laborer space grants food, not wood, so the
    /// trigger never fires and nothing is marked (the action still resolves).
    #[test]
    fn e047_no_wood_action_space_places_nothing() {
        let mut game = game_with_e047(2, 4707);
        advance_to_round(&mut game, 5);
        let seat = game.public.active_player;
        let food_before = game.public.players[seat].supply.food;

        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("day laborer action must succeed");
        game.validate().expect("valid game state");

        let owner = &game.public.players[seat];
        assert_eq!(
            owner.supply.food,
            food_before + 2,
            "the space still grants its 2 food"
        );
        assert!(
            owner.round_space_deliveries.is_empty(),
            "no wood gained, nothing placed"
        );
    }

    /// `E047-double-wood-same-round`: two separate wood-gain actions by the
    /// owner in one round stack two food markers on the same next round
    /// space, and both are collected together at that round's start.
    #[test]
    fn e047_double_wood_same_round_stacks_two_food() {
        let mut game = game_with_e047(3, 4708);
        advance_to_round(&mut game, 5);
        let seat = game.public.active_player;

        game.public.accumulations.insert(Space::Forest, 2);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("forest action must succeed");
        // The turn passes to the other seats; the owner takes the second
        // wood space themselves so both gains are the owner's own.
        game.public.active_player = seat;
        game.public.accumulations.insert(Space::Grove, 2);
        game.apply(Action {
            space: Space::Grove,
            detail: Detail::None,
        })
        .expect("grove action must succeed");
        game.validate().expect("valid game state");

        let owner = &game.public.players[seat];
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![6], "both gains target the same next round");
        let deliveries = owner
            .round_space_deliveries
            .get(&6)
            .unwrap_or_else(|| panic!("round 6 must carry the E047 food"));
        assert_eq!(
            deliveries.len(),
            2,
            "one food per wood-gain action, stacked on one round space"
        );
        for delivery in deliveries {
            assert_eq!(
                delivery.payload,
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }
            );
            assert_eq!(delivery.card_id, CARD);
        }

        let food_before = owner.supply.food;
        game.start_round().expect("round 6 must start");
        let owner = &game.public.players[seat];
        assert_eq!(
            owner.supply.food,
            food_before + 2,
            "both stacked markers are collected at the round start"
        );
        assert!(owner.round_space_deliveries.is_empty());
    }

    /// `E047-round-14-overflow`: the game ends after round 14, so gaining
    /// wood in round 14 places nothing (there is no round-15 round space).
    #[test]
    fn e047_round_14_overflow_places_nothing() {
        let mut game = game_with_e047(2, 4709);
        advance_to_round(&mut game, 14);
        let seat = game.public.active_player;
        let wood_before = game.public.players[seat].supply.wood;

        game.public.accumulations.insert(Space::Forest, 3);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("round-14 forest action must succeed");
        game.validate().expect("valid game state");

        let owner = &game.public.players[seat];
        assert_eq!(
            owner.supply.wood,
            wood_before + 3,
            "the wood itself is still gained"
        );
        assert!(
            owner.round_space_deliveries.is_empty(),
            "no round 15 exists, so no food is placed"
        );
    }

    /// Four-player game with C162 森林所有者 in seat 0's hand and E047
    /// already played by `e047_seat`, matching the hand-construction idiom
    /// in `src/cards/per_card/c162.rs`.
    fn c162_game_with_e047(e047_seat: usize) -> Game {
        let set = card_set_for_game(4, true);
        assert!(
            set.definition("C162").is_some(),
            "C162 must be in the 4-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        hands[0].push("C162".to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != "C162")
                .map(|card| card.id.clone())
                .collect();
            deck.sort();
            let mut deck = deck.into_iter();
            for hand in &mut hands {
                let fixed = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(deck.by_ref().take(7 - fixed));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 4710,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("valid C162 + E047 four-player game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        let owner = &mut game.public.players[e047_seat];
        owner.played_cards.push(CARD.to_owned());
        owner.card_points += card_definition().points;
        game
    }

    fn play_c162(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C162".to_owned(),
            },
        })
        .expect("C162 is a free first occupation on Lessons");
        assert_eq!(
            game.public.card_action_spaces.space_for_card("C162"),
            Some(Space::ForestOwner)
        );
    }

    /// Using C162 森林所有者 (`Space::ForestOwner`) grants wood from an
    /// action space (4 wood for the owner, 3 wood for a visitor), so the
    /// acting player's E047 must place 1 food on round 2. The C162 owner's
    /// passive +1 wood share when another player visits does not trigger
    /// the owner's E047.
    #[test]
    fn e047_forest_owner_space_places_one_food_on_next_round_space() {
        // Owner uses ForestOwner -> +4 wood and 1 E047 food on round 2.
        let mut owner_game = c162_game_with_e047(0);
        play_c162(&mut owner_game);
        let owner_wood = owner_game.public.players[0].supply.wood;
        for space in [Space::DayLaborer, Space::Fishing, Space::ReedBank] {
            owner_game
                .apply(Action {
                    space,
                    detail: Detail::None,
                })
                .expect("ordinary turn before ForestOwner");
        }
        assert_eq!(owner_game.public.active_player, 0);
        owner_game
            .apply(Action {
                space: Space::ForestOwner,
                detail: Detail::None,
            })
            .expect("owner uses ForestOwner");
        owner_game.validate().expect("valid game state");
        let owner = &owner_game.public.players[0];
        assert_eq!(owner.supply.wood, owner_wood + 4);
        let deliveries = owner
            .round_space_deliveries
            .get(&2)
            .expect("round 2 must carry the E047 food from ForestOwner");
        assert_eq!(deliveries.len(), 1);
        assert_eq!(deliveries[0].card_id, CARD);
        assert_eq!(
            deliveries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }
        );

        // Visitor with E047 uses ForestOwner -> +3 wood and 1 E047 food on round 2.
        let mut visitor_game = c162_game_with_e047(1);
        play_c162(&mut visitor_game);
        assert_eq!(visitor_game.public.active_player, 1);
        let visitor_wood = visitor_game.public.players[1].supply.wood;
        visitor_game
            .apply(Action {
                space: Space::ForestOwner,
                detail: Detail::None,
            })
            .expect("visitor uses ForestOwner");
        visitor_game.validate().expect("valid game state");
        let visitor = &visitor_game.public.players[1];
        assert_eq!(visitor.supply.wood, visitor_wood + 3);
        let visitor_deliveries = visitor
            .round_space_deliveries
            .get(&2)
            .expect("round 2 must carry the visitor's E047 food");
        assert_eq!(visitor_deliveries.len(), 1);
        assert_eq!(visitor_deliveries[0].card_id, CARD);
        assert_eq!(
            visitor_deliveries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }
        );

        // C162 owner with E047 receives passive +1 wood when seat 1 visits,
        // which is recorded as outside WorkerPlaced space membership.
        let mut passive_game = c162_game_with_e047(0);
        play_c162(&mut passive_game);
        let passive_owner_wood = passive_game.public.players[0].supply.wood;
        passive_game
            .apply(Action {
                space: Space::ForestOwner,
                detail: Detail::None,
            })
            .expect("visitor uses ForestOwner");
        passive_game.validate().expect("valid game state");
        assert_eq!(
            passive_game.public.players[0].supply.wood,
            passive_owner_wood + 1
        );
        assert!(passive_game.public.players[0].round_space_deliveries.is_empty());
    }
}
