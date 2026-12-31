// D114 種商人 (Seed Trader) - per-card definition (Issue #3155).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D114 `card_text`, the
// authoritative source named by the Issue):
//   「このカードの上に小麦2と野菜2を置く。いつでもこれらを購入できる。
//     小麦1につき食料2、野菜1につき食料3必要。」
// On play, place 2 grain and 2 vegetables on this card (from the general
// supply); at any time you may buy them — 1 grain costs 2 food and
// 1 vegetable costs 3 food, paid from the owner's supply. Cost: none,
// 0 printed points, no prerequisite.
//
// Mechanism: the on-play placement rides the existing mandatory
// `OnPlayPlaceOnCard` counter effects (one per good; the C148/D118 counter
// pattern — both instances resolve at the play in definition order). The
// purchase is a V10 anytime free action (`AnytimeSpec` with two
// `BuyFromCardCounter` rates, appended at the `AnytimeActionKind` tail):
// paying the food moves 1 unit of the chosen good from this card's counter
// (`public.card_accumulations`) to the owner's supply, so the placed stock
// (2 + 2) bounds the purchases and an exhausted counter leaves nothing to
// buy. One unit per use with `AnytimeFrequency::Unlimited` mirrors the
// sibling per-unit いつでも exchanges (B032 煮沸釜); the allowed windows are
// the owner's own-turn windows, the shared-window reading every existing
// いつでも card implements while harvest/other-turn timing stays deferred
// (Issue #2636, recorded in data/bga-card-specs/C057.json
// `review.unresolved_fields`). Unbought crops stay on the card counter,
// which `Player::total_crop` never reads, so they never count toward
// end-game scoring (Official Rules 2016: crops on non-field cards do not
// count; contract D114-unbought-crops-not-scored).
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(). verified_band_d_cards() chains exactly this
// id at its tail and verified_band_a_cards() drops the id by exact id (the
// D056 shape), so the registered pools collect the card exactly once.
//
// Spec: data/bga-card-specs/D114.json; contract: data/bga-card-tests/D114.json.

use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// The `Anytime` effect is the third effect of the definition (index 2).
#[cfg(test)]
pub const BUY_EFFECT_INDEX: u8 = 2;

/// The two printed purchase rates: 1 grain for 2 food, 1 vegetable for 3 food.
pub fn buy_rates() -> Vec<AnytimeExchangeRate> {
    vec![
        AnytimeExchangeRate {
            cost: vec![(Good::Food, 2)],
            gain: vec![(Good::Grain, 1)],
        },
        AnytimeExchangeRate {
            cost: vec![(Good::Food, 3)],
            gain: vec![(Good::Vegetable, 1)],
        },
    ]
}

