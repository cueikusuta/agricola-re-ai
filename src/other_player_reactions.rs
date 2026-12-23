//! Shared foundation primitives for action-space reactions triggered by other
//! players (or any player), addressing the 4 missing engine capabilities tracked
//! in Issue #553 (E066 / C145 / E160 / D160):
//!
//! 1. Actor scope filtering (`OwnerOnly`, `OtherPlayersOnly`, `AnyPlayer`) — E066.
//! 2. Recipient selection (`CardOwner`, `ActingPlayer`, `Both`) — E160.
//! 3. Adjacent-space occupancy predicate — C145.
//! 4. First-turn-of-round & family-growth event predicates — D160.
//!
//! Also provides `ReactionExecutionGuard` so running reactions after `AfterWorker`
//! and `resolve_pending_and_resume` is strictly idempotent per action visit.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::model::{Good, Player, Space};

/// Which player's action-space use may trigger a reaction rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorScope {
    OwnerOnly,
    OtherPlayersOnly,
    AnyPlayer,
}

impl ActorScope {
    pub fn matches(self, owner: usize, acting_player: usize) -> bool {
        match self {
            ActorScope::OwnerOnly => acting_player == owner,
            ActorScope::OtherPlayersOnly => acting_player != owner,
            ActorScope::AnyPlayer => true,
        }
    }
}

/// Who receives the reward when a reaction rule fires.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactionRecipient {
    CardOwner,
    ActingPlayer,
    Both,
}

impl ReactionRecipient {
    pub fn resolve_players(self, owner: usize, acting_player: usize) -> Vec<usize> {
        match self {
            ReactionRecipient::CardOwner => vec![owner],
            ReactionRecipient::ActingPlayer => vec![acting_player],
            ReactionRecipient::Both => {
                if owner == acting_player {
                    vec![owner]
                } else {
                    vec![owner, acting_player]
                }
            }
        }
    }
}

/// Condition evaluated against an `ActionSpaceReactionContext`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactionCondition {
    Always,
    SpaceIn(Vec<Space>),
    FirstTurnOfRound,
    FamilyGrowthPerformed,
    /// True when the used space was a renovation space (after_renovation trigger).
    AfterRenovation,
    /// True when at least one space adjacent to the used space is already occupied.
    AnyAdjacentSpaceOccupied,
    /// True when at least one of the specified adjacent spaces is occupied.
    SpecificAdjacentOccupied(Vec<Space>),
    All(Vec<ReactionCondition>),
}

impl ReactionCondition {
    pub fn matches(&self, ctx: &ActionSpaceReactionContext) -> bool {
        match self {
            ReactionCondition::Always => true,
            ReactionCondition::SpaceIn(spaces) => spaces.contains(&ctx.used_space),
            ReactionCondition::FirstTurnOfRound => ctx.turn_index_in_round == 0,
            ReactionCondition::FamilyGrowthPerformed => ctx.performed_family_growth,
            ReactionCondition::AfterRenovation => ctx.performed_renovation,
            ReactionCondition::AnyAdjacentSpaceOccupied => !ctx.adjacent_occupied_spaces.is_empty(),
            ReactionCondition::SpecificAdjacentOccupied(spaces) => spaces
                .iter()
                .any(|s| ctx.adjacent_occupied_spaces.contains(s)),
            ReactionCondition::All(conds) => conds.iter().all(|c| c.matches(ctx)),
        }
    }
}

/// Concrete resource reward granted by a reaction rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionReward {
    pub good: Good,
    pub amount: u32,
}

/// Declarative reaction rule owned by a player's played card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherPlayerReactionRule {
    pub card_id: String,
    pub owner: usize,
    pub actor_scope: ActorScope,
    pub recipient: ReactionRecipient,
    pub condition: ReactionCondition,
    pub rewards: Vec<ReactionReward>,
}

/// Snapshot of a completed action-space visit used to evaluate reaction rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionSpaceReactionContext {
    pub action_uid: String,
    pub round: u8,
    pub turn_index_in_round: usize,
    pub acting_player: usize,
    pub used_space: Space,
    pub performed_family_growth: bool,
    pub performed_renovation: bool,
    #[serde(default)]
    pub adjacent_occupied_spaces: BTreeSet<Space>,
}

/// Single resolved grant produced by evaluating reaction rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionGrant {
    pub card_id: String,
    pub owner: usize,
    pub recipient: usize,
    pub good: Good,
    pub amount: u32,
}

/// Idempotency guard ensuring that a single action-space visit triggers reactions
/// at most once across direct `AfterWorker` and `resolve_pending_and_resume` paths.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReactionExecutionGuard {
    executed_action_uids: BTreeSet<String>,
}

