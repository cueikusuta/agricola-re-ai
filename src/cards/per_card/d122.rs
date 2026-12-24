// D122 粘土運搬人 (Clay Carrier) - per-card definition (Issue #3249).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (source of truth: data/bga-card-base-ledger.csv row D122
// `card_text`): 「このカードを出したとき、すぐにレンガ2を得る。毎ラウンドに1回、
// いつでも食料2を支払ってレンガ2を購入できる。」 The project vocabulary maps
// レンガ to Good::Clay (the retired `brick` alias was normalized to `clay`,
// Issue #423, docs/rule-decisions.md 2026-12-14 note).
//
// Identity (ledger row + data/bga-card-specs/D122.json): occupation, no play
// cost, no printed prerequisite, 0 printed points, `post_play = played_area`,
// eligible at 2, 3, and 4 players. The rule semantics were settled against the
// primary sources in docs/rule-decisions.md (2026-12-14 Lane-C Batch C4-2,
// Issue #1238): the play-time gain is immediate, and the purchase is optional,
// once per round, at any time (2 food -> 2 clay).
//
// Effect wiring (existing vocabulary only, no engine change):
// - Effect 0 rides `CardEffect::OnPlayGain { Clay, 2 }`, dispatched by the
//   play resolver (src/card_events/resolve.rs) — the same shape D162 carries.
// - Effect 1 rides the V10 `CardEffect::Anytime` Exchange mechanism
//   (src/engine/anytime.rs) with the profile docs/vocab-design/
//   anytime-free-actions.md records for D122's `round_purchase_window`:
//   `trigger: anytime`, `frequency: once_per_round`, `allow_batch_quantity:
//   false`, one rate `food 2 -> clay 2`, and `commit_boundary:
//   reversible_until_barrier` (a pure supply conversion that may be rolled
//   back until the next hard commit barrier).
// - Windows: the ledger's 「いつでも」 maps to the owner's any-active-window
//   set (`any_active_window` in the vocabulary doc: own turn before work, own
//   turn after work, own harvest feeding, own harvest before breeding). This
//   resolves the two draft readings contrasted in the spec's unresolved note
//   (the §5.2 common purchase profile that includes harvest feeding vs the
//   §5.3 own-turn-only sketch) the broader way, so the ledger wording is not
//   narrowed below what the V10 engine can authorize. Buying while another
//   player acts stays unsupported with A071/C069 until the V10 boundary
//   wiring (Issue #2636) lands, and that remaining gap stays recorded in the
//   spec's `review.unresolved_fields` (`review.status` keeps
//   `needs_resolution`).
// - Frequency: `public.card_uses` is keyed by card id only, window-agnostic,
//   and cleared at every round boundary (`Game::start_round`, src/model.rs),
//   so the once-per-round limit is shared across all allowed windows. The
//   on-play gain never writes that ledger, so the printed play-time clay is
//   not counted as the round's purchase.
//
// Spec sync: the ledger `implementation_status` and the spec's
// `review.implementation_status` move not_started -> tested in this change;
// the Rust evidence (definition + the tests below) certifies exactly that.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (no
// band file carries a D122 literal), so the definition reaches the default
// registry and the 2/3/4-player deal pools exactly once (`CardEffect::Anytime`
// is not in `RegisteredCard::has_unwired_gameplay_effect`).
//
// Spec: data/bga-card-specs/D122.json; contract:
// data/bga-card-tests/D122.json (cases `D122-on-play-gain-clay`,
// `D122-exchange-food-for-clay`, `D122-exchange-once-per-round`).

