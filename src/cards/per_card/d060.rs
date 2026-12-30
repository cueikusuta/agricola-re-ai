// D060 大製陶所 (Large Pottery) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (source of truth: data/bga-card-base-ledger.csv row D060
// `card_text`): 「いつでも: レンガ1→食料2 得点計算時: レンガ3/5/6/7─1x→1/2/3/4点」.
// Cost: clay 1 + stone 1 plus returning Pottery (ledger `prerequisite`:
// 「製陶所を返す」). Printed points: 3. Multi-type (minor + major upgrade),
// played_area destination, eligible at 2, 3 and 4 players.
//
// The anytime conversion uses the shared V10 `Anytime` vocabulary with the
// own-turn before/after-work window profile of unlimited conversions (D162),
// one printed rate (1 clay -> 2 food), unlimited frequency and batch quantity
// so repeated conversions can be collapsed into a single free action.
// The end-game clay-payment tiers (3/5/6/7 clay -> 1/2/3/4 VP, paid once from
// supply so the clay cannot also score for base Pottery or tie-breakers) live
// in `crate::anytime_free_action_ops::large_pottery_endgame_bonus_vp` and are
// applied through `d060::allocate` from `crate::score::craft_allocation`.
// Sources recorded in docs/rule-decisions.md (Lookout Farmers of the Moor RE
// rules PDF, Compendium v4.1, BGA Bug #126647, BGA wiki `?p=2861`), and the
// structured contract in data/bga-card-tests/D060.json.
//
// Engine-play coverage (Issue #3547): the `d060_engine_play_*` tests below
// drive the real MeetingPlace/PlayMinor path from the default 2-player deal
// pool, proving the printed cost is paid and Pottery is returned to the
// supply board by the play dispatcher (`src/card_events/dispatch/play.rs`),
// not only that the prerequisite predicate holds. Issue #3983 closes the
// multi-type foundation gap: `d060_engine_play_via_major_improvement_action_space`
// plays the card from the Major Improvement action space, and the
// multi-role table in `crate::multi_role_card_ops` makes the played card
// count as one major improvement (`major_improvement_count`) while a single
// condition check still assigns it to at most one role. The registry deals
// D060 through its minor card back (`deal_kind`).
use crate::cards::*;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D060".into(),
        kind: CardKind::MultiType,
        cost: vec![(Good::Clay, 1), (Good::Stone, 1)],
        points: 3,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovement(Improvement::Pottery),
            },
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::ReversibleUntilBarrier,
                triggers_downstream: false,
                action: AnytimeActionKind::Exchange {
                    rates: vec![AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 1)],
                        gain: vec![(Good::Food, 2)],
                    }],
                    allow_batch_quantity: true,
                },
            }),
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// Choose disjoint clay payments. On a points tie keep the most clay.
pub(crate) fn allocate(clay: u32, pottery: bool) -> (i32, u32) {
    let mut best = (0, clay);
    for large in [0, 3, 5, 6, 7] {
        let points = crate::anytime_free_action_ops::large_pottery_endgame_bonus_vp(large)
            .unwrap_or(0) as i32;
        for (ordinary_points, cost) in [0, 3, 5, 7].into_iter().enumerate() {
            if cost > 0 && !pottery {
                continue;
            }
            if let Some(left) = clay.checked_sub(large + cost) {
                best = best.max((points + ordinary_points as i32, left));
            }
        }
    }
    best
}

