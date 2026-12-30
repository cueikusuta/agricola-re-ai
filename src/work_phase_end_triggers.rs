//! Shared foundation for work-phase-end (before returning workers home) triggers (#586).
//!
//! Covers occupancy-based predicates, farmyard new-item detection, round-level
//! `MeetingPlace` non-use checks, exact-1-item selection validation, round-limited
//! free actions without placing a worker, renovation 1-resource cost discounts,
//! and deterministic multi-player resolution ordering.

use crate::model::{Good, Space};
use serde::{Deserialize, Serialize};

/// Snapshot of a single player's state at the end of the work phase, immediately
/// before workers are returned home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkPhaseEndSnapshot {
    pub round: u8,
    pub player_id: usize,
    /// Spaces currently occupied by this player's workers before returning home.
    pub occupied_spaces: Vec<Space>,
    /// Number of new items placed onto this player's farmyard spaces during this work phase.
    pub new_farmyard_items_placed: u32,
    /// Whether this player used `Space::MeetingPlace` during this round.
    pub meeting_place_used_this_round: bool,
}

impl WorkPhaseEndSnapshot {
    /// Returns whether this player currently occupies `space` before returning home.
    pub fn occupies(&self, space: Space) -> bool {
        self.occupied_spaces.contains(&space)
    }
}

/// Predicate evaluated at the end of the work phase before returning home.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPhaseEndPredicate {
    /// Player placed at least one new item onto a farmyard space this work phase (e.g. B140).
    AtLeastOneNewFarmyardItem,
    /// Player occupies both specified action spaces (e.g. B158 Forest+Copse, E020 Grain+Veg).
    BothSpacesOccupied(Space, Space),
    /// Player occupies strictly one of the two specified action spaces (e.g. D142 ClayPit XOR ReedBank).
    ExactlyOneSpaceOccupied(Space, Space),
    /// Player did not use `Space::MeetingPlace` during this round (e.g. D130).
    MeetingPlaceUnusedThisRound,
    /// Player occupies the specified action space.
    SpaceOccupied(Space),
    /// プレイヤーの占有・農場・集会所利用に依存せず常に成立。ラウンド窓のみで発効を
    /// 制限するカード等で使用（例：E087 はラウンド 7 と 9 のみ、占有スペース不問）。
    Always,
}

/// Evaluates a work-phase-end predicate against a player snapshot.
pub fn evaluate_predicate(
    snapshot: &WorkPhaseEndSnapshot,
    predicate: WorkPhaseEndPredicate,
) -> bool {
    match predicate {
        WorkPhaseEndPredicate::AtLeastOneNewFarmyardItem => snapshot.new_farmyard_items_placed >= 1,
        WorkPhaseEndPredicate::BothSpacesOccupied(a, b) => {
            snapshot.occupies(a) && snapshot.occupies(b)
        }
        WorkPhaseEndPredicate::ExactlyOneSpaceOccupied(a, b) => {
            snapshot.occupies(a) ^ snapshot.occupies(b)
        }
        WorkPhaseEndPredicate::MeetingPlaceUnusedThisRound => {
            !snapshot.meeting_place_used_this_round
        }
        WorkPhaseEndPredicate::SpaceOccupied(space) => snapshot.occupies(space),
        WorkPhaseEndPredicate::Always => true,
    }
}

/// 発効対象のラウンド番号の集合。不連続な指定（E026/E087 のラウンド7と9など）も可。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundWindow {
    /// 発効対象のラウンド番号（昇順・重複なしに正規化される）。
    pub rounds: Vec<u8>,
}

impl RoundWindow {
    pub fn new(rounds: impl IntoIterator<Item = u8>) -> Self {
        let mut collected: Vec<u8> = rounds.into_iter().collect();
        collected.sort_unstable();
        collected.dedup();
        Self { rounds: collected }
    }

    pub fn is_active(&self, round: u8) -> bool {
        self.rounds.contains(&round)
    }
}

/// Discount applied to the primary building resource cost of a renovation (e.g. E087).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenovationCostDiscount {
    pub primary_building_resource_reduction: u8,
}

impl RenovationCostDiscount {
    /// Applies the primary building resource discount without reducing reed or underflowing below 0.
    pub const fn apply(self, base_building_cost: u8, base_reed_cost: u8) -> (u8, u8) {
        (
            base_building_cost.saturating_sub(self.primary_building_resource_reduction),
            base_reed_cost,
        )
    }
}

