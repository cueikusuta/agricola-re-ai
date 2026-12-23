//! Special rule and turn-condition card helpers for `B023`, `B027`, `B029`, and `B036`.
//!
//! Covered cards:
//! - `B023` 最終章 (Final Chapter): Reveals round 14's action space card face-up in front of the
//!   owner; only the owner may use it until it is placed on the game board in round 14.
//! - `B027` 工具箱 (Toolbox): After any work-phase turn in which you build at least 1 room,
//!   stable, or fence, you may build one of Joinery, Pottery, or Basketmaker's Workshop.
//! - `B029` 料理教室 (Cookery Lesson): Each time you use both a Lesson action space and a
//!   cooking (pot-symbol) improvement in the same turn, gain 1 bonus point.
//! - `B036` ガラスビン (Glass Bottles): May be played by paying 1 clay and 1 food per family
//!   member.

use crate::model::{CookeryLessonTurnActivity, Good, Player, Supply};

/// `B023` 最終章 (Final Chapter) state tracking the revealed round-14 action space card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinalChapterState {
    pub owner_player: usize,
    pub round_14_card_id: String,
    pub placed_on_board: bool,
}

impl FinalChapterState {
    /// Creates a new Final Chapter state with the round-14 action card placed in front of `owner_player`.
    pub fn new(owner_player: usize, round_14_card_id: impl Into<String>) -> Self {
        Self {
            owner_player,
            round_14_card_id: round_14_card_id.into(),
            placed_on_board: false,
        }
    }

    /// Updates board placement state when advancing to `current_round`.
    pub fn sync_round(&mut self, current_round: u8) {
        if current_round >= 14 {
            self.placed_on_board = true;
        }
    }

    /// Returns `true` while the revealed round-14 card is still exclusive to its owner.
    pub fn is_exclusive_to_owner(&self, current_round: u8) -> bool {
        !self.placed_on_board && current_round < 14
    }

    /// Returns `true` if `player` is allowed to use the revealed round-14 action space in `current_round`.
    pub fn can_use(&self, player: usize, current_round: u8) -> bool {
        if self.placed_on_board || current_round >= 14 {
            true
        } else {
            player == self.owner_player
        }
    }

    /// Returns `true` if the card is currently available as a private action space for `player`.
    pub fn is_private_action_for(&self, player: usize, current_round: u8) -> bool {
        self.is_exclusive_to_owner(current_round) && player == self.owner_player
    }
}

/// Major improvement workshops eligible for `B027` 工具箱 (Toolbox).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ToolboxWorkshop {
    /// 家具製作所 (Joinery).
    Joinery,
    /// 製陶所 (Pottery).
    Pottery,
    /// カゴ製作所 (Basketmaker's Workshop).
    BasketmakersWorkshop,
}

/// Construction activity completed during a single turn for `B027` 工具箱 (Toolbox).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkPhaseBuildSummary {
    pub rooms_built: u8,
    pub stables_built: u8,
    pub fences_built: u8,
}

impl WorkPhaseBuildSummary {
    /// Returns `true` if at least one room, stable, or fence was built.
    pub fn has_qualifying_build(self) -> bool {
        self.rooms_built > 0 || self.stables_built > 0 || self.fences_built > 0
    }
}

/// Result of evaluating `B027` 工具箱 (Toolbox) after a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolboxBuildGrant {
    pub eligible: bool,
    pub allowed_workshops: Vec<ToolboxWorkshop>,
}

/// Evaluates whether `B027` 工具箱 (Toolbox) grants a post-turn workshop build.
pub fn evaluate_toolbox_grant(
    in_work_phase: bool,
    summary: WorkPhaseBuildSummary,
    available_workshops: &[ToolboxWorkshop],
) -> ToolboxBuildGrant {
    if !in_work_phase || !summary.has_qualifying_build() {
        return ToolboxBuildGrant {
            eligible: false,
            allowed_workshops: Vec::new(),
        };
    }

    let mut allowed = Vec::new();
    for &workshop in available_workshops {
        if !allowed.contains(&workshop) {
            allowed.push(workshop);
        }
    }

    ToolboxBuildGrant {
        eligible: !allowed.is_empty(),
        allowed_workshops: allowed,
    }
}

/// Returns `true` if `target` can be built immediately after the turn via `B027` 工具箱 (Toolbox).
pub fn can_build_workshop_via_toolbox(
    in_work_phase: bool,
    summary: WorkPhaseBuildSummary,
    target: ToolboxWorkshop,
    available_workshops: &[ToolboxWorkshop],
) -> bool {
    let grant = evaluate_toolbox_grant(in_work_phase, summary, available_workshops);
    grant.eligible && grant.allowed_workshops.contains(&target)
}

/// Turn activity flags used by `B029` 料理教室 (Cooking School).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TurnActivityLog {
    pub used_lesson_action: bool,
    pub used_cooking_improvement: bool,
}