#[test]
fn pottery_never_scores_the_same_clay_twice() {
    assert_eq!(allocate(7, true), (4, 0));
    assert_eq!(allocate(10, true), (5, 0));
    assert_eq!(allocate(14, true), (7, 0));
    assert_eq!(allocate(4, false), (1, 1));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{allocate, card_definition};
    use crate::anytime_free_action_ops::large_pottery_endgame_bonus_vp;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry,
        verified_band_a_cards, AnytimeActionKind, AnytimeExchangeRate, AnytimeFrequency,
        AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardRequirement, CardSet,
        CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, ActionWindow, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, Improvement, Player, RoundCard, Space};
    use crate::score::score;

    const CARD: &str = "D060";
    const PRINTED_CARD_TEXT: &str = concat!(
        "いつでも: ",
        "レンガ1→食料2",
        " 得点計算時: ",
        "レンガ3/5/6/7─1x→1/2/3/4点"
    );
    const ENDGAME_TIERS: [(u32, u32); 4] = [(3, 1), (5, 2), (6, 3), (7, 4)];
    const ANYTIME_EFFECT_INDEX: u8 = 1;
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D060.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D060.json"
    ));

    fn ledger_field(field: &str) -> &'static str {
        let header = LEDGER.lines().next().expect("ledger header");
        let row = LEDGER
            .lines()
            .find(|line| line.starts_with("D060,"))
            .expect("D060 ledger row");
        let index = header
            .split(',')
            .position(|name| name == field)
            .unwrap_or_else(|| panic!("ledger column {field}"));
        row.split(',').nth(index).expect("D060 ledger value")
    }

    fn conversion(payload: AnytimePayload) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: ANYTIME_EFFECT_INDEX,
            payload,
        }
    }

    fn d060_game(seed: u64) -> Game {
        let mut definitions = vec![card_definition()];
        let mut pad = 0usize;
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for _ in 0..28 {
                definitions.push(CardDefinition {
                    use_limit: None,
                    id: format!("PAD_{kind:?}_{pad}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                });
                pad += 1;
            }
        }
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("D060 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.start_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].card_points = card_definition().points;
        game
    }

    fn d060_player(clay: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player.supply.set(Good::Clay, clay);
        player
    }

    /// Two-player game from the default deal pool with D060 in seat 0's
    /// hand, mirroring the E030 scenario setup: `CardState::from_hands`
    /// requires exactly seven occupations and seven minor improvements per
    /// seat. In the pool set D060 carries its minor card back
    /// (`registry::deal_kind`), so it counts toward the seven minors.
    fn d060_play_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "D060 must be registered in the default 2-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![CARD.to_owned()], Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3547,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("D060 play scenario game setup")
    }

    /// Move the supply-board Pottery to seat 0, as after buying it via the
    /// Major Improvement action earlier in the game.
    fn give_pottery(game: &mut Game) {
        let market = &mut game.public.improvement_market;
        let position = market
            .iter()
            .position(|improvement| *improvement == Improvement::Pottery)
            .expect("Pottery starts on the major-improvement supply board");
        market.remove(position);
        game.public.players[0].improvements.push(Improvement::Pottery);
    }

    fn play_d060(game: &mut Game) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
    }

    fn d060_offered(game: &Game) -> bool {
        game.detail_hints(Space::MeetingPlace)
            .minors
            .iter()
            .any(|id| id == CARD)
    }

    #[test]
    fn d060_definition_matches_ledger_card_text_activation_and_cost() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::MultiType);
        assert_eq!(def.cost, vec![(Good::Clay, 1), (Good::Stone, 1)]);
        assert_eq!(def.points, 3);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);

        assert_eq!(def.effects.len(), 2);
        assert_eq!(
            def.effects[0],
            CardEffect::Prerequisite {
                rule: CardRequirement::HasImprovement(Improvement::Pottery),
            }
        );
        let CardEffect::Anytime(spec) = &def.effects[usize::from(ANYTIME_EFFECT_INDEX)] else {
            panic!("D060 second effect must be the anytime clay-to-food conversion");
        };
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
        match &spec.action {
            AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                assert!(*allow_batch_quantity);
                assert_eq!(rates.len(), 1, "only the printed clay -> food rate");
                assert_eq!(
                    rates[0],
                    AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 1)],
                        gain: vec![(Good::Food, 2)],
                    }
                );
            }
            other => panic!("unexpected D060 anytime action: {other:?}"),
        }

        assert_eq!(ledger_field("card_id"), CARD);
        assert_eq!(ledger_field("kind"), "multi_type");
        assert_eq!(ledger_field("name_ja"), "大製陶所");
        assert_eq!(ledger_field("cost"), "clay:1;stone:1");
        assert_eq!(ledger_field("prerequisite"), "製陶所を返す");
        assert_eq!(ledger_field("printed_points"), "3");
        assert_eq!(ledger_field("card_text"), PRINTED_CARD_TEXT);

        // End-game payment tiers from the ledger `card_text`:
        // 3/5/6/7 clay -> 1/2/3/4 VP, paid once from supply.
        for (clay, vp) in ENDGAME_TIERS {
            assert_eq!(large_pottery_endgame_bonus_vp(clay), Some(vp));
            assert_eq!(allocate(clay, false), (vp as i32, 0));
        }
        for (clay, expected) in [(0, (0, 0)), (1, (0, 1)), (2, (0, 2)), (4, (1, 1)), (8, (4, 1))] {
            assert_eq!(large_pottery_endgame_bonus_vp(clay), None);
            assert_eq!(allocate(clay, false), expected);
        }
    }

    #[test]
    fn d060_spec_and_contract_match_ledger_card_text() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D060 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "multi_type");
        assert_eq!(spec["identity"]["name_ja"], "大製陶所");
        assert_eq!(spec["play"]["action"], "special");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                {"good": "clay", "amount": 1},
                {"good": "stone", "amount": 1}
            ])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "has_improvement", "params": {"kind": "pottery"}}])
        );
        assert_eq!(spec["play"]["printed_points"], 3);
        assert_eq!(spec["play"]["cost_expr"]["items"][0]["item"]["kind"], "return_improvement");
        assert_eq!(
            spec["play"]["cost_expr"]["items"][0]["item"]["options"],
            serde_json::json!(["pottery"])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("D060 contract");
        let cases = contract["cases"].as_array().expect("D060 contract cases");
        let ids: BTreeSet<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("contract case id"))
            .collect();
        assert_eq!(
            ids,
            BTreeSet::from([
                "D060-cost-prereq",
                "D060-anytime-clay-to-food",
                "D060-endgame-spend-clay-bonus",
            ])
        );
        let anytime = cases
            .iter()
            .find(|case| case["id"] == "D060-anytime-clay-to-food")
            .expect("anytime contract case");
        assert_eq!(anytime["action"]["convert"]["give"]["amount"], 3);
        assert_eq!(anytime["action"]["convert"]["receive"]["amount"], 6);
        assert_eq!(anytime["expected"]["owner_supply"]["clay"], 0);
        assert_eq!(anytime["expected"]["owner_supply"]["food"], 6);
        let endgame = cases
            .iter()
            .find(|case| case["id"] == "D060-endgame-spend-clay-bonus")
            .expect("endgame contract case");
        assert_eq!(endgame["action"]["pay_clay_for_large_pottery"], 7);
        assert_eq!(endgame["expected"]["bonus_points_large_pottery"], 4);
        assert_eq!(endgame["expected"]["remaining_clay_after_payment"], 0);
        assert_eq!(endgame["expected"]["bonus_points_base_pottery_from_same_clay"], 0);
    }

    #[test]
    fn d060_play_cost_and_pottery_return_prerequisite_match_ledger() {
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
        assert!(default_registry().get_by_external(CARD).is_some());

        let set = CardSet {
            definitions: verified_band_a_cards(),
        };
        let def = card_definition();
        let mut eligible = Player::new(0, 0);
        eligible.improvements.push(Improvement::Pottery);
        eligible.supply.set(Good::Clay, 1);
        eligible.supply.set(Good::Stone, 1);
        assert!(can_play(&set, &def, &eligible, 1, 0));

        let mut no_pottery = eligible.clone();
        no_pottery.improvements.clear();
        assert!(!can_play(&set, &def, &no_pottery, 1, 0), "returning Pottery requires owning it");

        let mut no_clay = eligible.clone();
        no_clay.supply.set(Good::Clay, 0);
        assert!(!can_play(&set, &def, &no_clay, 1, 0));

        let mut no_stone = eligible;
        no_stone.supply.set(Good::Stone, 0);
        assert!(!can_play(&set, &def, &no_stone, 1, 0));
    }

    #[test]
    fn d060_anytime_conversion_is_unlimited_clay_one_to_food_two() {
        let mut game = d060_game(3345);
        let owner = game.public.active_player;
        assert_eq!(game.current_action_window(owner), ActionWindow::OwnTurnBeforeWork);
        game.public.players[owner].supply.set(Good::Clay, 8);
        game.public.players[owner].supply.set(Good::Food, 0);

        let simple = conversion(AnytimePayload::Quantity(1));
        assert!(game.legal_anytime_actions(owner).contains(&simple));
        game.apply_free(owner, simple.clone())
            .expect("first clay 1 -> food 2 conversion");
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 7);
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 2);

        game.apply_free(owner, simple.clone())
            .expect("unlimited repeat conversion in the same turn");
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 6);
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 4);

        let batch = conversion(AnytimePayload::Quantity(3));
        assert!(game.validate_free(owner, &batch).is_ok());
        game.apply_free(owner, batch)
            .expect("batch 3 clay -> 6 food contract case");
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 3);
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 10);
        game.validate().expect("valid state after D060 conversions");

        game.public.players[owner].supply.set(Good::Clay, 0);
        let hash_before = game.state_hash();
        assert!(game.apply_free(owner, simple).is_err());
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 10);
        assert_eq!(game.state_hash(), hash_before, "failed conversion rolls back");
    }

    #[test]
    fn d060_anytime_conversion_is_owner_only_before_and_after_work() {
        let mut game = d060_game(3346);
        let owner = game.public.active_player;
        let other = 1;
        game.public.players[owner].supply.set(Good::Clay, 3);
        game.public.players[owner].supply.set(Good::Food, 0);
        game.public.players[other].supply.set(Good::Clay, 3);

        let simple = conversion(AnytimePayload::Quantity(1));
        assert_eq!(game.current_action_window(other), ActionWindow::Closed);
        assert!(game.legal_anytime_actions(other).is_empty());
        assert!(game.apply_free(other, simple.clone()).is_err());
        assert_eq!(game.public.players[other].supply.get(Good::Clay), 3);
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 3);

        game.public.round_placement_history.retained_work_turn_for = Some(owner);
        assert_eq!(game.current_action_window(owner), ActionWindow::OwnTurnAfterWork);
        assert!(game.legal_anytime_actions(owner).contains(&simple));
        game.apply_free(owner, simple)
            .expect("conversion must succeed after work");
        assert_eq!(game.public.players[owner].supply.get(Good::Clay), 2);
        assert_eq!(game.public.players[owner].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[other].supply.get(Good::Clay), 3);
    }

    #[test]
    fn d060_endgame_scoring_pays_exact_clay_tiers_without_double_counting() {
        for (clay, vp) in ENDGAME_TIERS {
            let result = score(&d060_player(clay));
            assert_eq!(result.categories.get("craft_bonus"), Some(&(vp as i32)));
            assert_eq!(
                result.tiebreak_resources, 0,
                "clay paid for the D060 tier must not remain for tie-breakers"
            );
        }
        let below = score(&d060_player(2));
        assert_eq!(below.categories.get("craft_bonus"), Some(&0));
        assert_eq!(below.tiebreak_resources, 2);

        let leftover = score(&d060_player(8));
        assert_eq!(leftover.categories.get("craft_bonus"), Some(&4));
        assert_eq!(
            leftover.tiebreak_resources, 1,
            "only clay not spent on the D060 tier survives for tie-breakers"
        );
    }

    /// Contract case `D060-cost-prereq` through the real engine play path
    /// (not only the `can_play` predicate): playing D060 from hand pays
    /// the printed clay 1 + stone 1, returns Pottery to the supply board
    /// exactly once, lands the card in the played area with its printed
    /// 3 points, and leaves a valid game state.
    #[test]
    fn d060_engine_play_returns_pottery_pays_cost_and_scores_printed_points() {
        let mut game = d060_play_game();
        give_pottery(&mut game);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Stone, 2);
        assert!(d060_offered(&game), "D060 is a legal minor play while Pottery is owned");

        play_d060(&mut game).expect("playing D060 with Pottery owned must succeed");

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(owner.card_points, 3, "the printed 3 points land at play time");
        assert_eq!(owner.supply.get(Good::Clay), 1, "printed cost: 1 clay paid");
        assert_eq!(owner.supply.get(Good::Stone), 1, "printed cost: 1 stone paid");
        assert!(
            !owner.improvements.contains(&Improvement::Pottery),
            "returning Pottery removes it from the owner"
        );
        assert_eq!(
            game.public
                .improvement_market
                .iter()
                .filter(|improvement| **improvement == Improvement::Pottery)
                .count(),
            1,
            "the returned Pottery is back on the supply board exactly once"
        );
        assert!(
            !game.cards.hands[0].iter().any(|id| id == CARD),
            "D060 left the hand when played"
        );
        game.validate().expect("valid state after D060 engine play");
    }

    /// The return prerequisite is enforced by the engine play path itself:
    /// without owning Pottery (it is still on the supply board) the
    /// MeetingPlace minor play is rejected, D060 is not offered, and the
    /// rejected play changes neither supply, hand, market, nor points.
    #[test]
    fn d060_engine_play_rejected_without_pottery_and_state_unchanged() {
        let mut game = d060_play_game();
        assert!(
            game.public
                .improvement_market
                .contains(&Improvement::Pottery),
            "setup: Pottery is still on the supply board, not owned"
        );
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Stone, 1);
        assert!(!d060_offered(&game), "D060 must not be offered while Pottery is not owned");

        assert!(play_d060(&mut game).is_err(), "playing D060 without Pottery to return must fail");

        let owner = &game.public.players[0];
        assert!(!owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(owner.card_points, 0);
        assert_eq!(owner.supply.get(Good::Clay), 1, "no cost is charged on rejection");
        assert_eq!(owner.supply.get(Good::Stone), 1);
        assert!(
            !owner.improvements.contains(&Improvement::Pottery),
            "the rejected play does not conjure Pottery into ownership"
        );
        assert!(
            game.cards.hands[0].iter().any(|id| id == CARD),
            "D060 stays in hand after the rejected play"
        );
        game.validate().expect("valid state after rejected D060 play");
    }

    /// When Pottery has been bought back after the upgrade (the returned
    /// piece is on the supply board again), `score` must split the clay
    /// stock between the Large Pottery tiers and the base Pottery tiers
    /// without counting any clay twice: 10 clay with both buildings scores
    /// the disjoint optimum 4 (Large, 7 clay) + 1 (base, 3 clay), and
    /// 7 clay scores the Large tier alone (4) over the base tier (3).
    #[test]
    fn d060_scoring_splits_clay_when_pottery_is_owned_again() {
        let mut both = d060_player(10);
        both.improvements.push(Improvement::Pottery);
        let result = score(&both);
        assert_eq!(result.categories.get("craft_bonus"), Some(&5));
        assert_eq!(result.tiebreak_resources, 0);

        let mut seven = d060_player(7);
        seven.improvements.push(Improvement::Pottery);
        let result = score(&seven);
        assert_eq!(result.categories.get("craft_bonus"), Some(&4));
        assert_eq!(result.tiebreak_resources, 0);
    }

    /// D060 is a dual minor+major improvement: the favourable role is picked
    /// per condition check, and the one card is never counted in both roles.
    #[test]
    fn d060_counts_as_a_major_improvement_in_one_role_per_check() {
        use crate::multi_role_card_ops::{
            counts_as_major_improvement, major_improvement_count, roles_satisfy_minimums,
            CardRole,
        };
        let set = card_set_for_game(2, true);
        let mut player = Player::new(0, 2);
        player.played_cards.push(CARD.to_owned());
        assert!(counts_as_major_improvement(&set.definitions, CARD));
        assert_eq!(major_improvement_count(&set.definitions, &player), 1);
        assert_eq!(
            crate::cards::improvement_count_in_front(&set, &player),
            1,
            "the same card stays one improvement overall"
        );
        assert!(roles_satisfy_minimums(
            &set.definitions,
            &player.played_cards,
            &[(CardRole::MajorImprovement, 1)]
        ));
        assert!(roles_satisfy_minimums(
            &set.definitions,
            &player.played_cards,
            &[(CardRole::MinorImprovement, 1)]
        ));
        assert!(
            !roles_satisfy_minimums(
                &set.definitions,
                &player.played_cards,
                &[
                    (CardRole::MajorImprovement, 1),
                    (CardRole::MinorImprovement, 1)
                ]
            ),
            "one multi-type card cannot satisfy two role minimums at once"
        );
        player.improvements.push(Improvement::Pottery);
        assert_eq!(major_improvement_count(&set.definitions, &player), 2);
    }

    /// 「小進歩または大進歩アクション」: D060 is also played from the Major
    /// Improvement action space. It pays the printed cost and returns Pottery
    /// to the supply board exactly like the minor-improvement channel does.
    #[test]
    fn d060_engine_play_via_major_improvement_action_space() {
        let mut game = d060_play_game();
        give_pottery(&mut game);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Stone, 2);
        // Round 1 reveals the Major Improvement round card; swap it with the
        // card that was face up so the 14-card round deck stays intact.
        assert!(!game.public.revealed.contains(&RoundCard::MajorImprovement));
        let hidden = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::MajorImprovement)
            .expect("Major Improvement is in the round deck");
        game.hidden_round_deck.remove(hidden);
        let swapped = game.public.revealed.remove(0);
        game.hidden_round_deck.push(swapped);
        game.public.revealed.push(RoundCard::MajorImprovement);
        assert!(game.legal_spaces().contains(&Space::MajorImprovement));
        assert!(
            game.detail_hints(Space::MajorImprovement)
                .minors
                .iter()
                .any(|id| id == CARD),
            "D060 is offered from the Major Improvement action space"
        );

        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing D060 through the Major Improvement action must succeed");

        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == CARD));
        assert_eq!(owner.card_points, 3);
        assert_eq!(owner.supply.get(Good::Clay), 1);
        assert_eq!(owner.supply.get(Good::Stone), 1);
        assert!(!owner.improvements.contains(&Improvement::Pottery));
        assert_eq!(
            game.public
                .improvement_market
                .iter()
                .filter(|improvement| **improvement == Improvement::Pottery)
                .count(),
            1,
            "the returned Pottery is back on the supply board exactly once"
        );
        game.validate()
            .expect("valid state after D060 play via the Major Improvement action");
    }
    /// B133 村の農婦 counts majors and minors at once. A played D060 whose
    /// definition kind is the printed MultiType must not be missing from the
    /// minor side while it is counted as the dual card on the major side.
    #[test]
    fn d060_card_set_scoring_keeps_the_dual_card_on_both_sides_safely() {
        use crate::cards::{CardEffect, CardSet};
        let definitions = vec![
            card_definition(),
            CardDefinition {
                use_limit: None,
                id: "B133".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::EndScoringGainVegetablesByCardSets],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "OCC_TEST".to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            },
        ];
        let set = CardSet { definitions };
        let mut player = Player::new(0, 2);
        player.played_cards = vec![CARD.to_owned(), "B133".to_owned(), "OCC_TEST".to_owned()];
        // B133 is itself a minor improvement, so the set counts one minor
        // (B133) plus the dual D060: the bonus is capped by the one occupation.
        assert_eq!(crate::cards::end_scoring_bonus_vegetables(&set, &player), 1);
        player.improvements.push(Improvement::Pottery);
        assert_eq!(crate::cards::end_scoring_bonus_vegetables(&set, &player), 1);
    }
}
