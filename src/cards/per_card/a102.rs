// A102 小売人 (Grocer) - per-card definition (Issue #3316).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row A102 `card_text`, the
// authoritative source named by the Issue):
//   「このカードの上に図の通りに品物を重ねる。いつでも食料1を払えば一番上の
//     品物を購入できる。（下から野菜、葦、レンガ、野菜、石材、葦、小麦、木材）」
// On play, pile 8 goods from the general supply on this card in the diagram's
// bottom-to-top order: vegetable, reed, clay, vegetable, stone, reed, grain,
// wood. At any time the owner may pay 1 food from their supply to buy the
// single top good into their supply. Cost: none, 0 printed points, no
// prerequisite (ledger row A102; eligible 2/3/4 players = yes), played area.
//
// Sources checked (stated in our own words; no rulebook PDF or card image is
// included in this repository or PR):
// - Primary, official: Lookout Games, "Agricola: Revised Edition" English
//   Appendix (2016), §10 "The Scoring in Detail / Grain and Vegetables",
//   https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf
//   (checked 2026-12-24): prints Grocer A102* ("pile the following goods on
//   this card as shown in the illustration; at any time you can buy the top
//   good for 1 food") and explicitly states "The Grocer offers you grain and
//   vegetables. These crops do not belong to you as long as they remain on the
//   card." §5 "Goods / Costs" likewise requires payment from the owner's
//   supply and states that goods on cards are not in the supply.
// - Primary, official: Lookout Games, "Agricola: Revised Edition" English
//   Rules (2016), https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf
//   (checked 2026-12-24): "at any time" conversions use goods in the player's
//   supply (p.10).
// - Tournament-official compendium (derived from Uwe Rosenberg / Hanno Girke
//   clarifications and community rulings, not a Lookout publication):
//   Agricola Norge Compendium, Oddbjørn Nødland, 2024-01-01, Grocer (E184),
//   https://agricola.no/wp-content/uploads/2024/07/compendium.pdf
//   (checked 2026-12-24): lists the same bottom-to-top order (vegetable, reed,
//   clay, wood, vegetable, stone, grain, reed in the EIK numbering) and adds
//   that the piled resources come from the general supply and are not part of
//   the personal supply until bought.
// - Unofficial forum cross-check: BoardGameGeek thread 3055280
//   https://boardgamegeek.com/thread/3055280/does-grocer-stack-goods-top-bottom-or-bottom-top
//   (2023-03-28, checked 2026-12-24): confirms the revised printed card
//   specifies "from bottom to top", so wood is the initial top good.
// These all agree with the ledger `card_text` and with
// data/bga-card-specs/A102.json / data/bga-card-tests/A102.json.
//
// Mechanism (existing infrastructure plus one card-specific tail Variant):
// - On play, `CardEffect::CardStackLoad` loads the ordered LIFO stack into
//   `PublicState::card_stacks` via the engine's already-wired
//   `Game::load_played_card_stacks` (bottom = index 0, top = last). The goods
//   come from the general supply; no supply deduction at play time.
// - The purchase is a V10 anytime free action (`AnytimeSpec` with
//   `AnytimeActionKind::TakeTopFromCardStack { cost: [(Food, 1)] }`, the
//   existing "anytime take the top of this card's own ordered stack"
//   vocabulary that B083 泥溜り added; no new enum variant is introduced).
//   Paying 1 food pops exactly the top `CardStackToken::Good` and credits it
//   to the owner's supply; an empty stack is pruned so `PublicState::validate`
//   stays satisfied.
// - The declared `allowed_windows` are the owner's own-turn windows
//   (`OwnTurnBeforeWork` / `OwnTurnAfterWork`), the same shared-window reading
//   every existing いつでも card (e.g. D114) implements while the cross-turn
//   and post-final-harvest anytime windows remain tracked in Issue #2636.
//   Unbought goods stay in `card_stacks`, outside `Player::supply` and outside
//   `total_crop`, so they never count toward end-game scoring.
// - build.rs auto-collects this file into `all_per_card_definitions()`, which
//   `verified_band_a_cards()` chains, joining the 2/3/4-player deal pools.
// Spec: data/bga-card-specs/A102.json; contract: data/bga-card-tests/A102.json.

