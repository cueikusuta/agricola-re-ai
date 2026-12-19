//! Harvest purchase, stone-accumulation trigger, and room-build reward helpers for `B065`, `B079`, `B082`, and `B111`.
//!
//! Covered cards:
//! - `B065` 小麦貯蔵庫 (Grain Silo): Depending on whether you paid wood, clay, or stone to play
//!   this card, place 1 grain on each of the next 2, 3, or 4 round spaces; collect each grain at
//!   the start of its round.
//! - `B079` 荷揚げかご (Unloading Basket): Whenever any player (including you) takes 3 or more
//!   stone from an accumulation space, gain 1 stone from the general supply.
//! - `B082` 資産価値 (Asset Value): After each harvest, you may buy exactly one building resource:
//!   1 food -> 1 wood, 1 food -> 1 clay, 2 food -> 1 reed, or 2 food -> 1 stone.
//! - `B111` 純朴な人 (Simpleton): For each newly built clay room, gain 2 food and 1 bonus point
//!   (renovating wood rooms to clay or building stone rooms does not trigger).

use crate::model::{Good, Supply};

/// Maximum valid round number in Agricola Revised Edition.
pub const MAX_ROUND: u8 = 14;

/// Payment resource chosen when playing `B065` 小麦貯蔵庫 (Grain Silo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrainSiloPayment {
    /// Paid wood -> next 2 rounds.
    Wood,
    /// Paid clay -> next 3 rounds.
    Clay,
    /// Paid stone -> next 4 rounds.
    Stone,
}

impl GrainSiloPayment {
    /// Returns the number of future rounds that receive 1 grain.
    pub fn round_span(self) -> u8 {
        match self {
            Self::Wood => 2,
            Self::Clay => 3,
            Self::Stone => 4,
        }
    }
}

/// Computes the valid future round numbers (`<= 14`) that receive 1 grain from `B065` 小麦貯蔵庫 (Grain Silo).
pub fn grain_silo_rounds(current_round: u8, payment: GrainSiloPayment) -> Vec<u8> {
    let mut rounds = Vec::new();
    for offset in 1..=payment.round_span() {
        let target = current_round.saturating_add(offset);
        if (1..=MAX_ROUND).contains(&target) {
            rounds.push(target);
        }
    }
    rounds
}

/// Applies `B079` 荷揚げかご (Unloading Basket): grants 1 stone to `owner_supply` whenever any
/// player takes 3 or more stone from an accumulation space. Returns stone gained (`0` or `1`).
pub fn apply_unloading_basket_trigger(
    owner_supply: &mut Supply,
    stone_taken_from_accum_space: u32,
) -> u32 {
    if stone_taken_from_accum_space >= 3 {
        owner_supply.gain(Good::Stone, 1);
        1
    } else {
        0
    }
}

/// Single post-harvest building-resource purchase option for `B082` 資産価値 (Asset Value).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetValuePurchase {
    /// 1 food -> 1 wood.
    Wood,
    /// 1 food -> 1 clay.
    Clay,
    /// 2 food -> 1 reed.
    Reed,
    /// 2 food -> 1 stone.
    Stone,
}

impl AssetValuePurchase {
    pub const ALL: [Self; 4] = [Self::Wood, Self::Clay, Self::Reed, Self::Stone];

    pub fn is_affordable(self, supply: &Supply) -> bool {
        supply.get(Good::Food) >= self.food_cost() && supply.get(self.good()) < u32::MAX
    }

    /// Returns the food cost for this purchase option.
    pub fn food_cost(self) -> u32 {
        match self {
            Self::Wood | Self::Clay => 1,
            Self::Reed | Self::Stone => 2,
        }
    }

    /// Returns the building resource gained by this purchase option.
    pub fn good(self) -> Good {
        match self {
            Self::Wood => Good::Wood,
            Self::Clay => Good::Clay,
            Self::Reed => Good::Reed,
            Self::Stone => Good::Stone,
        }
    }
}