impl ReactionExecutionGuard {
    pub fn new() -> Self {
        Self {
            executed_action_uids: BTreeSet::new(),
        }
    }

    /// Attempts to claim execution for `action_uid`. Returns `true` the first time
    /// and `false` on any subsequent duplicate invocation.
    pub fn mark_once(&mut self, action_uid: &str) -> bool {
        self.executed_action_uids.insert(action_uid.to_string())
    }

    pub fn has_executed(&self, action_uid: &str) -> bool {
        self.executed_action_uids.contains(action_uid)
    }

    pub fn clear_round(&mut self) {
        self.executed_action_uids.clear();
    }

    /// Returns `true` if no action UIDs have been recorded (used for serde skip_serializing_if).
    pub fn is_empty(&self) -> bool {
        self.executed_action_uids.is_empty()
    }
}

/// Evaluates `rules` in deterministic clockwise seat order starting from
/// `ctx.acting_player` (preserving input order among rules owned by the same player).
pub fn evaluate_action_space_reactions(
    rules: &[OtherPlayerReactionRule],
    ctx: &ActionSpaceReactionContext,
    player_count: usize,
) -> Vec<ReactionGrant> {
    if player_count == 0 {
        return Vec::new();
    }

    let mut grants = Vec::new();
    for offset in 0..player_count {
        let seat = (ctx.acting_player + offset) % player_count;
        for rule in rules {
            if rule.owner != seat {
                continue;
            }
            if !rule.actor_scope.matches(rule.owner, ctx.acting_player) {
                continue;
            }
            if !rule.condition.matches(ctx) {
                continue;
            }
            for recipient in rule
                .recipient
                .resolve_players(rule.owner, ctx.acting_player)
            {
                for reward in &rule.rewards {
                    if reward.amount > 0 {
                        grants.push(ReactionGrant {
                            card_id: rule.card_id.clone(),
                            owner: rule.owner,
                            recipient,
                            good: reward.good,
                            amount: reward.amount,
                        });
                    }
                }
            }
        }
    }
    grants
}

/// Evaluates and applies reaction grants to `players` exactly once per `ctx.action_uid`.
/// Returns an empty `Vec` if `guard` has already recorded `ctx.action_uid`.
pub fn apply_action_space_reactions(
    players: &mut [Player],
    rules: &[OtherPlayerReactionRule],
    ctx: &ActionSpaceReactionContext,
    guard: &mut ReactionExecutionGuard,
) -> Vec<ReactionGrant> {
    if !guard.mark_once(&ctx.action_uid) {
        return Vec::new();
    }
    let grants = evaluate_action_space_reactions(rules, ctx, players.len());
    for grant in &grants {
        if let Some(player) = players.get_mut(grant.recipient) {
            player.supply.gain(grant.good, grant.amount);
        }
    }
    grants
}

/// Canonical rule builder for E066-style "other player uses Forest -> owner gains 1 Grain".
pub fn e066_other_player_forest_rule(owner: usize) -> OtherPlayerReactionRule {
    OtherPlayerReactionRule {
        card_id: "E066".to_string(),
        owner,
        actor_scope: ActorScope::OtherPlayersOnly,
        recipient: ReactionRecipient::CardOwner,
        condition: ReactionCondition::SpaceIn(vec![Space::Forest]),
        rewards: vec![ReactionReward {
            good: Good::Grain,
            amount: 1,
        }],
    }
}

/// Canonical rule builder for E160-style "acting player gains reward when using matching space".
pub fn e160_acting_player_reward_rule(
    owner: usize,
    actor_scope: ActorScope,
    spaces: Vec<Space>,
    good: Good,
    amount: u32,
) -> OtherPlayerReactionRule {
    OtherPlayerReactionRule {
        card_id: "E160".to_string(),
        owner,
        actor_scope,
        recipient: ReactionRecipient::ActingPlayer,
        condition: ReactionCondition::SpaceIn(spaces),
        rewards: vec![ReactionReward { good, amount }],
    }
}

/// Canonical rule builder for C145-style "Forest/Copse used while an adjacent space is occupied".
pub fn c145_adjacent_forest_rule(owner: usize, good: Good, amount: u32) -> OtherPlayerReactionRule {
    OtherPlayerReactionRule {
        card_id: "C145".to_string(),
        owner,
        actor_scope: ActorScope::AnyPlayer,
        recipient: ReactionRecipient::CardOwner,
        condition: ReactionCondition::All(vec![
            ReactionCondition::SpaceIn(vec![Space::Forest, Space::Copse, Space::Grove]),
            ReactionCondition::AnyAdjacentSpaceOccupied,
        ]),
        rewards: vec![ReactionReward { good, amount }],
    }
}

