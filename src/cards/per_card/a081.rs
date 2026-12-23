// A081 一時保管庫 (Interim Storage) - per-card definition (Issue #2851, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「レンガ/葦/石材の累積スペースを使うたびに、木材/レンガ/葦を1つこの
//     カードの上に置く。ラウンド7、11、14のはじめにカードの上の品物を
//     全てストックに移す。」
// Each time you use a clay / reed / stone accumulation space, place 1
// wood / clay / reed ON this card (from the general supply, the shared
// rule for goods placed on cards); at the beginning of rounds 7, 11 and 14
// move EVERY good on the card into your stock.
//
// The ledger card_text and data/bga-card-specs/A081.json agree (no reading
// split to resolve), so the goods mapping is exactly:
//   ClayPit / Hollow (clay accumulation spaces) -> 1 wood
//   ReedBank (reed accumulation space)          -> 1 clay
//   WesternQuarry / EasternQuarry (stone accumulation spaces) -> 1 reed
// Hollow is the 3/4-player clay accumulation space (spec note, checked
// 2026-11-09 against agricola.cloudfree.jp ?p=3344); at 2 players the space
// does not exist, so that arm simply never fires there. Wood-only spaces
// (Forest/Copse/Grove) and the Resource Market are out of scope by the
// printed category list.
//
// Deposit half: five existing `AfterWorkerPlaceOnCard` effects — the shared
// vocabulary places the counter from the GENERAL supply onto the card's
// `public.card_accumulations` ledger, one effect per printed space.
//
// Collect half: the printed "move ALL goods at the start of rounds 7/11/14"
// has no fixed amount and IS round-restricted, so neither
// `StartRoundGainFromCard` (fixed amount, fires every round) nor
// `MoveAllCardCounterToSupply` (threshold-triggered on placement) expresses
// it. The card rides the dedicated round-start variant
// `StartRoundMoveAllFromCardInRounds` added with this card (the task
// explicitly allows a card-specific implementation instead of a shared
// vocabulary task); the handler drains the wood/clay/reed card counters
// into the owner's supply at the dispatcher's RoundStart site
// (src/card_events/counters.rs).
//
// The pre-existing standalone helper `crate::threshold_and_cache_ops::
// TemporaryStorageCard` (same printed mapping) is not wired into the engine
// anywhere and stays untouched; the dispatcher path above is the production
// wiring for this card.
//
// Spec: data/bga-card-specs/A081.json, test contract:
// data/bga-card-tests/A081.json. The ledger keeps
// `implementation_status: not_started` for this wave and the spec JSON must
// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
// flip is left to the batch step that owns the ledger CSV.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundFilter};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A081 一時保管庫 (Interim Storage).
///
/// Minor improvement, cost 2 food, 0 printed points, no prerequisite.
/// Clay/reed/stone accumulation-space uses stack wood/clay/reed on the
/// card; the card empties into the owner's stock at the start of rounds
/// 7, 11 and 14.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A081".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![
            // 「レンガ...の累積スペースを使うたびに、木材...を1つ」
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::ClayPit,
                good: Good::Wood,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::Hollow,
                good: Good::Wood,
                amount: 1,
            },
            // 「葦の累積スペース...レンガを1つ」
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::ReedBank,
                good: Good::Clay,
                amount: 1,
            },
            // 「石材の累積スペース...葦を1つ」
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::WesternQuarry,
                good: Good::Reed,
                amount: 1,
            },
            CardEffect::AfterWorkerPlaceOnCard {
                space: Space::EasternQuarry,
                good: Good::Reed,
                amount: 1,
            },
            // 「ラウンド7、11、14のはじめにカードの上の品物を全てストックに移す」
            CardEffect::StartRoundMoveAllFromCardInRounds {
                rounds: RoundFilter::new(vec![7, 11, 14]),
                goods: vec![Good::Wood, Good::Clay, Good::Reed],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_after_worker_with_accumulations;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
        PostPlayDestination, RoundFilter,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "A081";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A081.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A081.json"
    ));

    fn card_counters(game: &Game, seat: usize) -> BTreeMap<Good, u32> {
        game.public
            .card_accumulations
            .get(&seat)
            .and_then(|cards| cards.get(CARD))
            .cloned()
            .unwrap_or_default()
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a081_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A081");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 2)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::AfterWorkerPlaceOnCard {
                space: Space::ClayPit,
                good: Good::Wood,
                amount: 1,
            }, CardEffect::AfterWorkerPlaceOnCard {
                space: Space::Hollow,
                good: Good::Wood,
                amount: 1,
            }, CardEffect::AfterWorkerPlaceOnCard {
                space: Space::ReedBank,
                good: Good::Clay,
                amount: 1,
            }, CardEffect::AfterWorkerPlaceOnCard {
                space: Space::WesternQuarry,
                good: Good::Reed,
                amount: 1,
            }, CardEffect::AfterWorkerPlaceOnCard {
                space: Space::EasternQuarry,
                good: Good::Reed,
                amount: 1,
            }, CardEffect::StartRoundMoveAllFromCardInRounds { rounds, goods }] => {
                assert_eq!(
                    rounds.rounds,
                    vec![7, 11, 14],
                    "the printed release rounds are 7, 11 and 14"
                );
                assert_eq!(
                    goods,
                    &vec![Good::Wood, Good::Clay, Good::Reed],
                    "every good the card can hold moves at the release rounds"
                );
            }
            other => panic!("unexpected A081 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A081 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 2 }])
        );
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let deposit = &spec["effects"][0];
        assert_eq!(deposit["trigger"], "after_worker_space");
        assert_eq!(deposit["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            deposit["conditions"][0]["params"]["spaces"],
            serde_json::json!([
                "clay_pit",
                "hollow",
                "reed_bank",
                "western_quarry",
                "eastern_quarry"
            ])
        );
        let params = &deposit["steps"][0]["params"];
        assert_eq!(
            params["mapping"],
            serde_json::json!({
                "clay_pit": "wood",
                "hollow": "wood",
                "reed_bank": "clay",
                "western_quarry": "reed",
                "eastern_quarry": "reed",
            })
        );
        assert_eq!(params["amount_per_use"], 1);
        assert_eq!(params["kind"], "stack_goods_on_card");
        assert_eq!(deposit["optional"], false);
        assert_eq!(deposit["frequency"], "every_use");
        let collect = &spec["effects"][1];
        assert_eq!(collect["trigger"], "round_start");
        assert_eq!(collect["conditions"][0]["predicate"], "round_in");
        assert_eq!(
            collect["conditions"][0]["params"]["values"],
            serde_json::json!([7, 11, 14])
        );
        assert_eq!(
            collect["steps"][0]["params"]["kind"],
            "move_all_goods_on_card_to_supply"
        );
        assert_eq!(collect["optional"], false);
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A081 contract");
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
        for required in ["A081-normal", "A081-kept", "A081-round-start"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a081_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which the registered game set chains:
        // the registered pool must therefore contain A081 at every count.
        assert!(all_per_card_definitions().iter().any(|c| c.id == CARD));
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A081 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Food, 2)]);
            assert_eq!(card.points, 0);
        }
    }

    /// The printed cost is 2 food: 1 food refuses the play, 2 food allows it.
    #[test]
    fn a081_requires_two_food_to_play() {
        let set = card_set_for_game(2, true);
        let def = set.definition(CARD).expect("A081 in the 2-player pool");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Food, 1);
        assert!(!can_play(&set, def, &player, 1, 0), "1 food must refuse");
        player.supply.set(Good::Food, 2);
        assert!(can_play(&set, def, &player, 1, 0), "2 food must allow");
    }

    // ---------------- deposit half ----------------

    /// Unit harness around the production after-worker dispatcher
    /// (`resolve_phase` walks only the actor's played cards, so dispatching
    /// as another seat is how the owner-only boundary is exercised — the
    /// same fixture shape as src/card_events/counter_card_tests.rs).
    struct UnitCtx {
        set: CardSet,
        players: Vec<Player>,
        cards: crate::cards::CardState,
        accumulations: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>>,
    }

    impl UnitCtx {
        fn new() -> Self {
            let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
            players[0].played_cards = vec![CARD.to_owned()];
            Self {
                set: CardSet {
                    definitions: vec![card_definition()],
                },
                players,
                cards: crate::cards::CardState::default(),
                accumulations: BTreeMap::new(),
            }
        }

        /// Runs one worker placement of `actor` on `space` through the
        /// production dispatcher (no board/turn constraints).
        fn use_space(&mut self, actor: usize, space: Space) {
            let mut market: Vec<crate::model::Improvement> = Vec::new();
            let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            let used_spaces = BTreeSet::new();
            let mut public_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
            let animal_accumulations: BTreeMap<Space, u32> = BTreeMap::new();
            let mut event_budget = 64;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;
            let mut well_food_schedule: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
            dispatch_after_worker_with_accumulations(
                &self.set,
                actor,
                space,
                None,
                &mut self.cards,
                &mut self.players,
                &mut self.accumulations,
                &mut market,
                &mut delayed_well,
                5,
                0,
                &used_spaces,
                &mut public_accumulations,
                &animal_accumulations,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
                &mut well_food_schedule,
            )
            .expect("after-worker dispatch");
        }
    }

    /// Contract A081-normal: using the clay / reed / stone accumulation
    /// spaces stacks 1 wood / clay / reed on the card respectively, and the
    /// Hollow arm (the 3/4-player clay space) stacks wood the same way.
    #[test]
    fn a081_normal_stacks_the_printed_good_for_every_accumulation_space() {
        let mut ctx = UnitCtx::new();
        ctx.use_space(0, Space::ClayPit);
        ctx.use_space(0, Space::ReedBank);
        ctx.use_space(0, Space::WesternQuarry);
        let counters = ctx
            .accumulations
            .get(&0)
            .and_then(|cards| cards.get(CARD))
            .expect("the deposit arms must run");
        assert_eq!(counters.get(&Good::Wood), Some(&1), "clay pit -> wood");
        assert_eq!(counters.get(&Good::Clay), Some(&1), "reed bank -> clay");
        assert_eq!(counters.get(&Good::Reed), Some(&1), "quarry -> reed");

        // The remaining two printed arms: Hollow stacks wood too, and the
        // second quarry stacks reed on top of the first.
        ctx.use_space(0, Space::Hollow);
        ctx.use_space(0, Space::EasternQuarry);
        let counters = ctx
            .accumulations
            .get(&0)
            .and_then(|cards| cards.get(CARD))
            .expect("the deposit arms must run");
        assert_eq!(counters.get(&Good::Wood), Some(&2), "hollow -> wood");
        assert_eq!(counters.get(&Good::Reed), Some(&2), "both quarries -> reed");
        // Wood-only spaces are outside the printed category list.
        ctx.use_space(0, Space::Forest);
        let counters = ctx
            .accumulations
            .get(&0)
            .and_then(|cards| cards.get(CARD))
            .expect("the deposit arms must run");
        assert_eq!(counters.get(&Good::Wood), Some(&2), "forest never stacks");
    }

    /// The deposit fires on the OWNER's placement only: another seat using
    /// an accumulation space never stacks onto the owner's card.
    #[test]
    fn a081_only_the_owners_own_space_use_stacks_goods() {
        let mut ctx = UnitCtx::new();
        ctx.use_space(0, Space::ClayPit);
        ctx.use_space(1, Space::ReedBank);
        let counters = ctx
            .accumulations
            .get(&0)
            .and_then(|cards| cards.get(CARD))
            .expect("the owner's clay-pit use must run");
        assert_eq!(
            counters.get(&Good::Wood),
            Some(&1),
            "the owner's own clay-pit use stacks wood"
        );
        assert_eq!(
            counters.get(&Good::Clay),
            None,
            "another seat's reed-bank use never stacks onto the owner's card"
        );
        assert!(
            !ctx.accumulations.contains_key(&1),
            "seat 1 plays no cards, so nothing stacks for seat 1"
        );
    }

    // ---------------- real-engine behaviour ----------------

    /// A 2-player game with A081 in seat 0's hand and seat 0 starting
    /// (a070-style fixed 7+7 hands per seat).
    fn game_with_a081_in_hand() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(
            cards.definition(CARD).is_some(),
            "A081 must join the 2-player pool"
        );
        let mut hands = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut source = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(source.by_ref().take(7 - reserved).map(|c| c.id.clone()));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            0,
        )
        .expect("game setup")
    }

    fn play_a081() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    /// Real move path: the play pays the printed 2 food once and stacks
    /// nothing by itself; the goods only appear when the owner later uses a
    /// printed accumulation space.
    #[test]
    fn a081_real_play_pays_two_food_and_deposit_fires_on_own_space_use() {
        let mut game = game_with_a081_in_hand();
        game.public.players[0].supply.set(Good::Food, 4);
        game.apply(play_a081()).expect("A081 playable with 2 food");
        {
            let owner = &game.public.players[0];
            assert_eq!(owner.supply.food, 2, "the 2-food cost is paid once");
            assert!(owner.played_cards.iter().any(|id| id == CARD));
            assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
            assert!(
                card_counters(&game, 0).is_empty(),
                "the play itself stacks nothing"
            );
        }

        // The engine advances the turn after each placement, so the next
        // placement is seat 1's: its Reed Bank use must never touch the
        // owner's card. Then the owner's own Clay Pit use stacks 1 wood ON
        // the card (not into the supply).
        assert_eq!(
            game.public.active_player, 1,
            "a placement advances the turn"
        );
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("reed bank placement by seat 1");
        assert_eq!(
            card_counters(&game, 0).get(&Good::Clay),
            None,
            "another seat's reed-bank use never stacks onto the owner's card"
        );
        assert_eq!(game.public.active_player, 0, "the turn returns to seat 0");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("clay pit placement");
        assert_eq!(
            card_counters(&game, 0).get(&Good::Wood),
            Some(&1),
            "the owner's clay-pit use stacks 1 wood on the card"
        );
        // No whole-game validate() here: the fixture mutates hands directly
        // (a070-style), which the round-progression invariants do not track.
    }

    /// A 2-player game with A081 already in front of seat 0 (a059-style
    /// fixture surgery), for the round-start half.
    fn game_with_a081_played() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some(), "A081 in the 2-player pool");
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 81,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        game
    }

    /// Puts `goods` onto the card through the same ledger the deposit half
    /// writes (public card_accumulations, seat 0 / A081).
    fn stack_goods(game: &mut Game, goods: &[(Good, u32)]) {
        for &(good, amount) in goods {
            *game
                .public
                .card_accumulations
                .entry(0)
                .or_default()
                .entry(CARD.to_owned())
                .or_default()
                .entry(good)
                .or_default() += amount;
        }
    }

    fn supply(game: &Game, good: Good) -> u32 {
        game.public.players[0].supply.get(good)
    }

    /// Contract A081-round-start: wood + clay + reed on the card at round 6
    /// all move into the owner's stock at the round-7 start and the card
    /// empties. Goods stacked afterwards stay put until round 11 ("next
    /// batch accrues until round 11"), then move again at the round-11
    /// start.
    #[test]
    fn a081_round_start_moves_all_goods_at_rounds_7_11_14() {
        let mut game = game_with_a081_played();
        stack_goods(
            &mut game,
            &[(Good::Wood, 1), (Good::Clay, 2), (Good::Reed, 1)],
        );
        let (wood0, clay0, reed0) = (
            supply(&game, Good::Wood),
            supply(&game, Good::Clay),
            supply(&game, Good::Reed),
        );
        assert_eq!(game.public.round, 1);
        while game.public.round < 7 {
            game.start_round().expect("round start");
        }
        assert_eq!(
            supply(&game, Good::Wood),
            wood0 + 1,
            "owner_wood_delta == 1"
        );
        assert_eq!(
            supply(&game, Good::Clay),
            clay0 + 2,
            "owner_clay_delta == 2"
        );
        assert_eq!(
            supply(&game, Good::Reed),
            reed0 + 1,
            "owner_reed_delta == 1"
        );
        assert!(
            card_counters(&game, 0).is_empty(),
            "goods_on_card_after == []"
        );

        // A batch stacked after the round-7 release stays on the card at the
        // rounds 8-10 starts and moves at the round-11 start.
        stack_goods(&mut game, &[(Good::Wood, 3)]);
        while game.public.round < 10 {
            game.start_round().expect("round start");
        }
        assert_eq!(
            card_counters(&game, 0).get(&Good::Wood),
            Some(&3),
            "rounds 8-10 starts keep the batch on the card"
        );
        game.start_round().expect("round 11 start");
        assert!(
            card_counters(&game, 0).is_empty(),
            "the round-11 start empties the card again"
        );
        assert_eq!(supply(&game, Good::Wood), wood0 + 1 + 3);
    }

    /// Contract A081-kept: only what is actually on the card moves — a card
    /// holding 1 wood pays out 1 wood and nothing else.
    #[test]
    fn a081_kept_moves_only_the_goods_actually_on_the_card() {
        let mut game = game_with_a081_played();
        stack_goods(&mut game, &[(Good::Wood, 1)]);
        let (wood0, clay0, reed0) = (
            supply(&game, Good::Wood),
            supply(&game, Good::Clay),
            supply(&game, Good::Reed),
        );
        while game.public.round < 7 {
            game.start_round().expect("round start");
        }
        assert_eq!(
            supply(&game, Good::Wood),
            wood0 + 1,
            "owner_wood_delta == 1"
        );
        assert_eq!(supply(&game, Good::Clay), clay0, "owner_clay_delta == 0");
        assert_eq!(supply(&game, Good::Reed), reed0, "owner_reed_delta == 0");
        assert!(
            card_counters(&game, 0).is_empty(),
            "goods_on_card_after == []"
        );
    }

    /// A card with nothing on it stays silent: the round-7 start changes no
    /// stock and leaves the ledger empty (no phantom grants).
    #[test]
    fn a081_round_start_is_silent_with_an_empty_card() {
        let mut game = game_with_a081_played();
        let before = (
            supply(&game, Good::Wood),
            supply(&game, Good::Clay),
            supply(&game, Good::Reed),
        );
        while game.public.round < 7 {
            game.start_round().expect("round start");
        }
        assert_eq!(supply(&game, Good::Wood), before.0);
        assert_eq!(supply(&game, Good::Clay), before.1);
        assert_eq!(supply(&game, Good::Reed), before.2);
        assert!(card_counters(&game, 0).is_empty());
    }
}
