//! Pre-cost resource exchange & occupation-cost payment sequencing (Issue #525).
//!
//! Models card effects whose optional resource exchange occurs **before** paying
//! an action's cost — canonically `B063` 味見 (Tasting):
//! *"Each time you use the Lessons space, before paying the occupation cost, you
//! may exchange 1 grain for 4 food."*
//!
//! Key guarantees:
//! 1. **Pre-cost affordability**: A player with 0 food and 1 grain who already
//!    has 1+ occupation (`fee = 1 food` on `Space::Lessons`) can legally afford
//!    the occupation by executing `B063`'s pre-cost exchange first (`1 grain -> 4 food`,
//!    then paying `1 food` -> net `0 grain, 3 food`).
//! 2. **Atomic rollback**: If chosen pre-cost exchanges still leave the required
//!    cost unaffordable (e.g. player declines `B063` with 0 food), `Supply` is
//!    restored to its exact pre-execution snapshot.
//! 3. **Double-execution guard**: Records applied card IDs in
//!    [`PreCostExecutionReport::applied_card_ids`] so a downstream `after_worker`
//!    pass can skip cards already resolved in the pre-cost window.
//! 4. **`LOG_VERSION=5` `state_hash` invariance**: Does not modify `PublicState`
//!    or `PublicStateHashMaterialV5`.

use serde::{Deserialize, Serialize};

use crate::model::{Game, Good, Space, Supply};
use crate::pending::{Continuation, PendingDecision, PendingKind};

/// Context type tag stored in `PendingDecision::context["type"]`.
pub const PRE_COST_EXCHANGE_CONTEXT_TYPE: &str = "pre_cost_exchange";

/// Timing point where a pre-cost exchange may fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreCostTiming {
    /// Before paying the food cost of an occupation on `Lessons` / `ExtraLessons`.
    BeforeOccupationCost,
    /// Before paying the resource cost of an improvement.
    BeforeImprovementCost,
    /// Before paying a general action-space cost.
    BeforeActionCost,
}

/// Declarative rule describing an optional exchange permitted before cost payment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreCostExchangeRule {
    pub card_id: String,
    pub timing: PreCostTiming,
    /// Action spaces on which this pre-cost exchange is eligible.
    pub trigger_spaces: Vec<Space>,
    pub give_good: Good,
    pub give_amount: u32,
    pub receive_good: Good,
    pub receive_amount: u32,
    #[serde(default = "default_true")]
    pub optional: bool,
    #[serde(default = "default_one")]
    pub max_times_per_action: u32,
}

fn default_true() -> bool {
    true
}

fn default_one() -> u32 {
    1
}

impl PreCostExchangeRule {
    /// Returns `true` if this rule applies on `space` and `supply` can pay `give_amount`.
    pub fn is_eligible(&self, space: Space, supply: &Supply) -> bool {
        self.trigger_spaces.contains(&space)
            && self.max_times_per_action > 0
            && supply.get(self.give_good) >= self.give_amount
    }
}

/// Canonical pre-cost exchange rule for `B063` 味見 (Tasting):
/// on `Space::Lessons`, before paying the occupation cost, optionally exchange
/// `1 grain -> 4 food` (up to once per action).
pub fn b063_tasting_rule() -> PreCostExchangeRule {
    PreCostExchangeRule {
        card_id: "B063".to_string(),
        timing: PreCostTiming::BeforeOccupationCost,
        trigger_spaces: vec![Space::Lessons],
        give_good: Good::Grain,
        give_amount: 1,
        receive_good: Good::Food,
        receive_amount: 4,
        optional: true,
        max_times_per_action: 1,
    }
}

/// Affordability classification when pre-cost exchanges are taken into account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum PreCostAffordability {
    /// The player can pay `required_amount` directly without any pre-cost exchange.
    DirectlyAffordable,
    /// The player cannot pay directly, but can pay after executing one or more
    /// eligible pre-cost exchanges.
    AffordableViaPreExchange {
        required_exchanges: Vec<String>,
        resulting_good_amount: u32,
    },
    /// Unaffordable even after applying all eligible pre-cost exchanges.
    Unaffordable,
}

/// Evaluates whether `supply` can pay `required_amount` of `required_good` on
/// `space`, considering eligible pre-cost exchange `rules`.
pub fn evaluate_pre_cost_affordability(
    supply: &Supply,
    required_good: Good,
    required_amount: u32,
    rules: &[PreCostExchangeRule],
    space: Space,
) -> PreCostAffordability {
    let current = supply.get(required_good);
    if current >= required_amount {
        return PreCostAffordability::DirectlyAffordable;
    }

    let mut simulated = supply.clone();
    let mut used_cards = Vec::new();
    for rule in rules {
        if rule.receive_good != required_good {
            continue;
        }
        if !rule.is_eligible(space, &simulated) {
            continue;
        }
        let mut uses = 0;
        while uses < rule.max_times_per_action
            && simulated.get(rule.give_good) >= rule.give_amount
            && simulated.get(required_good) < required_amount
        {
            let next_give = simulated.get(rule.give_good) - rule.give_amount;
            simulated.set(rule.give_good, next_give);
            let next_recv = simulated
                .get(rule.receive_good)
                .saturating_add(rule.receive_amount);
            simulated.set(rule.receive_good, next_recv);
            uses += 1;
            if !used_cards.iter().any(|c| c == &rule.card_id) {
                used_cards.push(rule.card_id.clone());
            }
        }
        if simulated.get(required_good) >= required_amount {
            return PreCostAffordability::AffordableViaPreExchange {
                required_exchanges: used_cards,
                resulting_good_amount: simulated.get(required_good),
            };
        }
    }

    PreCostAffordability::Unaffordable
}