/// Explicit E087 reduction. Decline is never treated as a payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum E087RenovationChoice {
    Decline,
    Material,
    Reed,
    NoResourceCost,
}

/// Free additional action granted at work-phase end without placing a worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FreeWorkPhaseEndAction {
    BuildRoom,
    PlowField,
    Renovate {
        discount: Option<RenovationCostDiscount>,
    },
    TakeExactSingleItem,
}

/// Effect produced when a work-phase-end rule triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPhaseEndEffect {
    GainGood {
        good: Good,
        amount: u32,
    },
    FreeAction {
        action: FreeWorkPhaseEndAction,
        optional: bool,
    },
}

/// Declarative work-phase-end trigger rule for a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkPhaseEndRule {
    pub card_id: String,
    pub predicate: WorkPhaseEndPredicate,
    pub round_window: Option<RoundWindow>,
    pub effect: WorkPhaseEndEffect,
}

/// Triggered resolution item emitted for a player at work-phase end.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkPhaseEndResolution {
    pub player_id: usize,
    pub card_id: String,
    pub effect: WorkPhaseEndEffect,
}

/// Evaluates all work-phase-end rules for a single player snapshot.
pub fn evaluate_player_rules(
    snapshot: &WorkPhaseEndSnapshot,
    rules: &[WorkPhaseEndRule],
) -> Vec<WorkPhaseEndResolution> {
    let mut out = Vec::new();
    for rule in rules {
        if let Some(window) = rule.round_window.as_ref() {
            if !window.is_active(snapshot.round) {
                continue;
            }
        }
        if evaluate_predicate(snapshot, rule.predicate) {
            out.push(WorkPhaseEndResolution {
                player_id: snapshot.player_id,
                card_id: rule.card_id.clone(),
                effect: rule.effect,
            });
        }
    }
    out
}

/// Pending-decision payload for a work-phase-end optional free action.
///
/// Built only from resolutions whose effect is an *optional* free action;
/// non-optional effects and goods gains are not decisions (Issue #2168 / old
/// Issue #1949 split 1/2). The engine is not wired to this type yet — the
/// display and application wiring is split 2/2.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkPhaseEndDecision {
    pub card_id: String,
    pub player_id: usize,
    pub action: FreeWorkPhaseEndAction,
}

impl WorkPhaseEndDecision {
    /// Builds the decision for a single resolution. Returns `None` when the
    /// resolution is not an optional free action (gains, mandatory actions).
    pub fn from_resolution(resolution: &WorkPhaseEndResolution) -> Option<Self> {
        match resolution.effect {
            WorkPhaseEndEffect::FreeAction {
                action,
                optional: true,
            } => Some(Self {
                card_id: resolution.card_id.clone(),
                player_id: resolution.player_id,
                action,
            }),
            _ => None,
        }
    }

    /// First optional free action in the (already turn-ordered) resolution
    /// stream. Returns `None` when no optional free action fires.
    pub fn from_resolutions(resolutions: &[WorkPhaseEndResolution]) -> Option<Self> {
        resolutions.iter().find_map(Self::from_resolution)
    }
}

/// State transition of a work-phase-end optional action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkPhaseEndTransition {
    /// No optional free action fired: nothing was offered.
    NotOffered,
    /// The player declined the optional action.
    Declined { card_id: String, player_id: usize },
    /// The player accepted: the caller must execute the action.
    Accepted {
        card_id: String,
        player_id: usize,
        action: FreeWorkPhaseEndAction,
    },
}

/// Resolves the pending decision with the player's answer.
pub fn resolve_work_phase_end_decision(
    decision: Option<&WorkPhaseEndDecision>,
    accepted: bool,
) -> WorkPhaseEndTransition {
    match decision {
        None => WorkPhaseEndTransition::NotOffered,
        Some(d) if accepted => WorkPhaseEndTransition::Accepted {
            card_id: d.card_id.clone(),
            player_id: d.player_id,
            action: d.action,
        },
        Some(d) => WorkPhaseEndTransition::Declined {
            card_id: d.card_id.clone(),
            player_id: d.player_id,
        },
    }
}