use crate::cards::{
    AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
    CardDefinition, CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

/// Returns the CardDefinition for D122 粘土運搬人 (Clay Carrier).
///
/// Occupation, no cost, 0 printed points. On play, immediately gain 2 clay;
/// afterwards, once per round in any of the owner's active windows, the owner
/// may pay 2 food to buy 2 clay (reversible supply conversion).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D122".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2,
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    AnytimeWindowKind::HarvestFeeding,
                    AnytimeWindowKind::HarvestBeforeBreeding,
                ],
                frequency: AnytimeFrequency::OncePerRound,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::Exchange {
                    rates: vec![AnytimeExchangeRate {
                        cost: vec![(Good::Food, 2)],
                        gain: vec![(Good::Clay, 2)],
                    }],
                    allow_batch_quantity: false,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_pool::Eligibility;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, verified_band_a_cards,
        verified_band_d_cards, AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind,
        CardEffect, CardKind, CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, Space};

    const CARD: &str = "D122";
    /// effects[1]: the anytime purchase (effects[0] is the play-time gain).
    const PURCHASE_EFFECT: u8 = 1;
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D122.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D122.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d122_definition_matches_the_printed_card_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "no printed play cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects[0],
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2,
            },
            "playing gains 2 clay immediately"
        );

        let CardEffect::Anytime(spec) = &definition.effects[1] else {
            panic!("effect 1 must be the anytime purchase");
        };
        let AnytimeSpec {
            allowed_windows,
            frequency,
            commit_boundary,
            triggers_downstream,
            action,
        } = spec;
        assert_eq!(
            allowed_windows,
            &vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
                AnytimeWindowKind::HarvestFeeding,
                AnytimeWindowKind::HarvestBeforeBreeding,
            ],
            "the owner's any-active-window set (docs/vocab-design/anytime-free-actions.md §5.2)"
        );
        assert_eq!(*frequency, AnytimeFrequency::OncePerRound);
        assert_eq!(*commit_boundary, CommitBoundary::ReversibleUntilBarrier);
        assert!(!*triggers_downstream);
        let AnytimeActionKind::Exchange {
            rates,
            allow_batch_quantity,
        } = action
        else {
            panic!("the purchase must be a plain Exchange");
        };
        assert_eq!(rates.len(), 1, "one rate: 2 food -> 2 clay");
        assert_eq!(rates[0].cost, vec![(Good::Food, 2)]);
        assert_eq!(rates[0].gain, vec![(Good::Clay, 2)]);
        assert!(!*allow_batch_quantity, "one purchase is one unit");

        let spec_json: serde_json::Value = serde_json::from_str(SPEC).expect("D122 spec JSON");
        assert_eq!(spec_json["card_id"], CARD);
        assert_eq!(spec_json["identity"]["kind"], "occupation");
        assert_eq!(spec_json["identity"]["name_ja"], "粘土運搬人");
        assert_eq!(spec_json["identity"]["name_en"], "Clay Carrier");
        assert_eq!(spec_json["play"]["action"], "occupation");
        assert_eq!(spec_json["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec_json["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec_json["play"]["printed_points"], 0);
        assert_eq!(
            spec_json["bga"]["eligibility"],
            serde_json::json!({"2": "yes", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec_json["post_play"]["destination"], "played_area");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D122 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec_json["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(
            contract,
            vec![
                "D122-on-play-gain-clay",
                "D122-exchange-food-for-clay",
                "D122-exchange-once-per-round",
            ],
            "the three printed cases must stay"
        );
    }

    // ---------------- auto-registration / pool ----------------

    #[test]
    fn d122_is_collected_once_and_joins_the_default_pools() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D122 reaches the default registry (no band file carries
        // a second definition site).
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D122 exactly once"
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D122 in the per-card collector"),
            card_definition()
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A chain must register D122 exactly once"
        );
        assert_eq!(
            verified_band_d_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            0,
            "band D must not carry a second definition site"
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D122 in default registry");
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        for players in [2, 3, 4] {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "D122 must join the {players}-player deal pool"
            );
        }
    }

    // ---------------- real-engine behaviour ----------------

    /// Two-player game where seat 0 owns D122, sits to move, and holds
    /// `food` food / 0 clay.
    fn game_with_d122(food: u32) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "D122 must join the 2-player pool"
        );
        let config = Config {
            players: 2,
            seed: 122,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].supply.set(Good::Food, food);
        game.public.players[0].supply.set(Good::Clay, 0);
        game
    }

    /// The V10 purchase free action of effects[1].
    fn purchase() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: PURCHASE_EFFECT,
            payload: AnytimePayload::Quantity(1),
        }
    }

    fn clay(game: &Game) -> u32 {
        game.public.players[0].supply.get(Good::Clay)
    }

    fn food(game: &Game) -> u32 {
        game.public.players[0].supply.get(Good::Food)
    }

    /// Contract D122-on-play-gain-clay: playing the occupation grants 2 clay
    /// immediately, pays nothing, and does not consume the round purchase —
    /// the purchase stays open in the after-placement window.
    #[test]
    fn d122_playing_gains_two_clay_and_keeps_the_round_purchase_open() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let config = Config {
            players: 2,
            seed: 122,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        // Put D122 into seat 0's hand for the Lessons play itself.
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Food, 2);
        game.public.players[0].supply.set(Good::Clay, 0);
        game.cards.hands[0].insert(0, CARD.to_owned());

        let play = Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        };
        game.apply(play).expect("Lessons occupation play");
        assert!(game.has_pending() == false, "the play grants no decision");
        let p = &game.public.players[0];
        assert!(
            p.played_cards.iter().any(|id| id == CARD),
            "D122 sits in the played area"
        );
        assert_eq!(p.supply.get(Good::Clay), 2, "the play grants 2 clay");
        assert_eq!(p.supply.get(Good::Food), 2, "the play pays no food");
        assert_eq!(
            game.public.card_uses.get(CARD),
            None,
            "the play-time gain is not the round purchase"
        );

        // The round purchase is still open afterwards. The placement itself
        // hands the turn to seat 1 (one placement per turn, Issue #2636 keeps
        // a full inter-placement stop unsupported), so the check returns to
        // seat 0's next before-work window: 2 food can still buy the round's
        // 2 clay on top of the play-time gain.
        game.public.active_player = 0;
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork
        );
        let action = purchase();
        assert!(
            game.legal_anytime_actions(0).contains(&action),
            "the purchase must be offered after the play"
        );
        game.apply_free(0, action).expect("the round purchase");
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 4);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));
        game.validate().expect("valid state after play + purchase");
    }

    /// Contract D122-exchange-food-for-clay: in the owner's own turn window
    /// the purchase pays 2 food and gains 2 clay exactly once.
    #[test]
    fn d122_exchange_pays_two_food_for_two_clay() {
        let mut game = game_with_d122(2);
        assert_eq!(
            game.current_action_window(0),
            ActionWindow::OwnTurnBeforeWork,
            "the turn-start window is open for the starting player"
        );
        let action = purchase();
        assert!(
            game.legal_anytime_actions(0).contains(&action),
            "the purchase is offered while the owner holds 2 food"
        );
        game.apply_free(0, action.clone())
            .expect("the purchase applies");
        assert_eq!(food(&game), 0, "exactly 2 food is paid");
        assert_eq!(clay(&game), 2, "exactly 2 clay is gained");
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));
        game.validate().expect("valid state after the purchase");
    }

    /// Contract D122-exchange-once-per-round: with 4 food only one purchase
    /// opens in the round; the second use is neither offered nor accepted.
    #[test]
    fn d122_second_purchase_in_the_same_round_is_blocked() {
        let mut game = game_with_d122(4);
        let action = purchase();
        game.apply_free(0, action.clone()).expect("first purchase");
        assert_eq!(food(&game), 2);
        assert_eq!(clay(&game), 2);

        assert!(
            !game.legal_anytime_actions(0).contains(&action),
            "the second purchase is not offered in the same round"
        );
        assert!(
            game.apply_free(0, action).is_err(),
            "a forced second purchase is refused"
        );
        assert_eq!(food(&game), 2, "the refused purchase pays nothing");
        assert_eq!(clay(&game), 2, "the refused purchase gains nothing");
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));
        game.validate()
            .expect("state stays valid after the refusal");
    }

    /// The round boundary reopens the purchase: `start_round` clears
    /// `public.card_uses`, so the next round buys another 2 clay (the shared,
    /// window-agnostic round ledger — 全窓共通のラウンド別回数管理).
    #[test]
    fn d122_purchase_reopens_at_the_next_round_start() {
        let mut game = game_with_d122(4);
        game.apply_free(0, purchase()).expect("round 1 purchase");
        assert_eq!(clay(&game), 2);

        game.start_round().expect("round 2 opens");
        assert_eq!(
            game.public.card_uses.get(CARD),
            None,
            "the round boundary clears the per-round use ledger"
        );
        let action = purchase();
        assert!(
            game.legal_anytime_actions(0).contains(&action),
            "the purchase is offered again in the next round"
        );
        game.apply_free(0, action).expect("round 2 purchase");
        assert_eq!(clay(&game), 4, "each round buys its own 2 clay");
        assert_eq!(food(&game), 0);
    }

    /// The purchase needs its printed payment, consumes nothing when refused,
    /// and stays closed outside the owner's own active windows (the remaining
    /// V10 boundary gap recorded in the spec).
    #[test]
    fn d122_purchase_needs_food_and_stays_in_the_owners_windows() {
        let mut game = game_with_d122(4);
        game.public.players[0].supply.set(Good::Food, 1);
        let action = purchase();
        assert!(
            !game.legal_anytime_actions(0).iter().any(
                |free| matches!(free, FreeAction::CardAnytime { card_id, .. } if card_id == CARD)
            ),
            "no purchase is offered without the 2 food"
        );
        assert!(game.apply_free(0, action.clone()).is_err());
        assert_eq!(food(&game), 1, "a refused purchase pays nothing");
        assert_eq!(clay(&game), 0);
        assert_eq!(
            game.public.card_uses.get(CARD),
            None,
            "a refused use consumes no round quota"
        );

        // Another seat's turn closes the owner's window entirely.
        game.public.players[0].supply.set(Good::Food, 4);
        game.public.active_player = 1;
        assert_eq!(game.current_action_window(0), ActionWindow::Closed);
        assert!(
            !game.legal_anytime_actions(0).contains(&action),
            "no offer while another player acts"
        );
        assert!(game.apply_free(0, action).is_err());
        assert_eq!(food(&game), 4, "nothing changes outside the window");
        assert_eq!(clay(&game), 0);
    }
}