/// Summary returned by [`execute_pre_cost_exchanges_and_pay`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreCostExecutionReport {
    /// Card IDs whose pre-cost exchange executed in this action window.
    pub applied_card_ids: Vec<String>,
    /// Amount of `cost_good` deducted after pre-cost exchanges completed.
    pub paid_cost_amount: u32,
}

impl PreCostExecutionReport {
    /// Returns `true` if `card_id` already resolved during the pre-cost window
    /// (preventing duplicate execution in `after_worker`).
    pub fn already_applied_in_pre_cost(&self, card_id: &str) -> bool {
        self.applied_card_ids.iter().any(|id| id == card_id)
    }
}

/// Atomically executes the chosen pre-cost exchanges on `supply` and then
/// deducts `cost_amount` of `cost_good`.
///
/// On any validation failure or insufficient post-exchange funds, `supply` is
/// rolled back to its exact pre-call snapshot.
pub fn execute_pre_cost_exchanges_and_pay(
    supply: &mut Supply,
    space: Space,
    rules: &[PreCostExchangeRule],
    chosen_card_ids: &[&str],
    cost_good: Good,
    cost_amount: u32,
) -> Result<PreCostExecutionReport, String> {
    let snapshot = supply.clone();
    let mut applied: Vec<String> = Vec::new();

    for &card_id in chosen_card_ids {
        let Some(rule) = rules.iter().find(|r| r.card_id == card_id) else {
            *supply = snapshot;
            return Err(format!("unknown pre-cost exchange card: {card_id}"));
        };
        if !rule.trigger_spaces.contains(&space) {
            *supply = snapshot;
            return Err(format!(
                "pre-cost exchange {card_id} is not eligible on space {space:?}"
            ));
        }
        let prior_uses = applied.iter().filter(|id| id.as_str() == card_id).count() as u32;
        if prior_uses >= rule.max_times_per_action {
            *supply = snapshot;
            return Err(format!(
                "pre-cost exchange {card_id} exceeded max_times_per_action ({})",
                rule.max_times_per_action
            ));
        }
        let have = supply.get(rule.give_good);
        if have < rule.give_amount {
            *supply = snapshot;
            return Err(format!(
                "insufficient {:?} for pre-cost exchange {card_id}",
                rule.give_good
            ));
        }
        supply.set(rule.give_good, have - rule.give_amount);
        let recv_next = supply
            .get(rule.receive_good)
            .checked_add(rule.receive_amount)
            .ok_or_else(|| {
                *supply = snapshot.clone();
                "resource overflow during pre-cost exchange".to_string()
            })?;
        supply.set(rule.receive_good, recv_next);
        applied.push(card_id.to_string());
    }

    let have_cost = supply.get(cost_good);
    if have_cost < cost_amount {
        *supply = snapshot;
        return Err(format!(
            "insufficient {:?} ({have_cost} < {cost_amount}) to pay action cost after pre-cost exchanges",
            cost_good
        ));
    }
    supply.set(cost_good, have_cost - cost_amount);

    Ok(PreCostExecutionReport {
        applied_card_ids: applied,
        paid_cost_amount: cost_amount,
    })
}

/// Builds a `PendingDecision` representing an optional pre-cost exchange prompt
/// before paying an action cost.
pub fn build_pre_cost_pending(
    decision_id: u64,
    player: usize,
    space: Space,
    rule: &PreCostExchangeRule,
    cost_good: Good,
    cost_amount: u32,
    state_hash_before: String,
) -> PendingDecision {
    PendingDecision {
        id: decision_id,
        player,
        kind: PendingKind::Custom {
            source_card: rule.card_id.clone(),
            payload: serde_json::json!({
                "type": PRE_COST_EXCHANGE_CONTEXT_TYPE,
                "card_id": rule.card_id,
                "timing": rule.timing,
                "space": space,
                "give_good": rule.give_good,
                "give_amount": rule.give_amount,
                "receive_good": rule.receive_good,
                "receive_amount": rule.receive_amount,
                "cost_good": cost_good,
                "cost_amount": cost_amount,
                "optional": rule.optional,
            }),
        },
        state_hash_before,
        context: serde_json::json!({
            "type": PRE_COST_EXCHANGE_CONTEXT_TYPE,
            "card_id": rule.card_id,
            "space": space,
        }),
        continuation: Continuation::None,
    }
}