/// Orders work-phase-end resolutions deterministically by player turn order
/// starting from `start_player` (modulo `player_count`), then by `card_id`.
pub fn sort_resolutions_by_turn_order(
    resolutions: &mut [WorkPhaseEndResolution],
    start_player: usize,
    player_count: usize,
) {
    if player_count == 0 {
        resolutions.sort_by(|a, b| a.card_id.cmp(&b.card_id));
        return;
    }
    let start = start_player % player_count;
    resolutions.sort_by(|a, b| {
        let a_seat = (a.player_id + player_count - start) % player_count;
        let b_seat = (b.player_id + player_count - start) % player_count;
        a_seat.cmp(&b_seat).then_with(|| a.card_id.cmp(&b.card_id))
    });
}

/// Validation error for actions requiring strictly one selected item (e.g. E023).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExactSingleItemError {
    EmptySelection,
    MultipleItemsSelected { count: usize },
}

/// Validates that a selection contains strictly one item (0 or >=2 items are rejected).
pub fn validate_exact_single_item<T>(items: &[T]) -> Result<&T, ExactSingleItemError> {
    match items {
        [] => Err(ExactSingleItemError::EmptySelection),
        [single] => Ok(single),
        many => Err(ExactSingleItemError::MultipleItemsSelected { count: many.len() }),
    }
}

/// Active clay accumulation spaces on the board for the given player count.
///
/// In 1–2 player games only `ClayPit` is present; in 3+ player games `Hollow`
/// is also active as a clay accumulation space.
pub fn active_clay_accumulation_spaces(player_count: usize) -> Vec<Space> {
    if player_count >= 3 {
        vec![Space::ClayPit, Space::Hollow]
    } else {
        vec![Space::ClayPit]
    }
}

/// Canonical stone accumulation spaces (`WesternQuarry`, `EasternQuarry`).
pub const STONE_ACCUMULATION_SPACES: [Space; 2] = [Space::WesternQuarry, Space::EasternQuarry];

/// Evaluate E143 (Hewer / 炭鉱夫) at work-phase end:
/// From round 3 onward, if every active clay accumulation space on the board is
/// unoccupied, gain 1 Stone and 1 Food.
pub fn evaluate_e143_hewer(
    round: u8,
    occupied_spaces: &[Space],
    active_clay_spaces: &[Space],
) -> Vec<(Good, u32)> {
    if round < 3 || active_clay_spaces.is_empty() {
        return Vec::new();
    }
    if active_clay_spaces
        .iter()
        .all(|space| !occupied_spaces.contains(space))
    {
        vec![(Good::Stone, 1), (Good::Food, 1)]
    } else {
        Vec::new()
    }
}