/// Computes the bonus points earned in a single turn for `B029` 料理教室 (Cooking School).
pub fn cooking_school_bonus_points(log: TurnActivityLog) -> u32 {
    if log.used_lesson_action && log.used_cooking_improvement {
        1
    } else {
        0
    }
}

/// Cumulative tracker for `B029` 料理教室 (Cooking School) bonus points across turns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CookingSchoolTracker {
    total_bonus_points: u32,
}

impl CookingSchoolTracker {
    /// Records one completed turn and returns the bonus points gained on that turn.
    pub fn record_turn(&mut self, log: TurnActivityLog) -> u32 {
        let gained = cooking_school_bonus_points(log);
        self.total_bonus_points += gained;
        gained
    }

    /// Returns the total bonus points accumulated so far.
    pub fn total_bonus_points(&self) -> u32 {
        self.total_bonus_points
    }
}

/// Returns `true` if `owner` has played `B029` 料理教室 (Cookery Lesson).
fn owns_cookery_lesson(owner: &Player) -> bool {
    owner.played_cards.iter().any(|id| id == "B029")
}

/// Grants the `B029` 料理教室 bonus point when both halves of the printed
/// same-turn pair have been used this turn, at most once per turn. Points
/// accumulate in `Player::bonus_points` (the B132 地主 pattern): printed
/// `card_points` is deliberately untouched because it must always equal the
/// sum of printed points of played cards.
fn cookery_lesson_try_award(owner: &mut Player) {
    let activity = &mut owner.cookery_lesson_turn;
    if !activity.used_lessons || !activity.used_pot_improvement || activity.awarded {
        return;
    }
    activity.awarded = true;
    owner.bonus_points = owner.bonus_points.saturating_add(1);
}

/// Records the Lessons half of the `B029` 料理教室 same-turn pair: the owner
/// placed a worker on a 授業 (Lessons) action space this turn
/// (`Space::Lessons`, or `Space::ExtraLessons` — the printed 「授業」 covers
/// every Lessons space, matching the C131 個人教師 reading recorded in
/// docs/rule-decisions.md). Called from the shared placement commit site.
pub fn cookery_lesson_note_lessons_use(owner: &mut Player) {
    if !owns_cookery_lesson(owner) {
        return;
    }
    owner.cookery_lesson_turn.used_lessons = true;
    cookery_lesson_try_award(owner);
}

/// Records the cooking half of the `B029` 料理教室 same-turn pair: the owner
/// used a cooking (pot-symbol) improvement this turn. The printed definition
/// 「:鍋:進歩を使うとは、家畜を食料にする、パンを焼くなど」 makes the term
/// functional, so every engine route that converts something to food THROUGH
/// a cooking improvement calls this: the anytime animal cook and vegetable
/// conversion (`FreeAction`), baking bread (`bake_allocated`), cooking while
/// accommodating market/bred animals (`place_animals` `plan.cook`), and
/// paying an animal play cost by cooking (`pay_animal_play_cost`). Called
/// from those sites; the caller is responsible for turn scoping where the
/// route can also run outside a work turn (harvest feeding / round-end sets
/// are dead for the award because the per-turn flags are cleared when the
/// work phase ends).
pub fn cookery_lesson_note_pot_improvement_use(owner: &mut Player) {
    if !owns_cookery_lesson(owner) {
        return;
    }
    owner.cookery_lesson_turn.used_pot_improvement = true;
    cookery_lesson_try_award(owner);
}

/// Returns the `B029` 料理教室 per-turn activity flags (read-only view for
/// tests and callers that must not mutate).
pub fn cookery_lesson_turn_activity(owner: &Player) -> CookeryLessonTurnActivity {
    owner.cookery_lesson_turn
}

/// Dynamic play cost for `B036` ガラスビン (Glass Bottles).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassBottlesCost {
    pub clay: u32,
    pub food: u32,
}

/// Computes the `B036` ガラスビン (Glass Bottles) play cost: 1 clay + 1 food per family member.
pub fn glass_bottles_cost(family_members: u32) -> GlassBottlesCost {
    GlassBottlesCost {
        clay: family_members,
        food: family_members,
    }
}

/// Returns `true` if `supply` can pay the `B036` ガラスビン (Glass Bottles) play cost.
pub fn can_pay_glass_bottles(supply: &Supply, family_members: u32) -> bool {
    let cost = glass_bottles_cost(family_members);
    supply.get(Good::Clay) >= cost.clay && supply.get(Good::Food) >= cost.food
}

/// Atomically pays the `B036` ガラスビン (Glass Bottles) play cost from `supply`.
pub fn pay_glass_bottles(
    supply: &mut Supply,
    family_members: u32,
) -> Result<GlassBottlesCost, String> {
    let cost = glass_bottles_cost(family_members);
    if !can_pay_glass_bottles(supply, family_members) {
        return Err(format!(
            "insufficient resources for Glass Bottles: need {} clay and {} food",
            cost.clay, cost.food
        ));
    }
    supply.pay(Good::Clay, cost.clay)?;
    supply.pay(Good::Food, cost.food)?;
    Ok(cost)
}