/// Canonical rule builder for D160-style "first turn of round + family growth".
pub fn d160_first_turn_family_growth_rule(
    owner: usize,
    good: Good,
    amount: u32,
) -> OtherPlayerReactionRule {
    OtherPlayerReactionRule {
        card_id: "D160".to_string(),
        owner,
        actor_scope: ActorScope::AnyPlayer,
        recipient: ReactionRecipient::CardOwner,
        condition: ReactionCondition::All(vec![
            ReactionCondition::FirstTurnOfRound,
            ReactionCondition::FamilyGrowthPerformed,
        ]),
        rewards: vec![ReactionReward { good, amount }],
    }
}

/// Card-level reaction kinds wired from `src/cards/band_*.rs` (Issue #1642).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OtherPlayerReactionCardKind {
    /// E160 海藻集め (Kelp Gatherer): when another player uses Fishing,
    /// the acting player gains 1 Food and the owner gains 1 Vegetable.
    E160KelpGatherer,
    /// D160 助産師 (Midwife): when another player performs Family Growth on
    /// their first worker placement of a round, the owner gains 1 Grain.
    D160Midwife,
}

/// Printed E160 (海藻集め / Kelp Gatherer) reaction rules:
/// whenever another player uses `Space::Fishing`, that acting player gains 1 Food
/// and the card owner gains 1 Vegetable.
pub fn e160_kelp_gatherer_rules(owner: usize) -> Vec<OtherPlayerReactionRule> {
    vec![
        e160_acting_player_reward_rule(
            owner,
            ActorScope::OtherPlayersOnly,
            vec![Space::Fishing],
            Good::Food,
            1,
        ),
        OtherPlayerReactionRule {
            card_id: "E160_owner".to_string(),
            owner,
            actor_scope: ActorScope::OtherPlayersOnly,
            recipient: ReactionRecipient::CardOwner,
            condition: ReactionCondition::SpaceIn(vec![Space::Fishing]),
            rewards: vec![ReactionReward {
                good: Good::Vegetable,
                amount: 1,
            }],
        },
    ]
}

/// Printed D160 (助産師 / Midwife) reaction rule:
/// whenever another player performs Family Growth on their first turn of a round,
/// the card owner gains 1 Grain (owner's own growth and 2nd+ placements do not fire).
pub fn d160_midwife_rule(owner: usize) -> OtherPlayerReactionRule {
    OtherPlayerReactionRule {
        card_id: "D160".to_string(),
        owner,
        actor_scope: ActorScope::OtherPlayersOnly,
        recipient: ReactionRecipient::CardOwner,
        condition: ReactionCondition::All(vec![
            ReactionCondition::FirstTurnOfRound,
            ReactionCondition::FamilyGrowthPerformed,
        ]),
        rewards: vec![ReactionReward {
            good: Good::Grain,
            amount: 1,
        }],
    }
}