/// Computes the standard Agricola Revised occupation food fee on `Lessons` or
/// `ExtraLessons` given `played_occupations` and `player_count`.
pub fn standard_occupation_fee(
    space: Space,
    played_occupations: usize,
    player_count: usize,
) -> u32 {
    match space {
        Space::Lessons => u32::from(played_occupations > 0),
        Space::ExtraLessons => {
            if player_count == 3 || played_occupations >= 2 {
                2
            } else {
                1
            }
        }
        _ => 0,
    }
}

/// Helper verifying `Game` hash stability when evaluating pre-cost rules.
pub fn can_afford_lessons_occupation_with_rules(
    game: &Game,
    player: usize,
    space: Space,
    played_occupations: usize,
    rules: &[PreCostExchangeRule],
) -> PreCostAffordability {
    let fee = standard_occupation_fee(space, played_occupations, game.config.players);
    evaluate_pre_cost_affordability(
        &game.public.players[player].supply,
        Good::Food,
        fee,
        rules,
        space,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Config;

    #[test]
    fn b063_enables_second_occupation_on_lessons_with_zero_food_and_one_grain() {
        let rules = [b063_tasting_rule()];
        let mut supply = Supply {
            grain: 1,
            food: 0,
            ..Supply::default()
        };
        let fee = standard_occupation_fee(Space::Lessons, 1, 4);
        assert_eq!(fee, 1);

        let aff = evaluate_pre_cost_affordability(&supply, Good::Food, fee, &rules, Space::Lessons);
        assert_eq!(
            aff,
            PreCostAffordability::AffordableViaPreExchange {
                required_exchanges: vec!["B063".to_string()],
                resulting_good_amount: 4,
            }
        );

        let report = execute_pre_cost_exchanges_and_pay(
            &mut supply,
            Space::Lessons,
            &rules,
            &["B063"],
            Good::Food,
            fee,
        )
        .expect("pre-cost exchange enables payment");
        assert_eq!(supply.grain, 0);
        assert_eq!(supply.food, 3);
        assert_eq!(report.paid_cost_amount, 1);
        assert!(report.already_applied_in_pre_cost("B063"));
    }

    #[test]
    fn declining_b063_with_zero_food_rolls_back_atomically() {
        let rules = [b063_tasting_rule()];
        let mut supply = Supply {
            grain: 1,
            food: 0,
            wood: 2,
            ..Supply::default()
        };
        let before = supply.clone();
        let err = execute_pre_cost_exchanges_and_pay(
            &mut supply,
            Space::Lessons,
            &rules,
            &[],
            Good::Food,
            1,
        )
        .expect_err("declining with 0 food must fail");
        assert!(err.contains("insufficient"));
        assert_eq!(supply, before);
    }

    #[test]
    fn b063_optional_decline_with_sufficient_food_leaves_grain_untouched() {
        let rules = [b063_tasting_rule()];
        let mut supply = Supply {
            grain: 1,
            food: 2,
            ..Supply::default()
        };
        let report = execute_pre_cost_exchanges_and_pay(
            &mut supply,
            Space::Lessons,
            &rules,
            &[],
            Good::Food,
            1,
        )
        .expect("direct payment succeeds");
        assert_eq!(supply.grain, 1);
        assert_eq!(supply.food, 1);
        assert!(!report.already_applied_in_pre_cost("B063"));
    }

    #[test]
    fn b063_does_not_fire_on_other_spaces_or_twice_in_one_action() {
        let rules = [b063_tasting_rule()];
        let mut supply = Supply {
            grain: 2,
            food: 0,
            ..Supply::default()
        };
        let aff_forest =
            evaluate_pre_cost_affordability(&supply, Good::Food, 1, &rules, Space::Forest);
        assert_eq!(aff_forest, PreCostAffordability::Unaffordable);

        let aff_extra =
            evaluate_pre_cost_affordability(&supply, Good::Food, 2, &rules, Space::ExtraLessons);
        assert_eq!(aff_extra, PreCostAffordability::Unaffordable);

        let before = supply.clone();
        let err = execute_pre_cost_exchanges_and_pay(
            &mut supply,
            Space::Lessons,
            &rules,
            &["B063", "B063"],
            Good::Food,
            1,
        )
        .expect_err("cannot fire B063 twice in one action");
        assert!(err.contains("max_times_per_action"));
        assert_eq!(supply, before);
    }

    #[test]
    fn serde_roundtrip_and_v5_state_hash_invariance() {
        let mut game = Game::new(Config::default());
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 0;
        let hash_before = game.state_hash();

        let rules = [b063_tasting_rule()];
        let aff = can_afford_lessons_occupation_with_rules(&game, 0, Space::Lessons, 1, &rules);
        assert!(matches!(
            aff,
            PreCostAffordability::AffordableViaPreExchange { .. }
        ));
        assert_eq!(game.state_hash(), hash_before);

        let pending =
            build_pre_cost_pending(1, 0, Space::Lessons, &rules[0], Good::Food, 1, hash_before);
        let json = serde_json::to_string(&pending).expect("serialize pending");
        let parsed: PendingDecision = serde_json::from_str(&json).expect("deserialize pending");
        assert_eq!(parsed, pending);
    }
}