use crate::card_stack::CardStackToken;
use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// The printed bottom-to-top pile: vegetable, reed, clay, vegetable, stone,
/// reed, grain, wood (wood starts on top).
pub fn pile_bottom_to_top() -> Vec<CardStackToken> {
    vec![
        CardStackToken::Good(Good::Vegetable),
        CardStackToken::Good(Good::Reed),
        CardStackToken::Good(Good::Clay),
        CardStackToken::Good(Good::Vegetable),
        CardStackToken::Good(Good::Stone),
        CardStackToken::Good(Good::Reed),
        CardStackToken::Good(Good::Grain),
        CardStackToken::Good(Good::Wood),
    ]
}

/// The `Anytime` effect is the second effect of the definition (index 1).
#[cfg(test)]
pub const BUY_EFFECT_INDEX: u8 = 1;

/// Returns the CardDefinition for A102 小売人 (Grocer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A102".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::CardStackLoad {
                tokens: pile_bottom_to_top(),
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::TakeTopFromCardStack {
                    cost: vec![(Good::Food, 1)],
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, pile_bottom_to_top, CardStackToken};
    use crate::card_stack::{get_stack, CardStack, CardStackKey, CardStackMode};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards,
        AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind, CardEffect, CardKind, CardSet,
        CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, Good, Player, Space};
    use crate::pending::{PendingDecision, PendingKind};
    use crate::score::score;

    const CARD: &str = "A102";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A102.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A102.json"
    ));

    fn buy_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: super::BUY_EFFECT_INDEX,
            payload: AnytimePayload::Simple,
        }
    }

    fn has_buy_offer(game: &Game) -> bool {
        game.legal_anytime_actions(0).contains(&buy_action())
    }

    fn stack_items(game: &Game) -> Vec<CardStackToken> {
        get_stack(&game.public.card_stacks, 0, CARD)
            .expect("A102 card stack")
            .items_bottom_to_top()
            .to_vec()
    }

    /// 2-player game from the registered pool with A102 in seat 0's hand
    /// (7 occupations + 7 minors per seat, the A103 hand shape).
    fn game_with_a102_in_hand(players: usize) -> Game {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition(CARD).is_some(),
            "A102 must be in the {players}-player pool"
        );
        let mut hands = vec![Vec::new(); players];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::Occupation {
                    6
                } else {
                    7
                };
                hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 102,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("A102 scenario game must be constructible")
    }

    /// Game where seat 0 has played A102 through the Lessons action (so the
    /// engine's on-play stack loader ran), with no synthetic state edits: the
    /// worker move rotates `active_player` to seat 1. Stays replay-consistent
    /// for save/load tests; contract tests enter seat 0's own-turn window via
    /// `in_owner_window`.
    fn game_with_a102_played() -> Game {
        let mut game = game_with_a102_in_hand(2);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("A102 has no cost and no prerequisite");
        game
    }

    /// Enter seat 0's own-turn anytime window for effect-only contract checks.
    /// This fixture-only seat restore is never used before a save/replay check.
    fn in_owner_window(game: &mut Game) {
        game.public.active_player = 0;
    }

    /// Effect-only contract fixture: A102 played, `food` food and empty
    /// building-resource/crop stocks in seat 0's supply, owner active.
    fn contract_game(food: u32) -> Game {
        let mut game = game_with_a102_played();
        in_owner_window(&mut game);
        game.public.players[0].supply.food = food;
        game.public.players[0].supply.grain = 0;
        game.public.players[0].supply.vegetable = 0;
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 0;
        game.public.players[0].supply.reed = 0;
        game.public.players[0].supply.stone = 0;
        game
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a102_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "A102 prints no play cost");
        assert_eq!(definition.points, 0, "A102 prints no points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::CardStackLoad { tokens }, CardEffect::Anytime(spec)] => {
                assert_eq!(*tokens, pile_bottom_to_top());
                assert_eq!(
                    spec.allowed_windows,
                    vec![
                        AnytimeWindowKind::OwnTurnBeforeWork,
                        AnytimeWindowKind::OwnTurnAfterWork,
                    ]
                );
                assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                assert_eq!(spec.commit_boundary, CommitBoundary::ReversibleUntilBarrier);
                assert!(!spec.triggers_downstream);
                assert_eq!(
                    spec.action,
                    AnytimeActionKind::TakeTopFromCardStack {
                        cost: vec![(Good::Food, 1)],
                    }
                );
            }
            other => panic!("unexpected A102 effects: {other:?}"),
        }
        assert_eq!(super::BUY_EFFECT_INDEX, 1);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A102 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "小売人");
        assert_eq!(spec["identity"]["name_en"], "Grocer");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["goods"],
            serde_json::json!([
                "vegetable", "reed", "clay", "vegetable", "stone", "reed", "grain", "wood"
            ])
        );
        assert_eq!(spec["effects"][1]["trigger"], "passive");
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 1 })
        );
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A102 contract");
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
            vec!["A102-normal", "A102-order", "A102-not-triggered"]
        );
    }

    // Issue #3316 completion condition: auto-collected by build.rs and
    // registered exactly once in the default A-band chain.
    #[test]
    fn a102_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    #[test]
    fn a102_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("A102 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects.len(), 2);
        }
    }

    // ---------------- play legality and on-play pile ----------------

    #[test]
    fn a102_needs_no_cost_and_no_prerequisite() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = set.definition(CARD).expect("A102 in set");
        for round in [1_u8, 7, 14] {
            assert!(
                can_play(&set, card, &Player::new(0, 0), round, 0),
                "round {round}"
            );
        }
    }

    /// Playing A102 loads the 8 printed goods from the general supply onto the
    /// card in the exact bottom-to-top diagram order, with wood on top; the
    /// owner's supply is untouched and no decision is queued.
    #[test]
    fn a102_on_play_loads_the_printed_eight_good_stack() {
        let mut game = game_with_a102_in_hand(2);
        let before = game.public.players[0].supply.clone();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("A102 has no cost and no prerequisite");
        assert_eq!(game.public.players[0].supply, before, "goods come from supply");
        assert!(game.pending.is_none());
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert_eq!(stack_items(&game), pile_bottom_to_top());
        assert_eq!(game.public.card_stacks.iter().count(), 1);
        assert_eq!(
            game.public.card_stacks.get(&CardStackKey {
                player: 0,
                card_id: CARD.to_owned()
            }),
            Some(&CardStack::new_stack(pile_bottom_to_top()))
        );
    }

    // ---------------- anytime purchase (contract A102-normal / A102-order) ----------------

    #[test]
    fn a102_buys_the_top_good_for_one_food() {
        // Contract A102-normal: 1 food buys the wood on top, leaving the other
        // 7 goods stacked in their original order.
        let mut game = contract_game(1);
        assert!(has_buy_offer(&game), "1 food and a full pile offer the purchase");
        game.apply_free(0, buy_action())
            .expect("the top-good purchase");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 0, "1 food paid to the general supply");
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.vegetable, 0);
        assert_eq!(
            stack_items(&game),
            pile_bottom_to_top()[..7].to_vec(),
            "the remaining 7 goods keep their order"
        );
        assert!(!has_buy_offer(&game), "0 food cannot buy");
    }

    #[test]
    fn a102_buying_all_eight_follows_top_to_bottom_order() {
        // Contract A102-order: with 8 food, eight purchases yield wood, grain,
        // reed, stone, vegetable, clay, reed, vegetable in that exact order,
        // costing 8 food, and then prune the empty stack.
        let mut game = contract_game(8);
        let mut gained = Vec::new();
        for step in 0..8 {
            assert!(
                has_buy_offer(&game),
                "purchase {step} must be offered while the stack is non-empty"
            );
            let before = game.public.players[0].supply.clone();
            game.apply_free(0, buy_action())
                .expect("purchase while food and goods remain");
            let after = &game.public.players[0].supply;
            assert_eq!(after.food, before.food - 1, "each purchase costs 1 food");
            let delta = [
                (Good::Wood, after.wood - before.wood),
                (Good::Clay, after.clay - before.clay),
                (Good::Reed, after.reed - before.reed),
                (Good::Stone, after.stone - before.stone),
                (Good::Grain, after.grain - before.grain),
                (Good::Vegetable, after.vegetable - before.vegetable),
            ];
            let changed: Vec<Good> = delta
                .into_iter()
                .filter(|(_, amount)| *amount > 0)
                .map(|(good, amount)| {
                    assert_eq!(amount, 1, "one unit gained per purchase");
                    good
                })
                .collect();
            assert_eq!(changed.len(), 1, "exactly one good gained per purchase");
            gained.push(changed[0]);
        }
        assert_eq!(
            gained,
            vec![
                Good::Wood,
                Good::Grain,
                Good::Reed,
                Good::Stone,
                Good::Vegetable,
                Good::Clay,
                Good::Reed,
                Good::Vegetable,
            ],
            "initial pile is bottom-to-top vegetable, reed, clay, vegetable, stone, reed, grain, wood"
        );
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 0, "8 food paid in total");
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.clay, 1);
        assert_eq!(player.supply.reed, 2);
        assert_eq!(player.supply.stone, 1);
        assert_eq!(player.supply.grain, 1);
        assert_eq!(player.supply.vegetable, 2);
        assert!(
            game.public.card_stacks.is_empty(),
            "the emptied stack is pruned for PublicState::validate"
        );
        assert!(game.validate().is_ok(), "final state must validate");
        assert!(!has_buy_offer(&game), "exhausted pile offers no purchase");
    }

    /// Contract A102-not-triggered: an empty pile offers no purchase, and a
    /// forged free action changes nothing even when the owner can pay.
    #[test]
    fn a102_empty_stack_offers_no_purchase() {
        let mut game = contract_game(1);
        crate::card_stack::remove_stack(&mut game.public.card_stacks, 0, CARD);
        assert!(!has_buy_offer(&game), "no top good means no purchase");
        let before = game.public.players[0].clone();
        let stacks_before = game.public.card_stacks.clone();
        assert!(game.apply_free(0, buy_action()).is_err());
        assert_eq!(game.public.players[0], before, "no payment, no good gained");
        assert_eq!(game.public.card_stacks, stacks_before);
    }

    #[test]
    fn a102_insufficient_food_offers_no_purchase() {
        let mut game = contract_game(0);
        assert!(!has_buy_offer(&game));
        let before = game.public.players[0].clone();
        let stacks_before = game.public.card_stacks.clone();
        assert!(game.apply_free(0, buy_action()).is_err());
        assert_eq!(game.public.players[0], before, "no partial payment");
        assert_eq!(game.public.card_stacks, stacks_before);
        assert_eq!(stack_items(&game), pile_bottom_to_top());
    }

    /// Official 2016 Appendix §10: "The Grocer offers you grain and
    /// vegetables. These crops do not belong to you as long as they remain on
    /// the card." The piled goods live in `card_stacks`, not in the supply or
    /// on fields, so they never score.
    #[test]
    fn a102_unbought_crops_do_not_count_toward_scoring() {
        let game = contract_game(0);
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.vegetable, 0);
        assert_eq!(player.total_crop(Crop::Grain), 0);
        assert_eq!(player.total_crop(Crop::Vegetable), 0);
        let result = score(player);
        assert_eq!(result.categories["grain"], -1, "0 grain scores -1");
        assert_eq!(result.categories["vegetables"], -1, "0 vegetables score -1");
    }

    // ---------------- anytime window guards (shared V10 boundary, #2636) ----------------

    #[test]
    fn a102_anytime_is_rejected_on_another_players_turn() {
        let mut game = contract_game(5);
        game.public.active_player = 1;
        assert!(!game.legal_anytime_actions(0).contains(&buy_action()));
        assert!(game.apply_free(0, buy_action()).is_err());
        assert_eq!(game.public.players[0].supply.food, 5);
        assert_eq!(stack_items(&game), pile_bottom_to_top());
    }

    #[test]
    fn a102_anytime_is_rejected_while_a_decision_is_pending() {
        let mut game = contract_game(5);
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::HarvestFeedingPlans,
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, buy_action()).is_err());
        assert_eq!(game.public.players[0].supply.food, 5);
        assert_eq!(stack_items(&game), pile_bottom_to_top());
    }

    #[test]
    fn a102_real_saved_stack_must_match_logged_replay() {
        let mut game = game_with_a102_played();
        assert_eq!(game.public.active_player, 1);
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0);
        assert!(has_buy_offer(&game));
        let before = game.public.players[0].supply.clone();
        game.apply_free(0, buy_action()).unwrap();
        assert_eq!(game.public.players[0].supply.food, before.food - 1);
        assert_eq!(game.public.players[0].supply.wood, before.wood + 1);
        assert_eq!(stack_items(&game), pile_bottom_to_top()[..7].to_vec());
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );

        // A different valid good on the same stack must not replace the
        // actual remaining top grain in a restamped save.
        let mut forged = game.clone();
        let stack =
            crate::card_stack::get_stack_mut(&mut forged.public.card_stacks, 0, CARD).unwrap();
        assert_eq!(stack.pop().unwrap(), CardStackToken::Good(Good::Grain));
        stack.push(CardStackToken::Good(Good::Stone)).unwrap();
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved A102 stack"), "{error}");
    }

    #[test]
    fn a102_stack_and_purchase_survive_save_and_load() {
        // The saved position is strictly replay-consistent (only the Lessons
        // play is logged, no synthetic supply/seat edits), so load_json's
        // logged-action replay check succeeds.
        let mut game = game_with_a102_played();
        let food_before = game.public.players[0].supply.food;
        assert_eq!(stack_items(&game), pile_bottom_to_top());
        let saved = game.save_json().expect("save JSON");
        let mut loaded = Game::load_json(&saved).expect("load JSON");
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.public.card_stacks, game.public.card_stacks);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());

        // The same owner-window purchase runs on both the original and the
        // loaded game; the resulting public state, hashes and remaining stack
        // must stay identical.
        in_owner_window(&mut game);
        in_owner_window(&mut loaded);
        assert!(has_buy_offer(&loaded));
        game.apply_free(0, buy_action())
            .expect("buy the top wood on the original");
        loaded
            .apply_free(0, buy_action())
            .expect("buy the top wood after load");
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
        assert_eq!(game.public.players[0].supply.food, food_before - 1);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(stack_items(&loaded), pile_bottom_to_top()[..7].to_vec());
        assert_eq!(
            loaded.public.card_stacks.get(&CardStackKey {
                player: 0,
                card_id: CARD.to_owned()
            }),
            Some(&CardStack::new_stack(pile_bottom_to_top()[..7].to_vec()))
        );
        assert_eq!(loaded.public.card_stacks.iter().count(), 1);
        assert_eq!(
            get_stack(&loaded.public.card_stacks, 0, CARD)
                .expect("A102 stack survives load")
                .mode(),
            CardStackMode::Stack
        );
    }
}