/// Applies one post-harvest purchase for `B082` 資産価値 (Asset Value).
pub fn apply_asset_value_purchase(
    supply: &mut Supply,
    choice: AssetValuePurchase,
) -> Result<Good, String> {
    let gained = choice.good();
    if supply.get(gained) == u32::MAX {
        return Err("building resource at capacity".into());
    }
    supply.pay(Good::Food, choice.food_cost())?;
    supply.gain(gained, 1);
    Ok(gained)
}

/// Owner's selection for the post-harvest optional purchase trigger: either buy
/// exactly one building resource or decline the choice entirely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PostHarvestPurchaseChoice {
    /// Buy exactly one building resource with the printed food cost.
    Buy(AssetValuePurchase),
    /// Decline the purchase window entirely: nothing is spent and nothing is
    /// gained, and the trigger does not stop or error.
    Decline,
}

/// Presents the optional post-harvest purchase of `B082` 資産価値 (Asset Value)
/// exactly once per harvest. The trigger is reset per harvest (a fresh
/// `PostHarvestPurchaseTrigger` per harvest), so each harvest offers at most
/// one decision; a second `offer` in the same harvest returns an error instead
/// of silently granting a second purchase.
///
/// 参考OSS資料の確認（2026-12-19、有志OSS実装・公式資料一覧）:
/// - open-agricola（Apache-2.0、`https://github.com/titanxxh/open-agricola`）:
///   公式資料の確認は省略せず、カード契約（Card contract）と収穫の任意選択の
///   分離（収穫後の任意購入は専用トリガーとして提示され、購入しない選択は
///   異常終了させず単に何も起きない）に倣った。
/// - Lehi-Innovation boardgame-rules（`https://lehi-innovation.github.io/boardgame-rules/rules/agricola/`）:
///   収穫の3相（Field/Feeding/Breeding）を分離して記述し、後収穫の任意選択は
///   各フェーズの評価とは独立に提示される点を参考にした。
/// - 取り入れる点: 1回だけ提示、購入しない選択は正常完了（`Ok(None)`）、収穫ごとに
///   新しいトリガーを用意する。
/// - 取り入れない点: 購入不可時の最適解探索や支払い不足時の部分処理は本語彙の
///   責任外（購入不能は `apply_asset_value_purchase` がエラーとして返す）とし、
///   この触る範囲（収穫後配布経路とそのテスト）では B082 のカード定義登録や他カードは扱わない。
#[derive(Debug, Clone, Default)]
pub struct PostHarvestPurchaseTrigger {
    offered: bool,
}

impl PostHarvestPurchaseTrigger {
    /// Fresh trigger for one harvest.
    pub fn new() -> Self {
        Self { offered: false }
    }

    /// `true` after the single per-harvest presentation has been consumed.
    pub fn is_offered(&self) -> bool {
        self.offered
    }

    /// Present the optional purchase choice exactly once. A decline resolves
    /// to `Ok(None)` without touching the supply; a purchase resolves to
    /// `Ok(Some(good))`. A second call in the same harvest returns an error.
    pub fn offer(
        &mut self,
        owner: &mut Supply,
        choice: PostHarvestPurchaseChoice,
    ) -> Result<Option<Good>, String> {
        if self.offered {
            return Err("post-harvest purchase may only be presented once per harvest".to_string());
        }
        let result = match choice {
            PostHarvestPurchaseChoice::Decline => Ok(None),
            PostHarvestPurchaseChoice::Buy(purchase) => {
                apply_asset_value_purchase(owner, purchase).map(Some)
            }
        };
        if result.is_ok() {
            self.offered = true;
        }
        result
    }
}

/// Room construction or renovation event checked by `B111` 純朴な人 (Simpleton).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomBuildEvent {
    NewWoodRoom,
    NewClayRoom,
    NewStoneRoom,
    RenovateWoodToClay,
    RenovateClayToStone,
}

/// Reward granted by `B111` 純朴な人 (Simpleton) for newly built clay rooms.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SimpletonReward {
    pub food_gained: u32,
    pub bonus_points: u32,
}

