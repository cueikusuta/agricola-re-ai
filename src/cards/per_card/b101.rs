// B101 建具大工 (Furniture Carpenter) - per-card definition (Issue #2859).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::bonus_scoring_ops::{HarvestBonusExchangeRule, HarvestBonusPhase, HarvestExchangeCap};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Improvement};

/// Returns the CardDefinition for B101 建具大工 (Furniture Carpenter).
///
/// Occupation, no cost, 0 printed points, no prerequisites (ledger row B101;
/// printed body: 「各収穫で、（あなたを含む）いずれかのプレイヤーが
/// 「家具製作所」かその改良進歩を持っていれば、あなたは食料2でボーナス
/// 1点だけ購入できる」).
///
/// Each harvest, if ANY player (including the owner) has Joinery
/// (家具製作所 / `Improvement::Joinery`) in play, the owner may pay 2 food for
/// 1 bonus point, once per harvest. Implemented as a
/// `CardEffect::HarvestFieldBonusExchange` (field-phase optional exchange):
/// the harvest window offers the purchase once per harvest; accepting pays 2
/// food and grants 1 bonus point, declining spends nothing. The
/// `require_any_player_improvement` cross-player precondition keeps the offer
/// dormant when nobody has Joinery.
///
/// Spec: data/bga-card-specs/B101.json; contract: data/bga-card-tests/B101.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B101".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::HarvestFieldBonusExchange {
            rule: HarvestBonusExchangeRule {
                card_id: "B101".to_owned(),
                phase: HarvestBonusPhase::FieldPhase,
                cost_per_exchange: vec![(Good::Food, 2)],
                points_per_exchange: 1,
                cap: HarvestExchangeCap::Fixed(1),
                max_play_round: None,
                other_players_gain: None,
                require_any_player_improvement: Some(Improvement::Joinery),
            },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::bonus_scoring_ops::{
        apply_harvest_bonus_exchange, max_affordable_harvest_exchanges, HarvestBonusExchangeRule,
        HarvestBonusPhase, HarvestExchangeCap,
    };
    use crate::cards::{card_set_for_game, CardEffect, CardKind, PostPlayDestination};
    use crate::model::{Config, Game, Good, Improvement, Player};

    const CARD: &str = "B101";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B101.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B101.json"
    ));

    fn b101_rule() -> HarvestBonusExchangeRule {
        HarvestBonusExchangeRule {
            card_id: "B101".to_owned(),
            phase: HarvestBonusPhase::FieldPhase,
            cost_per_exchange: vec![(Good::Food, 2)],
            points_per_exchange: 1,
            cap: HarvestExchangeCap::Fixed(1),
            max_play_round: None,
            other_players_gain: None,
            require_any_player_improvement: Some(Improvement::Joinery),
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b101_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "B101");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        match definition.effects.as_slice() {
            [CardEffect::HarvestFieldBonusExchange { rule }] => {
                assert_eq!(rule.card_id, "B101");
                assert_eq!(rule.cost_per_exchange, vec![(Good::Food, 2)]);
                assert_eq!(rule.points_per_exchange, 1);
                assert_eq!(
                    rule.require_any_player_improvement,
                    Some(Improvement::Joinery)
                );
            }
            other => panic!("unexpected B101 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B101 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "建具大工");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B101 contract");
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
    }

    #[test]
    fn b101_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("B101 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- exchange behavior ----------------

    #[test]
    fn b101_exchange_pays_two_food_for_one_bonus_point() {
        let mut player = Player::new(0, 2);
        player.supply.set(Good::Food, 2);
        let points = apply_harvest_bonus_exchange(&mut player, &b101_rule(), 1)
            .expect("the exchange applies");
        assert_eq!(points, 1, "one bonus point is granted");
        assert_eq!(player.supply.food, 0, "2 food is paid");
        assert_eq!(player.bonus_points, 1, "1 bonus point is recorded");
    }

    #[test]
    fn b101_exchange_insufficient_food_spends_nothing() {
        let mut player = Player::new(0, 2);
        player.supply.set(Good::Food, 1);
        assert!(
            apply_harvest_bonus_exchange(&mut player, &b101_rule(), 1).is_err(),
            "1 food cannot pay the 2-food cost"
        );
        assert_eq!(player.supply.food, 1, "no food is spent on failure");
        assert_eq!(player.bonus_points, 0, "no point is granted on failure");
    }

    #[test]
    fn b101_declining_exchange_spends_nothing() {
        let mut player = Player::new(0, 2);
        player.supply.set(Good::Food, 2);
        let points =
            apply_harvest_bonus_exchange(&mut player, &b101_rule(), 0).expect("declining succeeds");
        assert_eq!(points, 0, "declining grants no point");
        assert_eq!(player.supply.food, 2, "declining spends no food");
        assert_eq!(player.bonus_points, 0, "declining grants no point");
    }

    #[test]
    fn b101_cap_is_once_per_harvest() {
        let mut player = Player::new(0, 2);
        player.supply.set(Good::Food, 4);
        assert_eq!(
            max_affordable_harvest_exchanges(&player, &b101_rule()),
            1,
            "cap limits affordability to one exchange even with 4 food"
        );
    }

    // ---------------- save / reload ----------------

    #[test]
    fn b101_game_save_and_reload_round_trips() {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game with cards");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(
            restored.state_hash(),
            before,
            "save/reload preserves state hash"
        );
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