/// Collects all `OtherPlayerReactionRule`s from players' played cards that have
/// `OtherPlayerReactionCard` effects. This converts the declarative card kinds
/// (E160KelpGatherer, D160Midwife, etc.) into concrete reaction rules.
pub fn collect_other_player_reaction_rules(
    card_set: &crate::cards::CardSet,
    players: &[Player],
) -> Vec<OtherPlayerReactionRule> {
    let mut rules = Vec::new();
    for (owner, player) in players.iter().enumerate() {
        for card_id in &player.played_cards {
            if let Some(card) = card_set.definition(card_id) {
                for effect in &card.effects {
                    if let crate::cards::CardEffect::OtherPlayerReactionCard { kind } = effect {
                        match kind {
                            crate::other_player_reactions::OtherPlayerReactionCardKind::E160KelpGatherer => {
                                rules.extend(e160_kelp_gatherer_rules(owner));
                            }
                            crate::other_player_reactions::OtherPlayerReactionCardKind::D160Midwife => {
                                rules.push(d160_midwife_rule(owner));
                            }
                        }
                    }
                }
            }
        }
    }
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn e160_kelp_gatherer_grants_food_to_actor_and_vegetable_to_owner() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 1642,
            ..Config::default()
        });
        let p0_veg_before = game.public.players[0].supply.get(Good::Vegetable);
        let p1_food_before = game.public.players[1].supply.get(Good::Food);
        let rules = e160_kelp_gatherer_rules(0);
        let mut guard = ReactionExecutionGuard::new();

        // Owner using Fishing must not fire.
        let own_ctx = ActionSpaceReactionContext {
            action_uid: "r2-t0-p0".to_string(),
            round: 2,
            turn_index_in_round: 0,
            acting_player: 0,
            used_space: Space::Fishing,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let own_grants =
            apply_action_space_reactions(&mut game.public.players, &rules, &own_ctx, &mut guard);
        assert!(own_grants.is_empty());

        // Other player using Fishing fires both grants.
        let other_ctx = ActionSpaceReactionContext {
            action_uid: "r2-t1-p1".to_string(),
            round: 2,
            turn_index_in_round: 1,
            acting_player: 1,
            used_space: Space::Fishing,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let grants =
            apply_action_space_reactions(&mut game.public.players, &rules, &other_ctx, &mut guard);
        assert_eq!(grants.len(), 2);
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            p1_food_before + 1
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Vegetable),
            p0_veg_before + 1
        );
    }

    #[test]
    fn d160_midwife_grants_grain_only_on_other_player_first_turn_family_growth() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 1643,
            ..Config::default()
        });
        let p0_grain_before = game.public.players[0].supply.get(Good::Grain);
        let rules = vec![d160_midwife_rule(0)];
        let mut guard = ReactionExecutionGuard::new();

        // Owner's own first-turn family growth does not trigger.
        let own_ctx = ActionSpaceReactionContext {
            action_uid: "r5-t0-p0".to_string(),
            round: 5,
            turn_index_in_round: 0,
            acting_player: 0,
            used_space: Space::FamilyGrowthWithRoom,
            performed_family_growth: true,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        assert!(apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &own_ctx,
            &mut guard,
        )
        .is_empty());

        // Other player's 2nd turn family growth does not trigger.
        let second_turn_ctx = ActionSpaceReactionContext {
            action_uid: "r5-t1-p1".to_string(),
            round: 5,
            turn_index_in_round: 1,
            acting_player: 1,
            used_space: Space::FamilyGrowthWithRoom,
            performed_family_growth: true,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        assert!(apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &second_turn_ctx,
            &mut guard,
        )
        .is_empty());

        // Other player's 1st turn without actual family growth (minor only) does not trigger.
        let no_growth_ctx = ActionSpaceReactionContext {
            action_uid: "r5-t0-p1-nogrowth".to_string(),
            round: 5,
            turn_index_in_round: 0,
            acting_player: 1,
            used_space: Space::FamilyGrowthWithRoom,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        assert!(apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &no_growth_ctx,
            &mut guard,
        )
        .is_empty());

        // Other player's 1st turn family growth grants 1 Grain to owner.
        let trigger_ctx = ActionSpaceReactionContext {
            action_uid: "r5-t0-p1-growth".to_string(),
            round: 5,
            turn_index_in_round: 0,
            acting_player: 1,
            used_space: Space::FamilyGrowthWithRoom,
            performed_family_growth: true,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let grants = apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &trigger_ctx,
            &mut guard,
        );
        assert_eq!(grants.len(), 1);
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain),
            p0_grain_before + 1
        );
    }

    #[test]
    fn e066_fires_only_for_other_players_and_never_owner() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 101,
            ..Config::default()
        });
        let rules = vec![e066_other_player_forest_rule(0)];
        let mut guard = ReactionExecutionGuard::new();

        // Owner uses Forest -> must NOT trigger
        let owner_ctx = ActionSpaceReactionContext {
            action_uid: "r1-t0".to_string(),
            round: 1,
            turn_index_in_round: 0,
            acting_player: 0,
            used_space: Space::Forest,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let grants =
            apply_action_space_reactions(&mut game.public.players, &rules, &owner_ctx, &mut guard);
        assert!(grants.is_empty());
        assert_eq!(game.public.players[0].supply.grain, 0);

        // Other player uses Forest -> owner gains 1 Grain
        let other_ctx = ActionSpaceReactionContext {
            action_uid: "r1-t1".to_string(),
            round: 1,
            turn_index_in_round: 1,
            acting_player: 1,
            used_space: Space::Forest,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let grants =
            apply_action_space_reactions(&mut game.public.players, &rules, &other_ctx, &mut guard);
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].recipient, 0);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.players[1].supply.grain, 0);
    }

    #[test]
    fn e160_grants_reward_to_acting_player_not_card_owner() {
        let mut game = Game::new(Config {
            players: 3,
            seed: 102,
            ..Config::default()
        });
        let before_p2_food = game.public.players[2].supply.food;
        let before_p0_food = game.public.players[0].supply.food;
        let rules = vec![e160_acting_player_reward_rule(
            0,
            ActorScope::OtherPlayersOnly,
            vec![Space::ClayPit],
            Good::Food,
            2,
        )];
        let mut guard = ReactionExecutionGuard::new();

        let ctx = ActionSpaceReactionContext {
            action_uid: "r2-t0".to_string(),
            round: 2,
            turn_index_in_round: 0,
            acting_player: 2,
            used_space: Space::ClayPit,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let grants =
            apply_action_space_reactions(&mut game.public.players, &rules, &ctx, &mut guard);
        assert_eq!(grants.len(), 1);
        assert_eq!(grants[0].owner, 0);
        assert_eq!(grants[0].recipient, 2);
        assert_eq!(game.public.players[2].supply.food, before_p2_food + 2);
        assert_eq!(game.public.players[0].supply.food, before_p0_food);
    }

    #[test]
    fn c145_requires_adjacent_occupied_space() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 103,
            ..Config::default()
        });
        let rules = vec![c145_adjacent_forest_rule(0, Good::Wood, 1)];
        let mut guard = ReactionExecutionGuard::new();

        let empty_adj_ctx = ActionSpaceReactionContext {
            action_uid: "r3-t0".to_string(),
            round: 3,
            turn_index_in_round: 0,
            acting_player: 1,
            used_space: Space::Forest,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let grants = apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &empty_adj_ctx,
            &mut guard,
        );
        assert!(grants.is_empty());

        let mut adj = BTreeSet::new();
        adj.insert(Space::ClayPit);
        let occupied_adj_ctx = ActionSpaceReactionContext {
            action_uid: "r3-t1".to_string(),
            round: 3,
            turn_index_in_round: 1,
            acting_player: 1,
            used_space: Space::Forest,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: adj,
        };
        let grants = apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &occupied_adj_ctx,
            &mut guard,
        );
        assert_eq!(grants.len(), 1);
        assert_eq!(game.public.players[0].supply.wood, 1);
    }

    #[test]
    fn d160_checks_first_turn_of_round_and_idempotency_guard() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 104,
            ..Config::default()
        });
        let rules = vec![d160_first_turn_family_growth_rule(0, Good::Reed, 1)];
        let mut guard = ReactionExecutionGuard::new();

        // Turn 1 (not first turn of round) -> must NOT fire
        let late_ctx = ActionSpaceReactionContext {
            action_uid: "r5-t1".to_string(),
            round: 5,
            turn_index_in_round: 1,
            acting_player: 1,
            used_space: Space::FamilyGrowthWithRoom,
            performed_family_growth: true,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        assert!(apply_action_space_reactions(
            &mut game.public.players,
            &rules,
            &late_ctx,
            &mut guard
        )
        .is_empty());

        // Turn 0 + family growth -> fires once
        let first_ctx = ActionSpaceReactionContext {
            action_uid: "r5-t0".to_string(),
            round: 5,
            turn_index_in_round: 0,
            acting_player: 1,
            used_space: Space::FamilyGrowthWithRoom,
            performed_family_growth: true,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        let first =
            apply_action_space_reactions(&mut game.public.players, &rules, &first_ctx, &mut guard);
        assert_eq!(first.len(), 1);
        assert_eq!(game.public.players[0].supply.reed, 1);

        // Re-invoking with the same action_uid (e.g. after pending resume) must be a no-op
        let duplicate =
            apply_action_space_reactions(&mut game.public.players, &rules, &first_ctx, &mut guard);
        assert!(duplicate.is_empty());
        assert_eq!(game.public.players[0].supply.reed, 1);
    }

    #[test]
    fn clockwise_seat_ordering_and_serde_round_trip() {
        let rules = vec![
            e066_other_player_forest_rule(0),
            e066_other_player_forest_rule(2),
        ];
        let ctx = ActionSpaceReactionContext {
            action_uid: "r1-t0".to_string(),
            round: 1,
            turn_index_in_round: 0,
            acting_player: 1,
            used_space: Space::Forest,
            performed_family_growth: false,
            performed_renovation: false,
            adjacent_occupied_spaces: BTreeSet::new(),
        };
        // Starting clockwise from acting_player=1 in 3p: seat 1 -> seat 2 -> seat 0
        let grants = evaluate_action_space_reactions(&rules, &ctx, 3);
        assert_eq!(grants.len(), 2);
        assert_eq!(grants[0].owner, 2);
        assert_eq!(grants[1].owner, 0);

        let json = serde_json::to_string(&rules).expect("serialize rules");
        let parsed: Vec<OtherPlayerReactionRule> =
            serde_json::from_str(&json).expect("deserialize rules");
        assert_eq!(parsed, rules);
    }
}