/// Applies `B111` 純朴な人 (Simpleton): grants 2 food and 1 bonus point per newly built clay room.
pub fn apply_simpleton_room_build(
    supply: &mut Supply,
    event: RoomBuildEvent,
    rooms_count: u32,
) -> SimpletonReward {
    if event != RoomBuildEvent::NewClayRoom || rooms_count == 0 {
        return SimpletonReward::default();
    }
    let food_gained = rooms_count * 2;
    supply.gain(Good::Food, food_gained);
    SimpletonReward {
        food_gained,
        bonus_points: rooms_count,
    }
}

#[cfg(test)]
mod post_harvest_purchase_trigger_tests {
    use super::*;

    #[test]
    fn decline_choice_does_not_stop_or_change_supply() {
        let mut supply = Supply::default();
        supply.set(Good::Food, 4);
        let mut trigger = PostHarvestPurchaseTrigger::new();

        let result = trigger.offer(&mut supply, PostHarvestPurchaseChoice::Decline);

        assert_eq!(result.expect("decline resolves without error"), None);
        assert!(trigger.is_offered());
        assert_eq!(supply.get(Good::Food), 4);
        assert_eq!(supply.get(Good::Wood), 0);
        assert_eq!(supply.get(Good::Clay), 0);
        assert_eq!(supply.get(Good::Reed), 0);
        assert_eq!(supply.get(Good::Stone), 0);
    }

    #[test]
    fn each_buy_option_grants_one_resource_and_marks_trigger_offered() {
        for (choice, food_cost, good) in [
            (AssetValuePurchase::Wood, 1u32, Good::Wood),
            (AssetValuePurchase::Clay, 1u32, Good::Clay),
            (AssetValuePurchase::Reed, 2u32, Good::Reed),
            (AssetValuePurchase::Stone, 2u32, Good::Stone),
        ] {
            let mut supply = Supply::default();
            supply.set(Good::Food, 6);
            let mut trigger = PostHarvestPurchaseTrigger::new();

            let result = trigger.offer(&mut supply, PostHarvestPurchaseChoice::Buy(choice));

            assert_eq!(result.expect("purchase resolves"), Some(good));
            assert!(trigger.is_offered());
            assert_eq!(supply.get(Good::Food), 6 - food_cost);
            assert_eq!(supply.get(good), 1);
        }
    }

    #[test]
    fn trigger_presents_choice_only_once_per_harvest() {
        let mut supply = Supply::default();
        supply.set(Good::Food, 6);
        let mut trigger = PostHarvestPurchaseTrigger::new();

        trigger
            .offer(
                &mut supply,
                PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Wood),
            )
            .expect("first offer resolves");

        let second = trigger.offer(
            &mut supply,
            PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Clay),
        );
        assert!(second.is_err());
        assert_eq!(supply.get(Good::Clay), 0);

        let mut fresh = PostHarvestPurchaseTrigger::new();
        fresh
            .offer(&mut supply, PostHarvestPurchaseChoice::Decline)
            .expect("decline resolves");
        let second_decline = fresh.offer(&mut supply, PostHarvestPurchaseChoice::Decline);
        assert!(second_decline.is_err());
    }

    #[test]
    fn decline_before_any_buy_keeps_purchase_possible_on_a_new_harvest() {
        let mut supply = Supply::default();
        supply.set(Good::Food, 6);
        let mut first_harvest = PostHarvestPurchaseTrigger::new();
        first_harvest
            .offer(&mut supply, PostHarvestPurchaseChoice::Decline)
            .expect("decline resolves");

        let mut second_harvest = PostHarvestPurchaseTrigger::new();
        let result = second_harvest.offer(
            &mut supply,
            PostHarvestPurchaseChoice::Buy(AssetValuePurchase::Reed),
        );

        assert_eq!(result.expect("second harvest may buy"), Some(Good::Reed));
        assert_eq!(supply.get(Good::Reed), 1);
        assert_eq!(supply.get(Good::Food), 4);
    }
}