/// Evaluate E158 (Stone Custodian / 石材保管人) at work-phase end:
/// Gain 1 Food per revealed stone accumulation space (`WesternQuarry`,
/// `EasternQuarry`) that currently holds at least 1 Stone (counted per space,
/// not per stone).
pub fn evaluate_e158_stone_custodian(revealed_stone_spaces: &[(Space, u32)]) -> u32 {
    let mut counted = [false; 2];
    for &(space, stone_amount) in revealed_stone_spaces {
        if stone_amount == 0 {
            continue;
        }
        match space {
            Space::WesternQuarry => counted[0] = true,
            Space::EasternQuarry => counted[1] = true,
            _ => {}
        }
    }
    counted.into_iter().filter(|&has_stone| has_stone).count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_snapshot(round: u8, player_id: usize) -> WorkPhaseEndSnapshot {
        WorkPhaseEndSnapshot {
            round,
            player_id,
            occupied_spaces: Vec::new(),
            new_farmyard_items_placed: 0,
            meeting_place_used_this_round: false,
        }
    }

    #[test]
    fn b140_farmyard_new_item_predicate() {
        let rule = WorkPhaseEndRule {
            card_id: "B140".to_string(),
            predicate: WorkPhaseEndPredicate::AtLeastOneNewFarmyardItem,
            round_window: None,
            effect: WorkPhaseEndEffect::GainGood {
                good: Good::Food,
                amount: 2,
            },
        };
        let mut snap = base_snapshot(3, 0);
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&rule)).is_empty());

        snap.new_farmyard_items_placed = 1;
        let res = evaluate_player_rules(&snap, std::slice::from_ref(&rule));
        assert_eq!(res.len(), 1);
        assert_eq!(
            res[0].effect,
            WorkPhaseEndEffect::GainGood {
                good: Good::Food,
                amount: 2
            }
        );
    }

    #[test]
    fn b158_both_spaces_and_d142_xor_spaces() {
        let b158 = WorkPhaseEndRule {
            card_id: "B158".to_string(),
            predicate: WorkPhaseEndPredicate::BothSpacesOccupied(Space::Forest, Space::Copse),
            round_window: None,
            effect: WorkPhaseEndEffect::GainGood {
                good: Good::Food,
                amount: 5,
            },
        };
        let d142 = WorkPhaseEndRule {
            card_id: "D142".to_string(),
            predicate: WorkPhaseEndPredicate::ExactlyOneSpaceOccupied(
                Space::ClayPit,
                Space::ReedBank,
            ),
            round_window: None,
            effect: WorkPhaseEndEffect::GainGood {
                good: Good::Vegetable,
                amount: 1,
            },
        };

        let mut snap = base_snapshot(4, 1);
        snap.occupied_spaces = vec![Space::Forest, Space::ClayPit];
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&b158)).is_empty());
        assert_eq!(
            evaluate_player_rules(&snap, std::slice::from_ref(&d142)).len(),
            1
        );

        snap.occupied_spaces.push(Space::Copse);
        snap.occupied_spaces.push(Space::ReedBank);
        assert_eq!(
            evaluate_player_rules(&snap, std::slice::from_ref(&b158)).len(),
            1
        );
        // Both ClayPit and ReedBank occupied -> XOR fails.
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&d142)).is_empty());
    }

    #[test]
    fn d130_meeting_place_non_use_and_e020_plow() {
        let d130 = WorkPhaseEndRule {
            card_id: "D130".to_string(),
            predicate: WorkPhaseEndPredicate::MeetingPlaceUnusedThisRound,
            round_window: None,
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::BuildRoom,
                optional: true,
            },
        };
        let e020 = WorkPhaseEndRule {
            card_id: "E020".to_string(),
            predicate: WorkPhaseEndPredicate::BothSpacesOccupied(
                Space::GrainSeeds,
                Space::VegetableSeeds,
            ),
            round_window: None,
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::PlowField,
                optional: true,
            },
        };

        let mut snap = base_snapshot(8, 0);
        snap.meeting_place_used_this_round = true;
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&d130)).is_empty());

        snap.meeting_place_used_this_round = false;
        snap.occupied_spaces = vec![Space::GrainSeeds, Space::VegetableSeeds];
        let res = evaluate_player_rules(&snap, &[d130, e020]);
        assert_eq!(res.len(), 2);
    }

    #[test]
    fn e023_exact_single_item_validation() {
        assert_eq!(
            validate_exact_single_item::<Good>(&[]),
            Err(ExactSingleItemError::EmptySelection)
        );
        assert_eq!(validate_exact_single_item(&[Good::Wood]), Ok(&Good::Wood));
        assert_eq!(
            validate_exact_single_item(&[Good::Wood, Good::Clay]),
            Err(ExactSingleItemError::MultipleItemsSelected { count: 2 })
        );
    }

    #[test]
    fn e026_e087_round_window_and_renovation_discount() {
        let discount = RenovationCostDiscount {
            primary_building_resource_reduction: 1,
        };
        assert_eq!(discount.apply(3, 1), (2, 1));
        assert_eq!(discount.apply(0, 1), (0, 1));

        let rule = WorkPhaseEndRule {
            card_id: "E087".to_string(),
            predicate: WorkPhaseEndPredicate::Always,
            round_window: Some(RoundWindow::new([7u8, 9])),
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::Renovate {
                    discount: Some(discount),
                },
                optional: true,
            },
        };

        // E087 は労働フェイズ終了時にラウンド 7 と 9 のみ発効（不連続。8 は発火しない）。
        // 人物配置（Space::DayLaborer 等の占有）は発効条件に含まれない。
        let mut snap = base_snapshot(4, 0);
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&rule)).is_empty());

        snap.round = 5;
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&rule)).is_empty());

        snap.round = 6;
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&rule)).is_empty());

        snap.round = 7;
        assert_eq!(
            evaluate_player_rules(&snap, std::slice::from_ref(&rule)).len(),
            1
        );

        // 不連続：ラウンド 8 は発効しない
        snap.round = 8;
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&rule)).is_empty());

        snap.round = 9;
        assert_eq!(
            evaluate_player_rules(&snap, std::slice::from_ref(&rule)).len(),
            1
        );

        snap.round = 10;
        assert!(evaluate_player_rules(&snap, std::slice::from_ref(&rule)).is_empty());
    }

    #[test]
    fn optional_action_decision_selected() {
        let res = WorkPhaseEndResolution {
            player_id: 1,
            card_id: "D130".to_string(),
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::BuildRoom,
                optional: true,
            },
        };
        let decision = WorkPhaseEndDecision::from_resolution(&res).unwrap();
        assert_eq!(decision.action, FreeWorkPhaseEndAction::BuildRoom);
        assert_eq!(
            resolve_work_phase_end_decision(Some(&decision), true),
            WorkPhaseEndTransition::Accepted {
                card_id: "D130".to_string(),
                player_id: 1,
                action: FreeWorkPhaseEndAction::BuildRoom,
            }
        );
    }

    #[test]
    fn optional_action_decision_declined() {
        let res = WorkPhaseEndResolution {
            player_id: 1,
            card_id: "D130".to_string(),
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::BuildRoom,
                optional: true,
            },
        };
        let decision = WorkPhaseEndDecision::from_resolution(&res).unwrap();
        assert_eq!(
            resolve_work_phase_end_decision(Some(&decision), false),
            WorkPhaseEndTransition::Declined {
                card_id: "D130".to_string(),
                player_id: 1,
            }
        );
    }

    #[test]
    fn optional_action_decision_no_target() {
        // Gain effects are not decisions.
        let gain = WorkPhaseEndResolution {
            player_id: 0,
            card_id: "B140".to_string(),
            effect: WorkPhaseEndEffect::GainGood {
                good: Good::Food,
                amount: 2,
            },
        };
        assert_eq!(WorkPhaseEndDecision::from_resolution(&gain), None);
        // Mandatory free actions are not decisions either.
        let mandatory = WorkPhaseEndResolution {
            player_id: 0,
            card_id: "E087".to_string(),
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::Renovate { discount: None },
                optional: false,
            },
        };
        assert_eq!(WorkPhaseEndDecision::from_resolution(&mandatory), None);
        assert_eq!(WorkPhaseEndDecision::from_resolutions(&[]), None);
        assert_eq!(
            resolve_work_phase_end_decision(None, true),
            WorkPhaseEndTransition::NotOffered
        );
        assert_eq!(
            resolve_work_phase_end_decision(None, false),
            WorkPhaseEndTransition::NotOffered
        );
    }

    #[test]
    fn optional_action_decision_picks_first_optional_in_order() {
        let gain = WorkPhaseEndResolution {
            player_id: 0,
            card_id: "B140".to_string(),
            effect: WorkPhaseEndEffect::GainGood {
                good: Good::Food,
                amount: 2,
            },
        };
        let optional = WorkPhaseEndResolution {
            player_id: 1,
            card_id: "E020".to_string(),
            effect: WorkPhaseEndEffect::FreeAction {
                action: FreeWorkPhaseEndAction::PlowField,
                optional: true,
            },
        };
        let picked = WorkPhaseEndDecision::from_resolutions(&[gain, optional]).unwrap();
        assert_eq!(picked.card_id, "E020");
        assert_eq!(picked.player_id, 1);
        assert_eq!(picked.action, FreeWorkPhaseEndAction::PlowField);
    }

    #[test]
    fn deterministic_turn_order_sorting() {
        let mut resolutions = vec![
            WorkPhaseEndResolution {
                player_id: 0,
                card_id: "E020".to_string(),
                effect: WorkPhaseEndEffect::GainGood {
                    good: Good::Food,
                    amount: 1,
                },
            },
            WorkPhaseEndResolution {
                player_id: 2,
                card_id: "B158".to_string(),
                effect: WorkPhaseEndEffect::GainGood {
                    good: Good::Food,
                    amount: 5,
                },
            },
            WorkPhaseEndResolution {
                player_id: 2,
                card_id: "B140".to_string(),
                effect: WorkPhaseEndEffect::GainGood {
                    good: Good::Food,
                    amount: 2,
                },
            },
            WorkPhaseEndResolution {
                player_id: 1,
                card_id: "D142".to_string(),
                effect: WorkPhaseEndEffect::GainGood {
                    good: Good::Vegetable,
                    amount: 1,
                },
            },
        ];

        sort_resolutions_by_turn_order(&mut resolutions, 2, 4);
        let ordered: Vec<(usize, &str)> = resolutions
            .iter()
            .map(|r| (r.player_id, r.card_id.as_str()))
            .collect();
        assert_eq!(
            ordered,
            vec![(2, "B140"), (2, "B158"), (0, "E020"), (1, "D142")]
        );
    }
}