/// Returns the CardDefinition for D114 種商人 (Seed Trader).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D114".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Grain,
                amount: 2,
            },
            CardEffect::OnPlayPlaceOnCard {
                good: Good::Vegetable,
                amount: 2,
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::BuyFromCardCounter { rates: buy_rates() },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::{card_definition, BUY_EFFECT_INDEX};
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_band_d_cards,
        AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind, CardEffect, CardKind, CardSet,
        CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Crop, Game, Good};
    use crate::pending::{PendingDecision, PendingKind};
    use crate::score::score;

    const CARD: &str = "D114";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D114.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D114.json"
    ));

    fn d114_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Read a good's count on D114's counter for `player`.
    fn stock(game: &Game, player: usize, good: Good) -> u32 {
        game.public
            .card_accumulations
            .get(&player)
            .and_then(|cards| cards.get(CARD))
            .and_then(|goods| goods.get(&good))
            .copied()
            .unwrap_or(0)
    }

    fn buy(good_rate: u8) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: BUY_EFFECT_INDEX,
            payload: AnytimePayload::RateMix(vec![(good_rate, 1)]),
        }
    }

    fn buy_grain() -> FreeAction {
        buy(0)
    }

    fn buy_vegetable() -> FreeAction {
        buy(1)
    }

    /// 2-player game from the registered pool with D114 in seat 0's hand
    /// (7 occupations + 7 minors per seat, the A103 hand shape).
    fn game_with_d114_in_hand(players: usize) -> Game {
        let set = card_set_for_game(players, true);
        assert!(
            set.definition(CARD).is_some(),
            "D114 must be in the {players}-player pool"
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
                seed: 114,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("D114 scenario game must be constructible")
    }

    /// Game where seat 0 owns a played D114 (still in the pre-work window)
    /// holding `food` food, with `grain`/`vegetable` seeded on the counter.
    /// The contract cases are effect-only, so the stock is seeded directly
    /// instead of replaying the Lessons placement (the full play path is
    /// pinned by the on-play test below).
    fn game_with_d114_and_stock(food: u32, grain: u32, vegetable: u32) -> Game {
        let mut game = game_with_d114_in_hand(2);
        game.cards.hands[0].retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        if grain > 0 || vegetable > 0 {
            let mut goods = std::collections::BTreeMap::new();
            if grain > 0 {
                goods.insert(Good::Grain, grain);
            }
            if vegetable > 0 {
                goods.insert(Good::Vegetable, vegetable);
            }
            game.public
                .card_accumulations
                .entry(0)
                .or_default()
                .insert(CARD.to_owned(), goods);
        }
        game.public.players[0].supply.food = food;
        game.public.players[0].supply.grain = 0;
        game.public.players[0].supply.vegetable = 0;
        game
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d114_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "D114 prints no play cost");
        assert_eq!(definition.points, 0, "D114 prints no points");
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::OnPlayPlaceOnCard {
                good: Good::Grain,
                amount: 2,
            }, CardEffect::OnPlayPlaceOnCard {
                good: Good::Vegetable,
                amount: 2,
            }, CardEffect::Anytime(spec)] => {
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
                    AnytimeActionKind::BuyFromCardCounter {
                        rates: super::buy_rates(),
                    }
                );
            }
            other => panic!("unexpected D114 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D114 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "種商人");
        assert_eq!(spec["identity"]["name_en"], "Seed Trader");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"].as_array().map(Vec::len), Some(0));
        assert_eq!(
            spec["play"]["prerequisites"].as_array().map(Vec::len),
            Some(0)
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D114 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(spec_ids, cases, "spec ids must match the contract");
        for required in [
            "D114-on-play-stack",
            "D114-buy-grain",
            "D114-buy-veg",
            "D114-stock-exhausted",
            "D114-insufficient-food",
            "D114-unbought-crops-not-scored",
        ] {
            assert!(cases.contains(&required), "{required} must stay");
        }
    }

    // Issue #3155 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d114_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(): the registered game set must contain D114
    // at every player count (spec eligibility 2/3/4 = yes), and band D — not
    // band A — must be the band output that carries it (band A drops the id
    // by exact id).
    #[test]
    fn d114_is_collected_into_the_game_card_set_through_band_d() {
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D114 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(
                card.effects.len(),
                3,
                "both placements and the purchase survive the {players}-player projection"
            );
        }
        let in_band_d: Vec<_> = verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(
            in_band_d.len(),
            1,
            "band D chains exactly one D114 for its protected consumers"
        );
        assert!(in_band_d[0].cost.is_empty());
        assert!(
            !verified_band_a_cards().iter().any(|card| card.id == CARD),
            "band A must drop D114 so no registered array carries it twice"
        );
    }

    // ---------------- on-play placement (contract D114-on-play-stack) ----------------

    #[test]
    fn d114_on_play_places_two_grain_and_two_vegetables_on_the_card() {
        let mut game = game_with_d114_in_hand(2);
        let before = game.public.players[0].supply.clone();
        game.apply(Action {
            space: crate::model::Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing D114 must succeed");
        // The first Lessons action is free and D114 has no printed play cost.
        assert_eq!(
            game.public.players[0].supply, before,
            "playing D114 must not touch the supply"
        );
        assert!(game.pending.is_none());
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|card| card == CARD));
        assert!(!game.cards.hands[0].iter().any(|card| card == CARD));
        // 2 grain + 2 vegetables come from the general supply onto the card.
        assert_eq!(stock(&game, 0, Good::Grain), 2);
        assert_eq!(stock(&game, 0, Good::Vegetable), 2);
    }

    #[test]
    fn d114_organic_purchases_preserve_the_logged_remaining_card_stock() {
        use crate::model::Space;
        let mut game = game_with_d114_in_hand(2);
        let work = |game: &mut Game, space, detail| {
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        work(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        );
        assert_eq!(stock(&game, 0, Good::Grain), 2);
        assert_eq!(stock(&game, 0, Good::Vegetable), 2);
        work(&mut game, Space::Forest, Detail::None);
        work(&mut game, Space::DayLaborer, Detail::None);
        work(&mut game, Space::Fishing, Detail::None);
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        game.apply_free(0, buy_grain()).unwrap();
        assert_eq!(stock(&game, 0, Good::Grain), 1);
        assert_eq!(stock(&game, 0, Good::Vegetable), 2);
        assert_eq!(game.public.players[0].supply.grain, 1);
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
        for (good, amount) in [
            (Good::Grain, Some(2)),
            (Good::Vegetable, Some(3)),
            (Good::Vegetable, None),
            (Good::Wood, Some(1)),
        ] {
            let mut forged = game.clone();
            let card = forged
                .public
                .card_accumulations
                .get_mut(&0)
                .unwrap()
                .get_mut(CARD)
                .unwrap();
            if let Some(amount) = amount {
                card.insert(good, amount);
            } else {
                card.remove(&good);
            }
            assert_eq!(forged.state_hash(), game.state_hash());
            let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
            assert!(error.contains("saved D114 stock"), "{error}");
        }
        game = Game::load_json(&saved).unwrap();
        work(&mut game, Space::DayLaborer, Detail::None);
        work(&mut game, Space::Fishing, Detail::None);
        assert_eq!(game.public.active_player, 0);
        game.apply_free(0, buy_vegetable()).unwrap();
        assert_eq!(stock(&game, 0, Good::Grain), 1);
        assert_eq!(stock(&game, 0, Good::Vegetable), 1);
        assert_eq!(game.public.players[0].supply.vegetable, 1);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    // ---------------- anytime purchases (contract D114-buy-grain / -buy-veg / -exhausted) ----------------

    #[test]
    fn d114_buys_grain_for_two_food_and_vegetable_for_three_food() {
        // Contract D114-buy-grain: 5 food, full stock; the grain purchase
        // pays 2 food and moves 1 grain from the card to the supply.
        let mut game = game_with_d114_and_stock(5, 2, 2);
        let legal = game.legal_anytime_actions(0);
        assert!(legal.contains(&buy_grain()), "grain is stocked: {legal:?}");
        assert!(
            legal.contains(&buy_vegetable()),
            "vegetable is stocked: {legal:?}"
        );
        game.apply_free(0, buy_grain()).expect("the grain purchase");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 3, "2 food paid");
        assert_eq!(player.supply.grain, 1);
        assert_eq!(player.supply.vegetable, 0);
        assert_eq!(stock(&game, 0, Good::Grain), 1);
        assert_eq!(stock(&game, 0, Good::Vegetable), 2);

        // Contract D114-buy-veg: the vegetable purchase pays 3 food and
        // moves 1 vegetable from the card to the supply.
        game.apply_free(0, buy_vegetable())
            .expect("the vegetable purchase");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 0, "3 more food paid");
        assert_eq!(player.supply.grain, 1);
        assert_eq!(player.supply.vegetable, 1);
        assert_eq!(stock(&game, 0, Good::Grain), 1);
        assert_eq!(stock(&game, 0, Good::Vegetable), 1);
    }

    #[test]
    fn d114_stock_exhausts_after_two_grain_and_two_vegetable_buys() {
        // Contract D114-stock-exhausted: with the counter emptied the
        // purchase stops being offered and a forged move pays nothing.
        let mut game = game_with_d114_and_stock(10, 2, 2);
        for _ in 0..2 {
            game.apply_free(0, buy_grain()).expect("grain purchase");
        }
        for _ in 0..2 {
            game.apply_free(0, buy_vegetable())
                .expect("vegetable purchase");
        }
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 10 - 2 * 2 - 3 * 2);
        assert_eq!(player.supply.grain, 2);
        assert_eq!(player.supply.vegetable, 2);
        assert_eq!(stock(&game, 0, Good::Grain), 0);
        assert_eq!(stock(&game, 0, Good::Vegetable), 0);
        let legal = game.legal_anytime_actions(0);
        assert!(
            !legal.iter().any(|action| matches!(
                action,
                FreeAction::CardAnytime { card_id, .. } if card_id == CARD
            )),
            "an exhausted counter offers no purchase: {legal:?}"
        );
        let before = game.public.players[0].clone();
        let accumulations_before = game.public.card_accumulations.clone();
        assert!(game.apply_free(0, buy_grain()).is_err());
        assert!(game.apply_free(0, buy_vegetable()).is_err());
        assert_eq!(game.public.players[0], before, "nothing changed");
        assert_eq!(game.public.card_accumulations, accumulations_before);
    }

    #[test]
    fn d114_vegetable_buy_needs_three_food() {
        // Contract D114-insufficient-food: 2 food cannot buy the 3-food
        // vegetable; nothing triggers and nothing changes. The 2-food grain
        // purchase stays legal at the same stock.
        let mut game = game_with_d114_and_stock(2, 2, 2);
        let legal = game.legal_anytime_actions(0);
        assert!(!legal.contains(&buy_vegetable()), "{legal:?}");
        assert!(legal.contains(&buy_grain()), "{legal:?}");
        let before = game.public.players[0].clone();
        let accumulations_before = game.public.card_accumulations.clone();
        assert!(game.apply_free(0, buy_vegetable()).is_err());
        assert_eq!(game.public.players[0], before, "nothing changed");
        assert_eq!(game.public.card_accumulations, accumulations_before);
        assert_eq!(stock(&game, 0, Good::Vegetable), 2);
    }

    // ---------------- scoring (contract D114-unbought-crops-not-scored) ----------------

    #[test]
    fn d114_unbought_crops_do_not_count_toward_scoring() {
        // Crops remaining on D114 are on the card counter, not in the
        // player's supply or on fields, so the scoring crop counts stay at
        // their zero baseline.
        let game = game_with_d114_and_stock(0, 2, 2);
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.vegetable, 0);
        assert_eq!(player.total_crop(Crop::Grain), 0);
        assert_eq!(player.total_crop(Crop::Vegetable), 0);
        let result = score(player);
        assert_eq!(result.categories["grain"], -1, "0 grain scores -1");
        assert_eq!(result.categories["vegetables"], -1, "0 vegetables score -1");
    }

    // ---------------- anytime window guards ----------------

    #[test]
    fn d114_anytime_is_rejected_on_another_players_turn() {
        let mut game = game_with_d114_and_stock(5, 2, 2);
        game.public.active_player = 1;
        assert!(!game.legal_anytime_actions(0).contains(&buy_grain()));
        assert!(game.apply_free(0, buy_grain()).is_err());
        assert_eq!(game.public.players[0].supply.food, 5);
        assert_eq!(stock(&game, 0, Good::Grain), 2);
    }

    #[test]
    fn d114_anytime_is_rejected_while_a_decision_is_pending() {
        let mut game = game_with_d114_and_stock(5, 2, 2);
        game.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::HarvestFeedingPlans,
            game.state_hash(),
            serde_json::Value::Null,
        ));
        assert!(game.legal_anytime_actions(0).is_empty());
        assert!(game.apply_free(0, buy_grain()).is_err());
        assert_eq!(game.public.players[0].supply.food, 5);
        assert_eq!(stock(&game, 0, Good::Grain), 2);
    }

    // ---------------- play legality ----------------

    #[test]
    fn d114_needs_no_cost_and_no_prerequisite() {
        let set = d114_set();
        let card = set.definition(CARD).expect("D114 in set");
        let player = crate::model::Player::new(0, 0);
        assert!(
            crate::cards::can_play(&set, card, &player, 1, 0),
            "round 1 is legal with no printed cost or prerequisite"
        );
        assert!(
            crate::cards::can_play(&set, card, &player, 14, 0),
            "round 14 is legal"
        );
    }
}
