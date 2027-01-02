//! Harvest operations, with external decisions specified in a replayable plan.
//! Official order: field phase, feeding phase, breeding phase.
use crate::breeding::BreedingPlan;
use crate::card_stack::{get_stack_mut, remove_stack, CardStackToken};
use crate::cards::{CardDefinition, CardEffect, CardSet};
use crate::engine::find_free_fence_site_for_e149;
use crate::engine::Result;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedSource {
    StoredFood,
    Joinery,
    Pottery,
    Basketry,
    Vegetables,
    Grain,
    Sheep,
    Boar,
    Cattle,
}

impl FeedSource {
    pub const ALL: [Self; 9] = [
        Self::StoredFood,
        Self::Joinery,
        Self::Pottery,
        Self::Basketry,
        Self::Vegetables,
        Self::Grain,
        Self::Sheep,
        Self::Boar,
        Self::Cattle,
    ];
}

/// Serde skip helper: a declined (0) `FeedingPlan::c070_cook` stays out of
/// the save JSON so pending decisions stamped before the field existed keep
/// byte-identical serialization (the `breeding.rs::is_zero_u32` pattern).
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Serde skip helper: a declined (`Skip`) `FeedingPlan::e039_paintbrush`
/// stays out of the save JSON so pending decisions stamped before the field
/// existed keep byte-identical serialization (the A061 `a061_bake` pattern).
fn is_paintbrush_skip(v: &crate::threshold_and_cache_ops::PaintbrushChoice) -> bool {
    *v == crate::threshold_and_cache_ops::PaintbrushChoice::Skip
}

/// A decision artifact from the policy: which resources to use first and
/// whether to defer eating livestock breeding pairs until other resources
/// have been considered. The rule engine validates and executes the plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedingPlan {
    pub priorities: Vec<FeedSource>,
    pub preserve_pairs_first: bool,
    /// Voluntary use of workshop processing, even if the family is already fed.
    #[serde(default)]
    pub extra_crafting: Vec<Improvement>,
    /// C066 永遠のライ麦畑: at grain >= 3 the owner may take 1 grain INSTEAD
    /// of the 1 food. `true` opts back into the food. Default `false`
    /// (= take the grain), matching spec test C066-three and the card text
    /// 「3以上ある場合は代わりに小麦1を得る」. PR #385 review finding (b).
    #[serde(default)]
    pub c066_take_food_instead: bool,
    /// A118 樹木庭師: how many times to run the printed "pay 1 food, gain
    /// 1 wood" exchange during the harvest field phase. Capped at 2 by
    /// validation (「1つにつき食料1で購入…木材2まで」). Executed plan-driven by
    /// `harvest_fields`; the dispatcher scan stays dormant. Default 0.
    /// PR #385 review finding (c).
    #[serde(default)]
    pub a118_wood_buys: u32,
    /// C070 レタス畑 (Lettuce Patch): during each harvest field phase the
    /// owner may turn each vegetable harvested from this card field into
    /// 4 food, one at a time (`harvested_this_card_at_least` n=1,
    /// 「このカードから収穫した野菜を、すぐに食料4に変換してもよい」).
    /// The plan carries how many of this field phase's C070 vegetables to
    /// convert; execution clamps the count to the vegetables actually
    /// harvested from the card this phase, so a stale or tampered plan can
    /// never convert more than was harvested. 0 declines. Frozen with the
    /// other field-phase choices in `continue_harvest_replan` (A118 shape).
    /// Skipped while 0 (the `breeding.rs::is_zero_u32` pattern) so saves and
    /// fixtures stamped before this field existed keep byte-identical
    /// pending decisions and their stamped `integrity_hash` still verifies
    /// on load (the PR #327 / #2863 byte-identical pattern).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub c070_cook: u32,
    /// A061 箕 (Winnowing Fan): after the field phase of each harvest the
    /// owner with a bread-marked (baking) improvement in play may exchange
    /// exactly 1 grain for 2 food. `false` declines. The printed effect is a
    /// single unit (「小麦1だけ」), so the plan carries no amount: at most one
    /// such exchange resolves per harvest, and the exchange is skipped (no
    /// partial payment) when the owner holds no baking improvement or no
    /// grain. The conversion is NOT a Bake Bread action (printed
    /// 「これは「パンを焼く」アクションとみなさない」). Default false.
    /// Skipped while false so saves and fixtures stamped before this field
    /// existed (e.g. the D099 browser fixture) keep byte-identical pending
    /// decisions and their stamped `integrity_hash` still verifies on load
    /// (the PR #327 byte-identical pattern).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub a061_bake: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub c107_bake_bread: bool,
    /// A062 樽詰ビール (Beer Keg): during the feeding phase of each harvest
    /// the owner may exchange `a062_grain` grain (1..=3) for exactly 3 food
    /// and `grain - 1` bonus points. 0 declines. Validated: <= 3.
    #[serde(default)]
    pub a062_grain: u32,
    /// C055 アトリエ (Studio): during the feeding phase of each harvest the
    /// owner may run exactly one conversion: wood/clay -> 2 food, stone ->
    /// 3 food. None declines.
    #[serde(default)]
    pub c055_convert: Option<Good>,
    /// C059 シュナップス蒸留所 (Schnapps Distillery): during the feeding
    /// phase of each harvest the owner may cook 1 vegetable into 5 food.
    #[serde(default)]
    pub c059_cook: bool,
    /// C063 クラフトビール醸造所 (Craft Brewery): during the feeding phase
    /// of each harvest the owner may brew: 1 grain from supply AND 1 grain
    /// taken from a standing grain field (taken by `c063_field_taken` at the
    /// start of the field phase) -> 4 food and 2 points.
    #[serde(default)]
    pub c063_brew: bool,
    /// D062 ビールタップ (Beer Tap): during the feeding phase of each
    /// harvest the owner may exchange exactly 2/3/4 grain for 3/6/9 food
    /// (one shared choice per harvest). 0 declines. Validated: 0/2/3/4.
    #[serde(default)]
    pub d062_grain: u32,
    /// E142: up to two exchanges in the owner's chosen order at feeding.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub e142_exchanges: Vec<crate::harvest_conversion_ops::SmugglerExchange>,
    /// D084 飼料ペレット (Feed Pellets): during the feeding phase of each
    /// harvest the owner may convert 1 vegetable into 1 animal of a type
    /// already owned (placed into an existing pasture/stable with room).
    /// None declines.
    #[serde(default)]
    pub d084_animal: Option<Animal>,
    /// A166 草干し (Haydryer): immediately before each harvest (`harvest_start`),
    /// the owner may buy 1 cattle for `max(0, 4 - pastures.len())` food.
    /// `None` declines; `Some(plan)` buys 1 cattle and places/processes it
    /// using `plan`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub a166_cattle_buy: Option<crate::engine::AnimalPlan>,
    /// C105 かご運び (Basket Carrier): at the start of each harvest (`harvest_start`),
    /// the owner may optionally pay `food_cost` food to receive a bundle of
    /// `receive_goods` (1 wood, 1 reed, 1 grain). Once per harvest.
    /// `false` declines, `true` executes the exchange.
    #[serde(default)]
    pub c105_basket_carrier_purchase: bool,
    /// E149 真夜中の柵作り: at the start of the final harvest (round 14 only),
    /// the owner may take up to 2 unbuilt fence materials from each other player
    /// and build them for free, allowing over 15 fences. `false` declines,
    /// `true` executes the effect. Once per game.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub e149_midnight_fence_building: bool,
    /// E153 石の彫刻家 (Stone Sculptor): during the feeding phase of each
    /// harvest the owner may exchange exactly 1 stone for 1 food and 1 bonus
    /// point. `false` declines. The printed effect is a single unit
    /// (「ちょうど石材1」), so the plan carries no amount: at most one such
    /// exchange resolves per harvest, and the exchange is skipped (no partial
    /// payment) when the owner cannot cover the 1 stone.
    #[serde(default)]
    pub e153_stone_exchange: bool,
    /// E039 絵筆 (Paintbrush): during the feeding phase of each harvest the
    /// owner may turn exactly 1 clay into 2 food (`Clay1ForFood2`) or into
    /// 1 bonus point (`Clay1ForBonus1`). `Skip` declines. The printed effect
    /// is a single unit (「ちょうどレンガ1」), so the plan carries one choice:
    /// at most one such exchange resolves per harvest, and the exchange is
    /// skipped (no partial payment) when the owner cannot cover the 1 clay.
    /// Executed by `execute_harvest_feeding_exchanges` through
    /// `threshold_and_cache_ops::apply_e039_paintbrush_harvest`, before the
    /// meal payment so the gained food can feed the family (the E153
    /// feeding-phase reading of the same printed 「各収穫時に」 wording).
    /// Skipped while `Skip` so saves and pending decisions keep
    /// byte-identical JSON and their stamped `integrity_hash` still verifies
    /// (the A061 pattern). Default `Skip`.
    #[serde(default, skip_serializing_if = "is_paintbrush_skip")]
    pub e039_paintbrush: crate::threshold_and_cache_ops::PaintbrushChoice,
    /// C109 シュナップス蒸留者 (Schnapps Distiller): during the feeding
    /// phase of each harvest the owner may cook 1 vegetable into 5 food.
    #[serde(default)]
    pub c109_cook: bool,
    /// D108 石工 (Stone Carver): during the feeding phase of each harvest
    /// the owner may exchange exactly 1 stone for 3 food.
    #[serde(default)]
    pub d108_exchange: bool,
    /// C049 ビール屋台 (Beer Stall): during the feeding phase of each
    /// harvest the owner may convert 1 grain into 5 food for each empty
    /// unfenced stable. Carries how many conversions to perform; the
    /// engine clamps at the actual number of unfenced empty stables
    /// (`cell.stable && Tile::Empty && stable_animal.is_none()`, at most
    /// 4 in the revised edition). 0 declines. Skipped while 0 (the
    /// `is_zero_u32` pattern) so saves and fixtures stamped before this
    /// field existed keep byte-identical JSON.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub c049_buys: u32,
    /// C034 ナピアグラス培養機 (Elephantgrass Plant): immediately after each
    /// harvest the owner may exchange exactly 1 reed for 1 bonus point.
    /// `false` declines. The printed effect is a single unit (「ちょうど葦1」),
    /// so the plan carries no amount: at most one such exchange resolves per
    /// harvest, and the exchange is skipped (no partial payment) when the
    /// owner cannot cover the 1 reed. Executed after the end-of-harvest
    /// dispatch (the printed 「収穫の後すぐに」 window), like the C066
    /// end-of-harvest choice. Default false.
    #[serde(default)]
    pub c034_reed_exchange: bool,
    /// D070 わら肥料 (Straw Manure): before the harvest field phase begins,
    /// optionally pay 1 grain from supply to choose up to 2 distinct fields
    /// currently planted with vegetables and place 1 vegetable on each
    /// (1 field or empty/decline is allowed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub d070_fields: Vec<usize>,
    /// D071 植え替え (Replanting): after harvest field phase, for each `(cell, new_crop)`
    /// where `cell` has 1 crop remaining, discard that 1 crop and sow `new_crop` from supply.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub d071_replants: Vec<(usize, crate::model::Crop)>,
    /// D072 厩舎肥料 (Stable Fertilizer): during harvest field phase, harvest up to
    /// `count_unfenced_stables(farm)` additional crops from these distinct field indices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub d072_extra_harvest_fields: Vec<usize>,
    /// E112 穀物泥棒 (Grain Thief): during the field phase the owner may, per
    /// standing grain field, leave the grain token on that field and take
    /// 1 grain from the general supply instead. Listed by farm cell index
    /// `0..FARM_CELLS`; empty declines. Validated: all indices distinct,
    /// standing grain fields with at least 1 crop, and the player must have
    /// played E112.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub e112_leave_crop_fields: Vec<usize>,
    /// E073 大鎌 (Scythe): during each harvest's field phase the owner may name
    /// exactly ONE planted field by farm cell index `0..FARM_CELLS`; that
    /// field yields ALL of its standing crops instead of the printed single
    /// crop, while every other field harvests normally (the printed
    /// 「各収穫の畑フェイズに、ちょうど1つの畑を選び、そこに植えられた品物全てを
    /// 収穫できる」, data/bga-card-specs/E073.json
    /// `harvest_all_from_one_field`). `None` declines. Validated: the cell must
    /// be planted with at least 1 standing crop, the player must have played
    /// E073, and the same cell may not also be listed in
    /// `e112_leave_crop_fields` (BGA bug #119328: the two per-field harvest
    /// replacements cannot share a field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e073_full_harvest_field: Option<usize>,
    /// B165 獲物調達人 (Game Provider): immediately before each harvest,
    /// discard 1 grain from each of 1, 3, or 4 **distinct** standing grain
    /// fields (listed by farm cell index `0..FARM_CELLS`) to gain 1, 2, or 3
    /// wild boars respectively. Empty declines. Validated: len in {0, 1, 3, 4},
    /// all indices distinct and `< FARM_CELLS`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub b165_grain_fields: Vec<usize>,
    /// A059 じゃがいも畝立て機 (Potato Ridger): at the post-field-phase
    /// window of a harvest that took at least one vegetable, the owner may
    /// exchange exactly 1 vegetable for 6 food while the stock holds exactly
    /// 3 vegetables (at 4+ the printed rule is mandatory and runs without
    /// this flag). Executed by `apply_a059_potato_ridger_after_fields`; the
    /// dispatcher scan stays dormant. Default `false` (= decline).
    /// Skipped while false so saves and fixtures stamped before this field
    /// existed keep byte-identical pending decisions and their stamped
    /// `integrity_hash` still verifies on load (the PR #327 pattern).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub a059_exchange: bool,
    /// E132: optionally convert one grain + vegetable pair before feeding.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub e132_exchange: bool,
    /// E134: store 1 harvested crop this harvest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e134_store_crop: Option<crate::model::Good>,
    /// E134: store 1 newborn animal this harvest (never both with crop).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e134_store_newborn: Option<crate::model::Animal>,
    /// E110 Dentist: deposit one wood from the owner's supply at harvest start.
    /// The deposit is irreversible and frozen before field-phase replans.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub e110_deposit_wood: bool,
    /// E091 畑作り (Plow Builder): when Joinery was used at harvest, the
    /// owner may pay 1 food to plow the chosen legal farm cell.
    /// None declines; the choice settles in feeding, after actual workshop use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e091_plow: Option<usize>,
    /// Generic plan-driven choices for `CardEffect::SpendResource` cards at
    /// harvest triggers (`HarvestStart`, `HarvestFieldPhase`, `HarvestFeeding`):
    /// maps `card_id -> chosen option index`. Omitted entries decline.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spend_choices: BTreeMap<String, usize>,
    /// D113 食料商人 (Food Merchant): during the harvest field phase the owner
    /// may buy 1 vegetable for 3 food for each grain harvested from a field
    /// (2 food for each grain that was the last grain on its field; discounted
    /// slots are applied first). Carries how many vegetables to buy; 0 declines.
    /// Executed in `harvest_fields_for_plans` through
    /// `crate::post_action_purchase_ops::apply_d113_food_merchant_on_grain_harvest`
    /// (no partial purchase: a request above the grain harvested from fields
    /// or above the food on hand is rejected). Frozen with the other field-phase
    /// choices in `continue_harvest_replan` (C070 shape). Skipped while 0
    /// (the `is_zero_u32` pattern above) so saves and pending decisions keep
    /// byte-identical JSON and their stamped `integrity_hash` still verifies.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub d113_vegetables: u32,
    /// E058 昼どきのビール (Lunchtime Beer): at the start of each harvest
    /// (`harvest_start`), the owner may choose to skip that harvest's field
    /// and breeding phases and gain exactly 1 food instead. The feeding phase
    /// is NOT skipped (the printed text names only the field and breeding
    /// phases; the spec note records that feeding still applies), and C063's
    /// field-grain securing is not performed either. `true` accepts the
    /// exclusive skip, `false` declines and the printed field/breeding phases
    /// run normally. Executed by `apply_e058_harvest_choice` in
    /// `field_crop_batch4_ops` at the field phase and by the breeding-phase
    /// loop's E058 guard. Skipped while false so saves and fixtures stamped
    /// before this field existed keep byte-identical pending decisions and
    /// their stamped `integrity_hash` still verifies on load (the PR #327
    /// byte-identical pattern).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub e058_skip_field_and_breeding: bool,
    /// C139 Basketmaker's Wife: during feeding, optionally convert this many
    /// reed into twice as much food. Zero declines; the actual reed on hand
    /// after the other selected exchanges limits the repeated conversion.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub c139_reed_units: u32,
}
impl Default for FeedingPlan {
    fn default() -> Self {
        Self {
            priorities: FeedSource::ALL.to_vec(),
            preserve_pairs_first: true,
            extra_crafting: vec![],
            c066_take_food_instead: false,
            a118_wood_buys: 0,
            c070_cook: 0,
            a061_bake: false,
            c107_bake_bread: false,
            a062_grain: 0,
            c055_convert: None,
            c059_cook: false,
            c063_brew: false,
            d062_grain: 0,
            d084_animal: None,
            a166_cattle_buy: None,
            c105_basket_carrier_purchase: false,
            e149_midnight_fence_building: false,
            e142_exchanges: vec![],
            e153_stone_exchange: false,
            e039_paintbrush: crate::threshold_and_cache_ops::PaintbrushChoice::Skip,
            c109_cook: false,
            d108_exchange: false,
            c049_buys: 0,
            c034_reed_exchange: false,
            d070_fields: vec![],
            d071_replants: vec![],
            d072_extra_harvest_fields: vec![],
            e112_leave_crop_fields: vec![],
            e073_full_harvest_field: None,
            b165_grain_fields: vec![],
            a059_exchange: false,
            e132_exchange: false,
            e134_store_crop: None,
            e134_store_newborn: None,
            e110_deposit_wood: false,
            e091_plow: None,
            spend_choices: BTreeMap::new(),
            d113_vegetables: 0,
            e058_skip_field_and_breeding: false,
            c139_reed_units: 0,
        }
    }
}
impl FeedingPlan {
    pub fn validate(&self) -> Result<()> {
        let distinct: BTreeSet<_> = self.priorities.iter().copied().collect();
        if self.priorities.len() != FeedSource::ALL.len()
            || distinct != FeedSource::ALL.into_iter().collect()
        {
            return Err("feeding order must contain each source once".into());
        }
        let chosen: BTreeSet<_> = self.extra_crafting.iter().copied().collect();
        if chosen.len() != self.extra_crafting.len()
            || self.extra_crafting.iter().any(|card| {
                !matches!(
                    card,
                    Improvement::Joinery | Improvement::Pottery | Improvement::Basketry
                )
            })
        {
            return Err("extra crafting must list each owned workshop at most once".into());
        }
        if self.e091_plow.is_some_and(|cell| cell >= FARM_CELLS) {
            return Err("E091 plow cell out of bounds".into());
        }
        if self.a118_wood_buys > A118_MAX_WOOD_BUYS {
            return Err("a118 wood buys exceed the printed cap of 2".into());
        }
        if self.a062_grain > 3 {
            return Err("a062 grain exchange must be 0..=3".into());
        }
        if self.e142_exchanges.len() > E142_MAX_EXCHANGES as usize {
            return Err("e142 exchanges exceed the printed cap of 2".into());
        }
        if !matches!(self.d062_grain, 0 | 2 | 3 | 4) {
            return Err("d062 grain exchange must be 0, 2, 3 or 4".into());
        }
        if self.c049_buys > 4 {
            return Err("c049 buys exceed the maximum stable count of 4".into());
        }
        if let Some(good) = self.c055_convert {
            if !matches!(good, Good::Wood | Good::Clay | Good::Stone) {
                return Err("c055 conversion must be wood, clay or stone".into());
            }
        }
        if !matches!(self.b165_grain_fields.len(), 0 | 1 | 3 | 4) {
            return Err("b165 grain fields count must be 0, 1, 3 or 4".into());
        }
        let b165_distinct: BTreeSet<usize> = self.b165_grain_fields.iter().copied().collect();
        if b165_distinct.len() != self.b165_grain_fields.len() {
            return Err("b165 grain fields must be distinct".into());
        }
        if self.b165_grain_fields.iter().any(|&idx| idx >= FARM_CELLS) {
            return Err("b165 grain field index out of bounds".into());
        }
        if !self.d070_fields.is_empty() {
            crate::field_crop_batch3_ops::STRAW_FERTILIZER
                .validate_targets(&self.d070_fields, FARM_CELLS)?;
        }
        // D071 植え替え (Replanting): the plan names each replanted field at
        // most once and only inside the farmyard, like every other plan-driven
        // field route. The exactly-one-good condition is checked at execution.
        {
            let cells: BTreeSet<usize> = self.d071_replants.iter().map(|entry| entry.0).collect();
            if cells.len() != self.d071_replants.len()
                || self.d071_replants.iter().any(|entry| entry.0 >= FARM_CELLS)
            {
                return Err("d071 replant fields must be distinct in-range cells".into());
            }
        }
        // E073 大鎌 (Scythe): the plan names exactly one in-range field for the
        // full harvest and never the same field E112 keeps unharvested
        // (BGA bug #119328). Planted-ness and card ownership are execution
        // checks against the live farm.
        if let Some(field) = self.e073_full_harvest_field {
            if field >= FARM_CELLS {
                return Err("e073 full harvest field index out of bounds".into());
            }
            if self.e112_leave_crop_fields.contains(&field) {
                return Err("e073 and e112 cannot name the same field".into());
            }
        }
        if self.e134_store_crop.is_some() && self.e134_store_newborn.is_some() {
            return Err("e134 may store at most one item per harvest".into());
        }
        if let Some(good) = self.e134_store_crop {
            if !matches!(good, Good::Grain | Good::Vegetable) {
                return Err("e134 stored crop must be grain or vegetable".into());
            }
        }
        if let Some(ref cattle_plan) = self.a166_cattle_buy {
            if cattle_plan.animal != Animal::Cattle {
                return Err("a166 cattle buy must place cattle".into());
            }
            let assigned: u32 = cattle_plan.to_pastures.iter().map(|x| x.1).sum::<u32>()
                + cattle_plan.to_stables.len() as u32
                + u32::from(cattle_plan.pet)
                + cattle_plan.cook
                + cattle_plan.discard
                + cattle_plan.to_cards.iter().map(|x| x.quantity).sum::<u32>();
            if assigned != 1 {
                return Err("a166 cattle buy must place exactly 1 cattle".into());
            }
        }
        Ok(())
    }
}

/// A118 樹木庭師 printed exchange cap: 「追加で木材2まで」.
pub const A118_MAX_WOOD_BUYS: u32 = 2;

/// E142 密輸業者 (Smuggler) printed exchange cap: 「最大2つの品物を交換できる」.
pub const E142_MAX_EXCHANGES: u32 = 2;

/// The policy sees only a public observation after field crops are harvested;
/// the engine logs all resulting plans for deterministic action-only replay.
pub trait HarvestDetailPolicy {
    /// Whether an interrupted work action may use the engine's built-in
    /// feeding and breeding details when resumed. Custom policies must
    /// opt out by default rather than have their choices replaced.
    fn permits_default_resume_harvest(&self) -> bool {
        false
    }

    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan;
    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        BreedingPlan::simple(&obs.public.players[obs.player_id])
    }
}
pub struct SimpleHarvestDetails;
impl HarvestDetailPolicy for SimpleHarvestDetails {
    fn permits_default_resume_harvest(&self) -> bool {
        true
    }

    fn plan_feeding(&self, _: &Observation) -> FeedingPlan {
        FeedingPlan::default()
    }
}

/// Saved continuation for an explicitly refreshed C098 harvest. Pre-field
/// decisions and the C063 reservation stay frozen; later choices are submitted
/// against the public board at each new pending decision.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarvestReplanContinuation {
    round: u8,
    feeding: Vec<FeedingPlan>,
    c063_field_cell: Vec<Option<usize>>,
}

impl HarvestReplanContinuation {
    pub(crate) fn e112_leave_crop_fields(&self, player: usize) -> &[usize] {
        self.feeding
            .get(player)
            .map_or(&[], |plan| &plan.e112_leave_crop_fields)
    }

    pub(crate) fn e058_skips_breeding(&self, player: usize) -> bool {
        self.feeding
            .get(player)
            .is_some_and(|plan| plan.e058_skip_field_and_breeding)
    }

    pub(crate) fn set_spend_choice(&mut self, player: usize, card_id: &str, index: usize) {
        if let Some(plan) = self.feeding.get_mut(player) {
            plan.spend_choices.insert(card_id.to_string(), index);
        }
    }
}

/// Find the playable one-exchange field rule on this specific source card.
pub(crate) fn harvest_index_for_round(round: u8) -> Option<usize> {
    match round {
        4 => Some(0),
        7 => Some(1),
        9 => Some(2),
        11 => Some(3),
        13 => Some(4),
        14 => Some(5),
        _ => None,
    }
}

pub(crate) fn breeding_optional_buy_rule(
    set: &crate::cards::CardSet,
    card_id: &str,
) -> Option<([u32; 6], Good, u32)> {
    set.definition(card_id)?
        .effects
        .iter()
        .find_map(|effect| match effect {
            CardEffect::HarvestBreedingOptionalBuy {
                food_costs_by_harvest,
                gain_good,
                gain_amount,
            } => Some((*food_costs_by_harvest, *gain_good, *gain_amount)),
            _ => None,
        })
}

pub(crate) fn field_bonus_exchange_rule<'a>(
    set: &'a crate::cards::CardSet,
    card_id: &str,
) -> Option<&'a crate::bonus_scoring_ops::HarvestBonusExchangeRule> {
    use crate::bonus_scoring_ops::{HarvestBonusPhase, HarvestExchangeCap};
    set.definition(card_id)?
        .effects
        .iter()
        .find_map(|effect| match effect {
            CardEffect::HarvestFieldBonusExchange { rule }
                if rule.card_id == card_id
                    && rule.phase == HarvestBonusPhase::FieldPhase
                    && rule.cap == HarvestExchangeCap::Fixed(1) =>
            {
                Some(rule)
            }
            _ => None,
        })
}

pub(crate) fn final_bonus_exchange_rule<'a>(
    set: &'a crate::cards::CardSet,
    card_id: &str,
) -> Option<&'a crate::bonus_scoring_ops::HarvestBonusExchangeRule> {
    use crate::bonus_scoring_ops::{HarvestBonusPhase, HarvestExchangeCap};
    set.definition(card_id)?
        .effects
        .iter()
        .find_map(|effect| match effect {
            CardEffect::HarvestFinalBonusExchange { rule }
                if rule.card_id == card_id
                    && rule.phase == HarvestBonusPhase::AfterFinalHarvest
                    && (rule.cap == HarvestExchangeCap::UpToFamilySize
                        || (card_id == "E132" && rule.cap == HarvestExchangeCap::Fixed(3))) =>
            {
                Some(rule)
            }
            _ => None,
        })
}

/// Take only native and extra building resources; preserve food, crops,
/// livestock and any unmapped counters. Validate totals before removing anything.
fn collect_final_harvest_building_resources(
    public: &mut crate::model::PublicState,
    players: usize,
    owner: usize,
) -> Result<()> {
    use crate::accum_space_ops::is_building_resource;
    let native = |space: Space| {
        space
            .accumulation_for(players)
            .map(|(good, _)| good)
            .filter(|&good| is_building_resource(good))
    };
    let mut paid = public.players[owner].supply.clone();
    let mut collect = |good, count| -> Result<()> {
        let total = paid
            .get(good)
            .checked_add(count)
            .ok_or("final harvest building resource overflow")?;
        paid.set(good, total);
        Ok(())
    };
    for (&space, &count) in &public.accumulations {
        if let Some(good) = native(space) {
            collect(good, count)?;
        }
    }
    for goods in public.space_extra_goods.values() {
        for (&good, &count) in goods {
            if is_building_resource(good) {
                collect(good, count)?;
            }
        }
    }

    public
        .accumulations
        .retain(|space, _| native(*space).is_none());
    public.space_extra_goods.retain(|_, goods| {
        goods.retain(|&good, _| !is_building_resource(good));
        !goods.is_empty()
    });
    public.players[owner].supply = paid;
    Ok(())
}

/// Yield one player's crops for an immediate (non-harvest) field phase:
/// take 1 good from each planted field tile, then collect field stones and
/// harvest card fields. This is the crop-yield half of the per-player body
/// of [`Game::harvest_fields`], shared by the production play path
/// (C072 収穫祭計画, via `card_events::dispatch_play`'s dedicated scan,
/// which runs the harvest-field dispatcher first) and by the legacy
/// single-player projections (which have no dispatcher or card stacks).
///
/// Scope contract (Issue #2199): an immediate field phase runs exactly the
/// field phase — harvest-field card effects are dispatched by the caller
/// BEFORE this yield, crops/stones/card fields yield here — but it is not
/// a harvest: no feeding or breeding phase, no harvest-start or
/// post-field plan steps (B165/D070/D071/D072 stay harvest-only), no
/// C108 next-harvest skip (that skip arms for the next real harvest), and
/// no D032 final-harvest snapshot (taken by the real final harvest, which
/// still sees whatever crops remain).
///
/// `card_stacks` carries the D126 畑の耕作者 top-token take when the
/// caller has the public registry (production play path); the legacy
/// projections pass `None` and skip that take.
pub(crate) fn yield_field_phase_for_player(
    player: &mut Player,
    seat: usize,
    card_set: &CardSet,
    mut card_stacks: Option<&mut crate::card_stack::CardStackRegistry>,
) -> Result<(u32, u32)> {
    let mut grain = 0;
    let mut stack_grain = 0;
    for (index, cell) in player.farm.iter_mut().enumerate() {
        if let Tile::Field {
            crop: Some(kind),
            remaining,
        } = &mut cell.tile
        {
            if *remaining > 0 {
                let good = if *kind == Crop::Grain {
                    Good::Grain
                } else {
                    Good::Vegetable
                };
                player.supply.gain(good, 1);
                grain += u32::from(good == Good::Grain);
                // D126 畑の耕作者 (Field Cultivator): the same inline hook
                // `harvest_fields` applies per yielded field tile.
                if player.played_cards.iter().any(|c| c == "D126") && card_set.enabled() {
                    if let Some(stacks) = card_stacks.as_deref_mut() {
                        let key_taken =
                            get_stack_mut(stacks, seat, "D126").and_then(|stack| stack.pop().ok());
                        if let Some(CardStackToken::Good(good)) = key_taken {
                            player.supply.gain(good, 1);
                            stack_grain += u32::from(good == Good::Grain);
                        }
                        let exhausted = get_stack_mut(stacks, seat, "D126")
                            .is_some_and(|stack| stack.is_empty());
                        if exhausted {
                            remove_stack(stacks, seat, "D126");
                        }
                    }
                }
                *remaining -= 1;
                if *remaining == 0 {
                    cell.tile = player.under_crop_overlay.after_last_crop(index);
                }
            }
        }
    }
    // C006 石取り作業 / Stone Clearing: stones standing on fields are
    // collected at the field phase (same single source of truth as
    // `harvest_fields`).
    crate::cards::harvest_field_stones(card_set, player)?;
    let card_field_events = crate::card_field::harvest_card_fields(player);
    // E072 アーティチョーク畑: same inline hook as `harvest_fields`.
    if card_set.enabled()
        && player.played_cards.iter().any(|id| id == "E072")
        && card_field_events
            .iter()
            .any(|event| event.card_id == "E072" && event.amount > 0)
    {
        player.supply.gain(Good::Food, 1);
    }
    // E068 サクランボ果樹園: same inline hook as `harvest_fields`.
    if card_set.enabled() && player.played_cards.iter().any(|id| id == "E068") {
        let last_wood_harvests = card_field_events
            .iter()
            .filter(|event| {
                event.card_id == "E068"
                    && event.crop == crate::card_field::CardFieldCrop::Wood
                    && event.removed_last_good
            })
            .count() as u32;
        if last_wood_harvests > 0 {
            player.supply.gain(Good::Vegetable, last_wood_harvests);
        }
    }
    grain += card_field_events
        .iter()
        .filter(|event| event.good == Good::Grain)
        .map(|event| event.amount)
        .sum::<u32>();
    Ok((grain, stack_grain))
}

impl Game {
    /// Execute `before_harvest` plan-driven card effects (B165 獲物調達人 /
    /// Game Provider) immediately before the harvest field phase.
    ///
    /// Runs atomically per player: validates plan shape, B165 ownership, and
    /// that every listed farm cell holds a standing grain stack (`Crop::Grain`,
    /// `remaining >= 1`) before mutating any field or placing boars (via the
    /// shared `field_crop_batch2_ops::apply_b165_game_catcher` helper).
    pub(crate) fn apply_before_harvest_plans(&mut self, feeding: &[FeedingPlan]) -> Result<()> {
        for (id, plan) in feeding.iter().enumerate() {
            if plan.b165_grain_fields.is_empty() {
                continue;
            }
            plan.validate()?;
            let Some(p) = self.public.players.get_mut(id) else {
                return Err("b165 grain discard player index out of bounds".into());
            };
            let owns_b165 = p.played_cards.iter().any(|c| c == "B165");
            if !owns_b165 {
                return Err("b165 grain discard requires the printed card B165".into());
            }
            let boars_gained = crate::field_crop_batch2_ops::apply_b165_game_catcher(
                &mut p.farm,
                &plan.b165_grain_fields,
            )?;
            let animal_plan = crate::card_events::auto_animal_plan(p, Animal::Boar, boars_gained);
            crate::engine::place_animals(
                p,
                &animal_plan,
                boars_gained,
                &self.card_set.definitions,
            )?;
            if self.card_set.enabled() {
                crate::card_events::award_animal_acquisition_bonuses(&self.card_set, p)?;
            }
        }
        Ok(())
    }

    /// C024 小麦畑のベッド (Bed in the Grain Field): at the start of the
    /// next harvest, consume the flag armed when C024 was played and grow
    /// the family by one newborn — but only when the house has space for
    /// a newborn (`can_grow_family_with_room`). The flag is consumed
    /// regardless (no room for the newborn, a C108-skipped harvest, or a
    /// definition that no longer carries the effect), so the effect never
    /// defers to a later harvest. A C108-armed owner skips this harvest
    /// entirely, so no growth is judged for them (C108's own consumption
    /// at the end of `run_harvest_from_stage` is unchanged).
    ///
    /// Runs at the top of `harvest_fields`, before the field phase, so
    /// the newborn counts toward this harvest's feeding phase. Previews
    /// run on clones, so consumption there never touches the live game;
    /// the live run consumes exactly once (the FieldPhase window pause in
    /// `run_harvest_from_stage` returns before `harvest_fields` is
    /// reached, and a replan resumes after the field phase).
    pub(crate) fn apply_c024_next_harvest_growth(&mut self) -> Result<()> {
        let round = self.public.round;
        let definition_carries_effect = self.card_set.definition("C024").is_some_and(|card| {
            card.effects
                .contains(&CardEffect::NextHarvestFamilyGrowthWithRoom)
        });
        // D085's live residence slot needs the game's definitions and
        // selection mode, so read each seat's slots before the mutable
        // player loop (the same slots `Game::can_grow_family_with_room`
        // adds on the action-space path).
        let d085_slots: Vec<usize> = self
            .public
            .players
            .iter()
            .map(|player| self.d085_residence_slots(player))
            .collect();
        let mut grown = Vec::new();
        for (seat, player) in self.public.players.iter_mut().enumerate() {
            if !player.c024_next_harvest_family_growth {
                continue;
            }
            player.c024_next_harvest_family_growth = false;
            if player.c108_next_harvest_skip.armed || !definition_carries_effect {
                continue;
            }
            if !player.played_cards.iter().any(|id| id == "C024") {
                continue;
            }
            // The same gate as `Game::can_grow_family_with_room`, with the
            // pre-read D085 slots added to the persistent capacity.
            if player.family >= 5
                || crate::persistent_effects::is_action_prohibited(
                    player,
                    crate::persistent_effects::ActionProhibitionKind::ForbidFamilyGrowth,
                )
                || crate::persistent_effects::effective_housing_capacity(player, round)
                    + d085_slots[seat]
                    <= usize::from(player.family)
            {
                continue;
            }
            let before = player.family;
            player.family += 1;
            player.newborns += 1;
            grown.push((seat, before));
        }
        for (seat, before) in grown {
            crate::card_events::settle_family_growth(self, seat, before)?;
        }
        Ok(())
    }

    /// Project the existing A059 after-field transfer using the same standing
    /// vegetable receipt predicate as native harvest, before feeding. The
    /// ordinary field-phase helper remains unchanged for actual harvest and
    /// previews without an explicit feeding choice.
    pub(crate) fn harvest_fields_for_preview_with_plan(
        &mut self,
        plans: &[FeedingPlan],
    ) -> Result<()> {
        let has_a059 = self.card_set.enabled()
            && self
                .public
                .players
                .iter()
                .any(|player| player.played_cards.iter().any(|id| id == "A059"));
        let vegetable_receipts: Vec<_> = if has_a059 {
            self.public
                .players
                .iter()
                .map(crate::cards::vegetable_yield)
                .collect()
        } else {
            Vec::new()
        };
        if !has_a059 {
            return self.harvest_fields_with_plan(plans);
        }
        let receipts = self.harvest_fields_with_plan_receipts(plans)?;
        apply_a059_potato_ridger_after_fields(
            &mut self.public.players,
            &vegetable_receipts,
            plans,
            &self.card_set.definitions,
        )?;
        self.store_e134_crop_receipts(plans, &receipts)
    }

    /// Pre-field payments must see the same supply and standing crops in
    /// committed play, replay, and any preview with an explicit feeding plan.
    pub(crate) fn harvest_fields_with_plan(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        let receipts = self.harvest_fields_with_plan_receipts(plans)?;
        self.store_e134_crop_receipts(plans, &receipts)
    }

    fn harvest_fields_with_plan_receipts(
        &mut self,
        plans: &[FeedingPlan],
    ) -> Result<Vec<BTreeMap<Good, u32>>> {
        use crate::field_crop_batch3_ops::{apply_d070_straw_fertilizer, STRAW_FERTILIZER};

        if plans.len() != self.public.players.len() {
            return Err("feeding plan count mismatch".into());
        }
        for (player, plan) in self.public.players.iter().zip(plans) {
            if plan.e134_store_crop.is_some()
                && (player.c108_next_harvest_skip.armed
                    || plan.e058_skip_field_and_breeding
                    || !player.played_cards.iter().any(|id| id == "E134")
                    || self.card_set.definition("E134").is_none())
            {
                return Err("E134 requires an actual owner field phase".into());
            }
        }
        // E073 大鎌 (Scythe): the one field named for the full harvest is
        // checked up front against the live farm (the E112 shape) so a
        // rejected plan cannot leave a half-harvested board behind. A harvest
        // skipped by C108 無精者 (Lazybones) is not a field phase, so the
        // choice is simply not offered there; the field E112 keeps unharvested
        // may not be the one 大鎌 harvests in full (BGA bug #119328).
        for (player, plan) in self.public.players.iter().zip(plans) {
            let Some(field) = plan.e073_full_harvest_field else {
                continue;
            };
            if player.c108_next_harvest_skip.armed {
                continue;
            }
            if !player.played_cards.iter().any(|id| id == "E073")
                || self.card_set.definition("E073").is_none()
            {
                return Err("E073 full-field harvest requires a played E073".into());
            }
            if !e073_planted_fields(player).contains(&field) {
                return Err("E073 requires one standing planted field".into());
            }
            if plan.e112_leave_crop_fields.contains(&field) {
                return Err("E073 and E112 cannot share the chosen field".into());
            }
        }
        // E112 穀物泥棒 (Grain Thief): the per-field retention choices are
        // validated up front so a rejected plan cannot partially mutate the
        // farm before the field phase runs.
        for (player, plan) in self.public.players.iter().zip(plans) {
            let fields = &plan.e112_leave_crop_fields;
            if fields.is_empty() || player.c108_next_harvest_skip.armed {
                continue;
            }
            if !player.played_cards.iter().any(|id| id == "E112")
                || self.card_set.definition("E112").is_none()
            {
                return Err("grain retention requires a played E112".into());
            }
            if plan.d071_replants.iter().any(|(cell, _)| {
                fields.contains(cell) && !plan.d072_extra_harvest_fields.contains(cell)
            }) {
                return Err("D071 requires an actual harvest from the selected field".into());
            }
            let eligible = e112_standing_grain_fields(player);
            let mut seen = BTreeSet::new();
            for &index in fields {
                if !seen.insert(index) || !eligible.contains(&index) {
                    return Err("E112 requires distinct standing grain fields".into());
                }
            }
        }
        // D113 食料商人 (Food Merchant): vegetable purchases require a played
        // D113, checked up front like E112 so a rejected plan cannot mutate
        // any farm before the field phase runs.
        for (player, plan) in self.public.players.iter().zip(plans) {
            if plan.d113_vegetables > 0
                && (!player.played_cards.iter().any(|id| id == "D113")
                    || self.card_set.definition("D113").is_none())
            {
                return Err("d113 vegetable buys require a played D113".into());
            }
        }
        for (player, plan) in self.public.players.iter_mut().zip(plans) {
            if player.c108_next_harvest_skip.armed
                || plan.e058_skip_field_and_breeding
                || plan.d070_fields.is_empty()
            {
                continue;
            }
            if !player.played_cards.iter().any(|id| id == "D070")
                || !self.card_set.definition("D070").is_some_and(|card| {
                    card.effects
                        .contains(&CardEffect::HarvestFieldOptionalAddCrop {
                            rule: STRAW_FERTILIZER,
                        })
                })
            {
                return Err("straw fertilizer requires a played D070".into());
            }
            apply_d070_straw_fertilizer(&mut player.farm, &mut player.supply, &plan.d070_fields)?;
        }
        let mut receipts = self.harvest_fields_for_plans(plans)?;
        for (seat, plan) in plans.iter().enumerate() {
            let player = &mut self.public.players[seat];
            if player.c108_next_harvest_skip.armed || plan.e058_skip_field_and_breeding {
                continue;
            }
            if !plan.d072_extra_harvest_fields.is_empty() {
                if !player.played_cards.iter().any(|id| id == "D072")
                    || !self.card_set.definition("D072").is_some_and(|card| {
                        card.effects
                            .contains(&crate::cards::CardEffect::StableFertilizerExtraHarvest)
                    })
                {
                    return Err("D072 extra harvest requires D072 Stable Fertilizer".into());
                }
                let crops = crate::field_crop_batch3_ops::apply_d072_stable_fertilizer(
                    &mut player.farm,
                    &mut player.supply,
                    &plan.d072_extra_harvest_fields,
                    crate::field_crop_batch3_ops::D072TargetPolicy::DistinctFieldsOnly,
                )?;
                for crop in &crops {
                    let good = if *crop == Crop::Grain {
                        Good::Grain
                    } else {
                        Good::Vegetable
                    };
                    *receipts[seat].entry(good).or_default() += 1;
                }
                let grain = crops.iter().filter(|crop| **crop == Crop::Grain).count() as u32;
                crate::card_events::settle_game_grain_receipt(
                    self,
                    seat,
                    grain,
                    crate::trigger_phase::GainSource::HarvestField,
                )?;
            }
            if !plan.d071_replants.is_empty() {
                let player = &mut self.public.players[seat];
                if !player.played_cards.iter().any(|id| id == "D071")
                    || !self.card_set.definition("D071").is_some_and(|card| {
                        card.effects
                            .contains(&crate::cards::CardEffect::ReplantLastCropAfterHarvest)
                    })
                {
                    return Err("D071 replanting requires D071 Replanting".into());
                }
                for &(cell_index, new_crop) in &plan.d071_replants {
                    crate::field_crop_batch3_ops::apply_d071_replanting(
                        &mut player.farm,
                        &mut player.supply,
                        cell_index,
                        new_crop,
                        true,
                        crate::field_crop_batch3_ops::D071ReplantPolicy::AfterFieldHarvestOnly,
                    )?;
                }
            }
        }
        Ok(receipts)
    }

    /// Validate the actual field receipts before moving any of these items.
    /// Stock alone is never proof of a harvest.
    fn store_e134_crop_receipts(
        &mut self,
        plans: &[FeedingPlan],
        receipts: &[BTreeMap<Good, u32>],
    ) -> Result<()> {
        for (seat, plan) in plans.iter().enumerate() {
            let Some(good) = plan.e134_store_crop else {
                continue;
            };
            let player = &self.public.players[seat];
            if !matches!(good, Good::Grain | Good::Vegetable)
                || player.c108_next_harvest_skip.armed
                || !player.played_cards.iter().any(|id| id == "E134")
                || self.card_set.definition("E134").is_none()
                || receipts
                    .get(seat)
                    .and_then(|receipt| receipt.get(&good))
                    .copied()
                    .unwrap_or(0)
                    == 0
                || player.supply.get(good) == 0
            {
                return Err(
                    "E134 requires an available crop actually harvested this field phase".into(),
                );
            }
        }
        for (seat, plan) in plans.iter().enumerate() {
            if let Some(good) = plan.e134_store_crop {
                self.public.players[seat].supply.pay(good, 1)?;
                self.public
                    .card_storage_mut(seat, "E134")
                    .push_stack(crate::card_storage::CardStorageItem::Good(good));
            }
        }
        Ok(())
    }

    /// Only an internal preview copy is used to query policies at the
    /// beginning of the harvest. The real field phase happens in harvest().
    pub(crate) fn harvest_fields(&mut self) -> Result<()> {
        self.harvest_fields_for_plans(&[]).map(|_| ())
    }

    fn apply_e110_harvest_deposits(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        for (seat, plan) in plans.iter().enumerate() {
            if !plan.e110_deposit_wood {
                continue;
            }
            let owner = self
                .public
                .players
                .get_mut(seat)
                .ok_or("E110 invalid owner")?;
            if owner.c108_next_harvest_skip.armed
                || !owner.played_cards.iter().any(|id| id == "E110")
                || !self.card_set.definition("E110").is_some_and(|card| {
                    card.effects.contains(&CardEffect::AfterHarvestPlaceOnCard {
                        good: Good::Wood,
                        amount: 1,
                        optional: true,
                    })
                })
            {
                return Err("E110 wood deposit requires a real owner harvest".into());
            }
            let bank = self
                .public
                .card_accumulations
                .entry(seat)
                .or_default()
                .entry("E110".to_owned())
                .or_default();
            let next = bank
                .get(&Good::Wood)
                .copied()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("E110 wood reserve overflow")?;
            owner.supply.pay(Good::Wood, 1)?;
            bank.insert(Good::Wood, next);
        }
        Ok(())
    }

    fn apply_e110_feeding_income(&mut self) -> Result<()> {
        if !self.card_set.definition("E110").is_some_and(|card| {
            card.effects
                .contains(&CardEffect::FeedingPhaseGainPerCardCounter {
                    from: Good::Wood,
                    to: Good::Food,
                })
        }) {
            return Ok(());
        }
        for (seat, owner) in self.public.players.iter_mut().enumerate() {
            if owner.c108_next_harvest_skip.armed
                || !owner.played_cards.iter().any(|id| id == "E110")
            {
                continue;
            }
            let wood = self
                .public
                .card_accumulations
                .get(&seat)
                .and_then(|cards| cards.get("E110"))
                .and_then(|goods| goods.get(&Good::Wood))
                .copied()
                .unwrap_or(0);
            owner.supply.food = owner
                .supply
                .food
                .checked_add(wood)
                .ok_or("E110 feeding income overflow")?;
        }
        Ok(())
    }

    /// Field phase threaded with the submitted feeding plans: E112 穀物泥棒
    /// (Grain Thief) retention choices are per player, so plans are indexed by
    /// seat. Callers without a plan pass `&[]`, which keeps the default
    /// harvest unchanged.
    fn harvest_fields_for_plans(
        &mut self,
        plans: &[FeedingPlan],
    ) -> Result<Vec<BTreeMap<Good, u32>>> {
        self.apply_e110_harvest_deposits(plans)?;
        let track_crop_receipts = plans.iter().any(|plan| plan.e134_store_crop.is_some());
        let mut crop_receipts = vec![BTreeMap::<Good, u32>::new(); self.public.players.len()];
        // Cardless games have no harvest effects at all, so skip the dispatch
        // entirely: this is the hot path for the cardless baseline.
        let carded = self.card_set.enabled();
        // The field phase is one effect chain across all players, so the budget
        // is reset once here rather than per player.
        if carded {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        }
        // C024 小麦畑のベッド: harvest-start family growth runs before the
        // field phase (and before the per-player C108 skip below), so a
        // newborn born here eats in this harvest's feeding phase. Cardless
        // games keep the fast path untouched.
        if carded {
            self.apply_c024_next_harvest_growth()?;
        }
        // Capture the D032 snapshot (goods standing in fields) at the start of
        // the final-harvest field phase, BEFORE any field's `remaining` is
        // decremented. The spec counts goods that stood before the final
        // harvest, not what remains after each field yields one good.
        if self.public.round == 14 {
            for player in &mut self.public.players {
                let goods: u32 = player
                    .farm
                    .iter()
                    .map(|cell| match cell.tile {
                        Tile::Field {
                            crop: Some(_),
                            remaining,
                        } => remaining as u32,
                        _ => 0,
                    })
                    .sum();
                player.field_goods_before_final_harvest =
                    Some(goods + player.total_card_field_goods());
            }
        }
        for p in 0..self.public.players.len() {
            if self.public.players[p].c108_next_harvest_skip.armed {
                continue;
            }
            // E058 昼どきのビール (Lunchtime Beer): the owner chose to skip
            // this harvest's field phase (and breeding phase, handled below)
            // and gain exactly 1 food instead. The feeding phase still runs
            // (the printed text names only the field and breeding phases).
            // Validate the card is played before granting, like the E073
            // up-front check, so a tampered plan cannot grant free food.
            if plans
                .get(p)
                .is_some_and(|plan| plan.e058_skip_field_and_breeding)
            {
                if !self.card_set.enabled()
                    || !self.public.players[p]
                        .played_cards
                        .iter()
                        .any(|id| id == "E058")
                    || self.card_set.definition("E058").is_none()
                {
                    return Err("E058 skip requires a played E058".into());
                }
                crate::field_crop_batch4_ops::apply_e058_harvest_choice(
                    crate::field_crop_batch4_ops::E058HarvestChoice::SkipFieldAndBreedingForFood,
                    &mut self.public.players[p].supply,
                );
                continue;
            }
            // Route the harvest trigger through the dispatcher so the event
            // budget and per-card use limits apply.
            if carded {
                crate::card_events::dispatch_harvest_field_with_board_spaces(
                    &self.card_set,
                    p,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.card_accumulations,
                    &mut self.public.improvement_market,
                    &mut self.delayed_well,
                    self.public.round,
                    &self.public.used,
                    &mut self.public.accumulations,
                    &mut self.public.space_extra_goods,
                    &mut self.event_budget,
                    &mut self.public.card_uses,
                    &self.card_use_limits,
                    &mut self.pending,
                )?;
            }
            let seat = p;
            let p = &mut self.public.players[p];
            let mut harvested_grain = 0;
            let mut d126_grain_receipts = 0;
            let mut d113_field_grain: u32 = 0;
            let mut d113_last_grain: u32 = 0;
            let retained = plans
                .get(seat)
                .map_or(&[][..], |plan| plan.e112_leave_crop_fields.as_slice());
            // E073 大鎌 (Scythe): the single field named for this field phase's
            // full harvest, if the owner accepted the offer.
            let seat_plan = plans.get(seat);
            let full_harvest_field = seat_plan.and_then(|plan| plan.e073_full_harvest_field);
            for (index, cell) in p.farm.iter_mut().enumerate() {
                if let Tile::Field {
                    crop: Some(kind),
                    remaining,
                } = &mut cell.tile
                {
                    if *remaining > 0 {
                        // E112 穀物泥棒 (Grain Thief): the owner may leave the
                        // grain token on this field and take 1 grain from the
                        // general supply instead (data/bga-card-specs/E112.json,
                        // per-field granularity via BGA bug #100442). This
                        // REPLACES the field's normal harvest, so the check
                        // must run BEFORE any harvest grant: the field's own
                        // grain is never taken (it stays planted for later
                        // harvests) and nothing is harvested from the tile,
                        // hence per-harvest field effects — D126 畑の耕作者
                        // taking its top stack good — do not trigger for a
                        // retained field.
                        if *kind == Crop::Grain && retained.contains(&index) {
                            p.supply.gain(Good::Grain, 1);
                            harvested_grain += 1;
                            continue;
                        }
                        // E073 大鎌 (Scythe): the one field chosen for this
                        // field phase yields ALL of its standing crops instead
                        // of the printed single crop
                        // (data/bga-card-specs/E073.json,
                        // `harvest_all_from_one_field`). Every other field
                        // keeps the normal field phase, and the chosen tile is
                        // still harvested exactly once, so the per-harvest D126
                        // hook below fires once for it as well.
                        let take = if full_harvest_field == Some(index) {
                            *remaining
                        } else {
                            1
                        };
                        let good = if *kind == Crop::Grain {
                            Good::Grain
                        } else {
                            Good::Vegetable
                        };
                        let taken = u32::from(take);
                        p.supply.gain(good, taken);
                        if track_crop_receipts {
                            *crop_receipts[seat].entry(good).or_default() += taken;
                        }
                        harvested_grain += u32::from(good == Good::Grain) * taken;
                        // D113 食料商人 counts grain taken off this field tile
                        // (not E112 supply grain, which `continue`d above).
                        // `take` honours E073's full harvest, so a scythe field
                        // contributes every grain it gave up; `*remaining` is
                        // still pre-decrement here, so `take == *remaining`
                        // means this harvest empties the tile of grain.
                        if good == Good::Grain {
                            d113_field_grain += taken;
                            if take == *remaining {
                                d113_last_grain += 1;
                            }
                        }
                        // D126 畑の耕作者 (Field Cultivator): each time the
                        // owner harvests from a field tile, take the top good
                        // stacked on this card (LIFO: the last good pushed is
                        // taken first). A fully consumed stack is removed from
                        // the registry — an empty entry has no legitimate
                        // history and the state validator rejects it — so the
                        // take simply grants nothing once the stack runs out.
                        if p.played_cards.iter().any(|c| c == "D126") && self.card_set.enabled() {
                            let key_taken =
                                get_stack_mut(&mut self.public.card_stacks, seat, "D126")
                                    .and_then(|stack| stack.pop().ok());
                            if let Some(CardStackToken::Good(good)) = key_taken {
                                p.supply.gain(good, 1);
                                d126_grain_receipts += u32::from(good == Good::Grain);
                            }
                            let exhausted =
                                get_stack_mut(&mut self.public.card_stacks, seat, "D126")
                                    .is_some_and(|stack| stack.is_empty());
                            if exhausted {
                                remove_stack(&mut self.public.card_stacks, seat, "D126");
                            }
                        }
                        *remaining -= take;
                        if *remaining == 0 {
                            cell.tile = p.under_crop_overlay.after_last_crop(index);
                        }
                    }
                }
            }
            // C006 石取り作業 / Stone Clearing (BGA spec
            // `harvest_at: "next_field_phase"`): stones placed on fields are
            // collected by the owner at the field phase and the per-field
            // counter is reset. Single source of truth shared with the legacy
            // `cards::harvest_field_rewards` via
            // [`crate::cards::harvest_field_stones`].
            crate::cards::harvest_field_stones(&self.card_set, p)?;
            let card_field_events = crate::card_field::harvest_card_fields(p);
            if track_crop_receipts {
                for event in &card_field_events {
                    if matches!(event.good, Good::Grain | Good::Vegetable) {
                        *crop_receipts[seat].entry(event.good).or_default() += event.amount;
                    }
                }
            }
            // E072 アーティチョーク畑 (Artichoke Field): the played card itself
            // is a field; harvesting at least 1 good FROM THIS CARD during this
            // field phase grants exactly 1 food, flat regardless of how many
            // goods were harvested (spec `data/bga-card-specs/E072.json`,
            // `harvested_this_card_at_least` n=1 -> gain food 1, 「品物1以上…
            // 食料1」). The grant follows the card-field harvest inside the same
            // field phase, like the D126 inline hook above; harvesting from any
            // OTHER card field grants nothing.
            if self.card_set.enabled()
                && p.played_cards.iter().any(|id| id == "E072")
                && card_field_events
                    .iter()
                    .any(|event| event.card_id == "E072" && event.amount > 0)
            {
                p.supply.gain(Good::Food, 1);
            }
            // E068 サクランボ果樹園 (Cherry Orchard): the played card itself
            // is a wood-only field sown & harvested like grain, and each
            // time the last wood is harvested FROM THIS CARD during the
            // field phase the owner gains 1 vegetable (spec
            // `data/bga-card-specs/E068.json`, `harvested_last_wood` ->
            // gain vegetable 1, 「最後の木を収穫するたびに、野菜1を得る」).
            // The harvested good itself stays wood; only the stack sizes
            // follow grain. Harvesting the last wood from any OTHER card
            // field, and non-harvest removals from this card, grant nothing.
            if self.card_set.enabled() && p.played_cards.iter().any(|id| id == "E068") {
                let last_wood_harvests = card_field_events
                    .iter()
                    .filter(|event| {
                        event.card_id == "E068"
                            && event.crop == crate::card_field::CardFieldCrop::Wood
                            && event.removed_last_good
                    })
                    .count() as u32;
                if last_wood_harvests > 0 {
                    p.supply.gain(Good::Vegetable, last_wood_harvests);
                }
            }
            // C070 レタス畑 (Lettuce Patch): each vegetable harvested from
            // THIS card field during this field phase may immediately be
            // turned into 4 food, one at a time, at the owner's choice (spec
            // `data/bga-card-specs/C070.json`, `harvested_this_card_at_least`
            // n=1, 「このカードから収穫した野菜を、すぐに食料4に変換してもよ
            // い」). Plan-driven like the A118 exchange; the count is clamped
            // to the vegetables actually harvested from the card this phase
            // (and to the supply), so a stale or tampered plan can never
            // convert more than was harvested. Harvesting from any OTHER card
            // field grants nothing; declining (plan 0) keeps the vegetables.
            if self.card_set.enabled() {
                let harvested_from_c070: u32 = card_field_events
                    .iter()
                    .filter(|event| {
                        event.card_id == "C070"
                            && event.crop == crate::card_field::CardFieldCrop::Vegetable
                            && event.amount > 0
                    })
                    .map(|event| event.amount)
                    .sum();
                let wanted = plans.get(seat).map_or(0, |plan| plan.c070_cook);
                if wanted > 0
                    && !(p.played_cards.iter().any(|id| id == "C070")
                        && self.card_set.definition("C070").is_some())
                {
                    return Err("c070 conversion requires a played C070".into());
                }
                let conversions = wanted.min(harvested_from_c070).min(p.supply.vegetable);
                if track_crop_receipts {
                    let receipt = crop_receipts[seat].entry(Good::Vegetable).or_default();
                    *receipt = receipt.saturating_sub(conversions);
                }
                for _ in 0..conversions {
                    p.supply.pay(Good::Vegetable, 1)?;
                    p.supply.gain(Good::Food, 4);
                }
            }
            // D113 食料商人 (Food Merchant): each grain harvested from a field
            // this field phase allows the owner to buy 1 vegetable for 3 food,
            // or 2 food when that grain was the field's last grain. Plan-driven
            // via `FeedingPlan::d113_vegetables` (`FeedingPlan` is prepared
            // before the field phase, like C070 above); 0 declines. `Field`
            // covers both farm field tiles and card fields (cf.
            // `Player::fields_with_last_crop`), while E112 retention (grain from
            // general supply, token kept on the field), D126 stack tokens, and
            // card dispatch bonuses are not grain harvested from a field.
            // Runs after C070's optional food conversion above so the owner can
            // apply field-phase gains and before feeding spends food.
            if self.card_set.enabled() {
                let wanted = plans.get(seat).map_or(0, |plan| plan.d113_vegetables);
                if wanted > 0 {
                    if !p.played_cards.iter().any(|id| id == "D113")
                        || self.card_set.definition("D113").is_none()
                    {
                        return Err("d113 vegetable buys require a played D113".into());
                    }
                    let mut grain_from_fields = d113_field_grain;
                    let mut last_grain_from_fields = d113_last_grain;
                    for event in &card_field_events {
                        if event.good == Good::Grain {
                            grain_from_fields += event.amount;
                            if event.removed_last_good {
                                last_grain_from_fields += event.amount;
                            }
                        }
                    }
                    crate::post_action_purchase_ops::apply_d113_food_merchant_on_grain_harvest(
                        grain_from_fields,
                        last_grain_from_fields,
                        wanted,
                        &mut p.supply,
                    )?;
                }
            }
            harvested_grain += card_field_events
                .iter()
                .filter(|event| event.good == Good::Grain)
                .map(|event| event.amount)
                .sum::<u32>();
            let before_family = p.family;
            crate::card_events::settle_grain_receipt(
                p,
                &mut self.public.card_accumulations,
                &mut self.public.card_uses_game,
                self.public.round,
                harvested_grain,
                crate::trigger_phase::GainSource::HarvestField,
            )?;
            // A D126 token is a separate card reward, not the field's crop.
            for _ in 0..d126_grain_receipts {
                crate::card_events::settle_grain_receipt(
                    p,
                    &mut self.public.card_accumulations,
                    &mut self.public.card_uses_game,
                    self.public.round,
                    1,
                    crate::trigger_phase::GainSource::CardEffect,
                )?;
            }
            crate::card_events::settle_family_growth(self, seat, before_family)?;
        }
        Ok(crop_receipts)
    }
    /// Apply the canonical feeding phase after the field is settled.
    fn finish_harvest_feeding(
        &mut self,
        feeding: &[FeedingPlan],
        c063_field_cell: &[Option<usize>],
    ) -> Result<()> {
        self.apply_e110_feeding_income()?;
        // A061 箕 (Winnowing Fan): the printed window is after the field
        // phase of each harvest (「各収穫の畑フェイズの後に」), so the
        // plan-driven single-grain bake runs in this pre-feeding pass —
        // before the feeding-phase exchanges and the meal payment — exactly
        // once per harvest on every path that reaches the feeding phase (a
        // fresh run and a post-pause replan alike both call this function).
        apply_a061_winnowing_fan(&mut self.public.players, feeding, &self.card_set)?;
        apply_c107_baker(&mut self.public.players, feeding, &self.card_set)?;
        execute_harvest_feeding_exchanges(
            &mut self.public.players,
            feeding,
            c063_field_cell,
            &self.card_set.definitions,
        )?;
        // Reusable harvest-feeding `SpendResource` cards, executed before
        // feeding so converted food can feed the family.
        if self.card_set.enabled() {
            execute_harvest_spend_resources(
                self,
                feeding,
                crate::cards::SpendResourceTrigger::HarvestFeeding,
            )?;
        }
        self.apply_e142_feeding_choices(feeding)?;
        self.apply_e132_feeding_choices(feeding)?;
        apply_c139_feeding_conversions(&mut self.public.players, feeding, &self.card_set)?;
        self.pay_feeding_costs(feeding)
    }

    /// Breeding previews must see automatic gains before deciding whether an
    /// animal is needed for food. The live path already grants them before
    /// optional exchanges; do not grant them again when paying for meals.
    pub(crate) fn feed_after_fields(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        if plans.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        self.apply_e110_feeding_income()?;
        apply_a061_winnowing_fan(&mut self.public.players, plans, &self.card_set)?;
        for (player, plan) in self.public.players.iter_mut().zip(plans) {
            // C108 居候: the owner's harvest has no feeding phase, so the
            // automatic feeding gains must not be granted (previews and the
            // live path share this entry point).
            if player.c108_next_harvest_skip.armed {
                continue;
            }
            apply_automatic_feeding_gains(player, &self.card_set.definitions);
            apply_d062_feeding_exchange(player, plan)?;
            apply_vegetable_feeding_exchange(player, plan.c059_cook, "C059")?;
            apply_vegetable_feeding_exchange(player, plan.c109_cook, "C109")?;
            apply_d108_feeding_exchange(player, plan)?;
        }
        // Reuse the live plan-driven payment kernel before feeding. This also
        // preserves the definition order for D133/D155 and allows any real
        // grain gained there to pay E132 at the same later boundary.
        if self.card_set.enabled() {
            execute_harvest_spend_resources(
                self,
                plans,
                crate::cards::SpendResourceTrigger::HarvestFeeding,
            )?;
        }
        self.apply_e142_feeding_choices(plans)?;
        self.apply_e132_feeding_choices(plans)?;
        apply_c139_feeding_conversions(&mut self.public.players, plans, &self.card_set)?;
        self.pay_feeding_costs(plans)?;
        // C041 農産店: the same post-feeding window as the live path above.
        if self.card_set.enabled() {
            execute_harvest_spend_resources(
                self,
                plans,
                crate::cards::SpendResourceTrigger::HarvestAfterFeeding,
            )?;
        }
        apply_post_feeding_reliefs(&mut self.public.players, &self.card_set.definitions)
    }

    fn apply_e142_feeding_choices(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        use crate::harvest_conversion_ops::{settle_smuggler_exchanges, SmugglerExchange};

        if plans.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (seat, plan) in plans.iter().enumerate() {
            let owner = &self.public.players[seat];
            if plan.e142_exchanges.is_empty() || owner.c108_next_harvest_skip.armed {
                continue;
            }
            if self.card_set.definition("E142").is_none()
                || !owner.played_cards.iter().any(|id| id == "E142")
            {
                return Err("E142 exchanges require a played E142".into());
            }
            let mut settled = owner.supply.clone();
            settle_smuggler_exchanges(&mut settled, &plan.e142_exchanges)?;
            self.public.players[seat].supply = settled;
            // Each WoodForGrain is a distinct receipt even when a later
            // exchange in this plan spends that same grain.
            for _ in plan
                .e142_exchanges
                .iter()
                .filter(|&&step| step == SmugglerExchange::WoodForGrain)
            {
                crate::card_events::settle_game_grain_receipt(
                    self,
                    seat,
                    1,
                    crate::trigger_phase::GainSource::CardEffect,
                )?;
            }
        }
        Ok(())
    }

    fn apply_e132_feeding_choices(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        for (player, plan) in self.public.players.iter_mut().zip(plans) {
            if !plan.e132_exchange || player.c108_next_harvest_skip.armed {
                continue;
            }
            if !player.played_cards.iter().any(|id| id == "E132")
                || final_bonus_exchange_rule(&self.card_set, "E132").is_none()
            {
                return Err("E132 exchange requires a played E132".into());
            }
            crate::scoring_and_pair_ops::apply_e132_vegetable_lover_harvest(
                true,
                &mut player.supply,
            )?;
        }
        Ok(())
    }

    fn pay_feeding_costs(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        if plans.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (player, plan) in self.public.players.iter_mut().zip(plans) {
            if player.c108_next_harvest_skip.armed {
                continue;
            }
            feed(player, plan)?;
        }
        Ok(())
    }

    pub(crate) fn harvest(
        &mut self,
        feeding: &[FeedingPlan],
        breeding: &[BreedingPlan],
    ) -> Result<()> {
        if !HARVEST_ROUNDS.contains(&self.public.round) {
            return Err("harvest in non-harvest round".into());
        }
        if breeding.len() != self.public.players.len() {
            return Err("breeding plan per player required".into());
        }
        self.run_harvest_from_stage(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            feeding,
            breeding,
            None,
            false,
        )
    }

    fn maybe_pause_harvest_window(
        &mut self,
        stage: crate::harvest_window_and_adjacency::HarvestSubStage,
        feeding: &[FeedingPlan],
        breeding: &[BreedingPlan],
        c063_field_cell: &[Option<usize>],
    ) -> Result<bool> {
        // C071 is derived only once from actual kept births. Public queued
        // offers cannot fabricate a sow or repeat the same birth receipt.
        if self
            .queued_harvest_offers
            .iter()
            .any(|queued| matches!(queued.offer.card_id.as_str(), "C071" | "D115"))
        {
            return Err("breeding-phase sow offer must come from actual breeding".into());
        }
        // C099 is derived only once from the played card at the round-14
        // EndOfHarvest window. Public queued offers cannot fabricate a
        // placement or repeat it (decline-then-reoffer, or split
        // acceptance onto another empty field).
        if self
            .queued_harvest_offers
            .iter()
            .any(|queued| queued.offer.card_id == "C099")
        {
            return Err("garden designer placement must come from the played card".into());
        }
        let mut due = Vec::new();
        let mut rest = Vec::new();
        for queued in std::mem::take(&mut self.queued_harvest_offers) {
            if queued.offer.stage == stage {
                due.push(queued);
            } else {
                rest.push(queued);
            }
        }
        self.queued_harvest_offers = rest;
        use crate::harvest_window_and_adjacency::{
            HarvestDecisionOffer, HarvestFollowUpAction, HarvestSubStage, QueuedHarvestOffer,
        };
        // E058 skips the owner's field and breeding phases, not other
        // seats or harvest-start/feeding/end-of-harvest offers.
        let skips_phase = |seat: usize| {
            matches!(
                stage,
                HarvestSubStage::FieldPhaseAfterFields | HarvestSubStage::BreedingPhase
            ) && feeding
                .get(seat)
                .is_some_and(|plan| plan.e058_skip_field_and_breeding)
        };
        // Bonus exchanges are derived from the actual seated owners in
        // the appropriate window. Never accept externally queued copies.
        let is_bonus = |action: &HarvestFollowUpAction| {
            matches!(
                action,
                HarvestFollowUpAction::BonusPointExchange
                    | HarvestFollowUpAction::FinalBonusPointExchange
                    | HarvestFollowUpAction::AssetValuePurchase
            )
        };
        if due.iter().any(|offer| {
            offer.offer.follow_up.as_ref().is_some_and(is_bonus)
                || offer.follow_up_choices.iter().any(is_bonus)
        }) {
            return Err("bonus-point offers must come from played cards".into());
        }
        due.retain(|queued| !skips_phase(queued.offer.player));
        let round = self.public.round;
        if stage == HarvestSubStage::FieldPhaseAfterFields
            || (stage == HarvestSubStage::EndOfHarvest && round == 14)
        {
            for player in &self.public.players {
                if skips_phase(player.id) {
                    continue;
                }
                for card_id in &player.played_cards {
                    let (rule, follow_up) = if stage == HarvestSubStage::FieldPhaseAfterFields {
                        (
                            field_bonus_exchange_rule(&self.card_set, card_id),
                            HarvestFollowUpAction::BonusPointExchange,
                        )
                    } else {
                        (
                            final_bonus_exchange_rule(&self.card_set, card_id),
                            HarvestFollowUpAction::FinalBonusPointExchange,
                        )
                    };
                    let Some(rule) = rule else {
                        continue;
                    };
                    // B101 建具大工: the optional purchase is offered only
                    // when at least one player (any seat) has Joinery
                    // (家具製作所) in play.
                    if let Some(required) = rule.require_any_player_improvement {
                        if !self
                            .public
                            .players
                            .iter()
                            .any(|other| other.improvements.contains(&required))
                        {
                            continue;
                        }
                    }
                    if crate::bonus_scoring_ops::max_affordable_harvest_exchanges(player, rule) == 0
                    {
                        continue;
                    }
                    due.push(QueuedHarvestOffer {
                        offer: HarvestDecisionOffer {
                            offer_id: format!("{card_id}:{round}:{}", player.id),
                            card_id: card_id.clone(),
                            player: player.id,
                            stage,
                            discard_down_to: vec![],
                            follow_up: Some(follow_up),
                            optional: true,
                        },
                        follow_up_choices: vec![],
                    });
                }
            }
        }
        // D132 隠れ農夫 (Hide Farmer): the owner's scoring-time exemption
        // choice opens only at the END of the FINAL harvest — after feeding
        // and breeding settled the food supply, before the score is
        // finalized — so the decision pays real food exactly once and every
        // re-read of the score sees the committed record instead. Derived
        // from the played card's `ScoreBonusRule::UnusedSpaceExemption`
        // vocabulary like the sibling breeding buys; an owner without an
        // unused scoring space or any food never receives an offer.
        if stage == HarvestSubStage::EndOfHarvest && round == 14 {
            for player in &self.public.players {
                for card_id in &player.played_cards {
                    let holds_exemption = self.card_set.definition(card_id).is_some_and(|def| {
                        def.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                CardEffect::EndGameBonus {
                                    rule: crate::cards::ScoreBonusRule::UnusedSpaceExemption
                                }
                            )
                        })
                    });
                    if !holds_exemption
                        || crate::cards::unused_scoring_spaces(player) == 0
                        || player.supply.get(Good::Food) == 0
                    {
                        continue;
                    }
                    due.push(QueuedHarvestOffer {
                        offer: HarvestDecisionOffer {
                            offer_id: format!("{card_id}:{round}:{}", player.id),
                            card_id: card_id.clone(),
                            player: player.id,
                            stage,
                            discard_down_to: vec![],
                            follow_up: Some(HarvestFollowUpAction::Custom(
                                "d132_unused_space_exemption".to_string(),
                            )),
                            optional: true,
                        },
                        follow_up_choices: vec![],
                    });
                }
            }
        }
        // C099 ガーデンデザイナー (Garden Designer): the start-of-scoring
        // food placement opens at the same round-14 EndOfHarvest window —
        // after feeding and breeding settled the food supply, before the
        // score is finalized — so the owner's allocation spends real food
        // exactly once and every re-read of the score sees the committed
        // record instead. Derived from the played card's
        // `ScoreBonusRule::GardenDesignerEmptyFieldFood` vocabulary like
        // D132 above; an owner without an empty field or any food never
        // receives an offer.
        if stage == HarvestSubStage::EndOfHarvest && round == 14 {
            for player in &self.public.players {
                for card_id in &player.played_cards {
                    let holds_garden_designer =
                        self.card_set.definition(card_id).is_some_and(|def| {
                            def.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    CardEffect::EndGameBonus {
                                        rule: crate::cards::ScoreBonusRule::GardenDesignerEmptyFieldFood
                                    }
                                )
                            })
                        });
                    if !holds_garden_designer
                        || crate::bonus_scoring_ops::empty_field_indices(player).is_empty()
                        || player.supply.get(Good::Food) == 0
                    {
                        continue;
                    }
                    due.push(QueuedHarvestOffer {
                        offer: HarvestDecisionOffer {
                            offer_id: format!("{card_id}:{round}:{}", player.id),
                            card_id: card_id.clone(),
                            player: player.id,
                            stage,
                            discard_down_to: vec![],
                            follow_up: Some(HarvestFollowUpAction::Custom(
                                "c099_garden_designer_food_placement".to_string(),
                            )),
                            optional: true,
                        },
                        follow_up_choices: vec![],
                    });
                }
            }
        }
        if stage == HarvestSubStage::PostHarvestPurchase {
            for player in &self.public.players {
                if player.c108_next_harvest_skip.armed
                    || !asset_value_is_played(&self.card_set, player)
                    || asset_value_choices(&player.supply).is_empty()
                {
                    continue;
                }
                due.push(QueuedHarvestOffer {
                    offer: HarvestDecisionOffer {
                        offer_id: format!("B082:{round}:{}", player.id),
                        card_id: "B082".into(),
                        player: player.id,
                        stage,
                        discard_down_to: vec![],
                        follow_up: Some(HarvestFollowUpAction::AssetValuePurchase),
                        optional: true,
                    },
                    follow_up_choices: vec![],
                });
            }
            // C113 冬場の管理人 (Winter Caretaker): at the end of each harvest
            // the owner may pay 2 food to buy exactly 1 vegetable. Offered after
            // the harvest tail dispatch at the resumable post-harvest stage.
            for player in &self.public.players {
                if player.c108_next_harvest_skip.armed
                    || self.card_set.definition("C113").is_none()
                    || !player.played_cards.iter().any(|id| id == "C113")
                    || player.supply.get(Good::Food) < 2
                {
                    continue;
                }
                due.push(QueuedHarvestOffer {
                    offer: HarvestDecisionOffer {
                        offer_id: format!("C113:{round}:{}", player.id),
                        card_id: "C113".into(),
                        player: player.id,
                        stage,
                        discard_down_to: vec![],
                        follow_up: Some(HarvestFollowUpAction::Custom(
                            "after_harvest_vegetable_purchase".to_string(),
                        )),
                        optional: true,
                    },
                    follow_up_choices: vec![],
                });
            }
            // E027 貯金箱 (Piggy Bank): at the end of each harvest the owner may
            // place 1 food from supply on this card.
            for player in &self.public.players {
                if player.c108_next_harvest_skip.armed
                    || self.card_set.definition("E027").is_none()
                    || !player.played_cards.iter().any(|id| id == "E027")
                    || player.supply.get(Good::Food) < 1
                {
                    continue;
                }
                due.push(QueuedHarvestOffer {
                    offer: HarvestDecisionOffer {
                        offer_id: format!("E027:{round}:{}", player.id),
                        card_id: "E027".into(),
                        player: player.id,
                        stage,
                        discard_down_to: vec![],
                        follow_up: Some(HarvestFollowUpAction::Custom(
                            "e027_after_harvest_food_deposit".to_string(),
                        )),
                        optional: true,
                    },
                    follow_up_choices: vec![],
                });
            }
        }
        if stage == HarvestSubStage::BreedingPhase {
            // C071 Slurry: after the breeding phase, if the owner kept
            // newborns of at least two distinct animal types this phase and
            // a standard Sow is performable, offer the immediate Sow. Sites
            // name chosen cells (one planting per cell, grain first in offer
            // order). C108-skipped owners never breed.
            {
                let round = self.public.round;
                for (idx, player) in self.public.players.iter().enumerate() {
                    if player.c108_next_harvest_skip.armed
                        || feeding
                            .get(idx)
                            .is_some_and(|plan| plan.e058_skip_field_and_breeding)
                        || !player.played_cards.iter().any(|id| id == "C071")
                        || self.card_set.definition("C071").is_none()
                    {
                        continue;
                    }
                    let Some(plan) = breeding.get(idx) else {
                        continue;
                    };
                    let types = crate::cards::per_card_generated::c071::kept_newborn_types(plan);
                    if types < 2
                        || crate::cards::per_card_generated::c071::sow_options(player).is_empty()
                    {
                        continue;
                    }
                    due.push(QueuedHarvestOffer {
                        offer: HarvestDecisionOffer {
                            offer_id: format!("C071:{round}:{}", player.id),
                            card_id: "C071".into(),
                            player: player.id,
                            stage,
                            discard_down_to: vec![],
                            follow_up: Some(HarvestFollowUpAction::Sow),
                            optional: true,
                        },
                        follow_up_choices: vec![],
                    });
                }
            }
            // D115 Fodder Planter (飼い葉の栽培人): in the breeding phase of
            // each harvest, for each newborn animal legally obtained (excluding
            // discarded newborns; Official Rules 2016 p.9, BGA bug #56462),
            // the owner may sow crops in up to 1 empty field per newborn. Runs
            // after `BreedingPlan::apply` and the E134 transfer (so fields
            // plowed by E090 are sowable and a transferred birth still counts
            // as obtained rather than discarded).
            // C108/E058-skipped owners never breed and receive no offer.
            {
                let round = self.public.round;
                for (idx, player) in self.public.players.iter().enumerate() {
                    if player.c108_next_harvest_skip.armed
                        || feeding
                            .get(idx)
                            .is_some_and(|plan| plan.e058_skip_field_and_breeding)
                        || !player.played_cards.iter().any(|id| id == "D115")
                        || self.card_set.definition("D115").is_none()
                    {
                        continue;
                    }
                    let Some(plan) = breeding.get(idx) else {
                        continue;
                    };
                    let gained = crate::cards::per_card_generated::d115::kept_newborns(plan);
                    if gained == 0
                        || crate::cards::per_card_generated::d115::sow_options(player).is_empty()
                    {
                        continue;
                    }
                    // Issue #3250 makes one optional sow decision per legally
                    // obtained newborn, not one batched decision for the whole
                    // breeding phase. The ordinal is part of the existing offer id so
                    // the continuation can resume the exact remaining choices.
                    for newborn_index in 0..gained {
                        due.push(QueuedHarvestOffer {
                            offer: HarvestDecisionOffer {
                                offer_id: format!("D115:{round}:{}:{newborn_index}", player.id),
                                card_id: "D115".into(),
                                player: player.id,
                                stage,
                                discard_down_to: vec![],
                                follow_up: Some(HarvestFollowUpAction::Sow),
                                optional: true,
                            },
                            follow_up_choices: vec![],
                        });
                    }
                }
            }
            if let Some(harvest_idx) = harvest_index_for_round(self.public.round) {
                let round = self.public.round;
                for player in &self.public.players {
                    // C108 居候: the owner skips this harvest entirely
                    // (field, feeding, and breeding phases), so their C124
                    // 石材輸入業者 breeding-phase buy must not open either.
                    if player.c108_next_harvest_skip.armed || skips_phase(player.id) {
                        continue;
                    }
                    for card_id in &player.played_cards {
                        let Some((costs, _, _)) =
                            breeding_optional_buy_rule(&self.card_set, card_id)
                        else {
                            continue;
                        };
                        if player.supply.get(Good::Food) < costs[harvest_idx] {
                            continue;
                        }
                        due.push(QueuedHarvestOffer {
                            offer: HarvestDecisionOffer {
                                offer_id: format!("{card_id}-r{round}-p{}-breeding-buy", player.id),
                                card_id: card_id.clone(),
                                player: player.id,
                                stage,
                                discard_down_to: vec![],
                                follow_up: Some(HarvestFollowUpAction::Custom(
                                    "breeding_buy".to_string(),
                                )),
                                optional: true,
                            },
                            follow_up_choices: vec![],
                        });
                    }
                }
            }
        }
        if stage == HarvestSubStage::FieldPhase {
            // D129 Lumber Virtuoso: at harvest entry (the FieldPhase window
            // opens before the field phase proper), an owner whose stock
            // holds >= 5 wood may discard wood down to exactly 5 - 0 wood
            // when the stock holds exactly 5 - and then take the Build
            // Stables action or, in a wooden house, the Build Wood Rooms
            // action at normal cost (exclusive OR, once per harvest; the
            // house-material reading is fail-closed while the spec keeps
            // it unresolved). Only follow-ups that stay affordable after
            // the discard open the offer; the shared harvest-window
            // resolver re-checks payment atomically at resolution time.
            // C108-skipped owners skip the whole harvest, D129 included.
            for player in &self.public.players {
                if player.c108_next_harvest_skip.armed
                    || !player.played_cards.iter().any(|id| id == "D129")
                    || self.card_set.definition("D129").is_none()
                    || player.supply.get(Good::Wood) < 5
                {
                    continue;
                }
                let mut projected = player.clone();
                crate::harvest_window_and_adjacency::apply_discard_down_to(
                    &mut projected.supply,
                    &[crate::harvest_window_and_adjacency::DiscardDownToSpec {
                        good: Good::Wood,
                        keep_max: 5,
                    }],
                );
                let mut follow_up_choices = Vec::new();
                if projected.supply.get(Good::Wood) >= 2
                    && (0..FARM_CELLS).any(|i| crate::engine::stable_site_available(&projected, i))
                {
                    follow_up_choices.push(HarvestFollowUpAction::BuildStables);
                }
                if projected.house == House::Wood
                    && crate::engine::can_build_room_with_reed_discount(&projected, 0)
                    && !crate::engine::room_build_candidates(&projected).is_empty()
                {
                    follow_up_choices.push(HarvestFollowUpAction::BuildRoom);
                }
                if follow_up_choices.is_empty() {
                    continue;
                }
                due.push(QueuedHarvestOffer {
                    offer: HarvestDecisionOffer {
                        offer_id: format!("D129:{round}:{}", player.id),
                        card_id: "D129".into(),
                        player: player.id,
                        stage,
                        discard_down_to: vec![
                            crate::harvest_window_and_adjacency::DiscardDownToSpec {
                                good: Good::Wood,
                                keep_max: 5,
                            },
                        ],
                        follow_up: None,
                        optional: true,
                    },
                    follow_up_choices,
                });
            }
        }
        if due.is_empty() {
            return Ok(false);
        }
        crate::harvest_window_and_adjacency::sort_queued_harvest_offers(
            &mut due,
            self.public.start_player,
            self.public.players.len(),
        );
        let first = due.remove(0);
        let decision_id = if matches!(
            stage,
            HarvestSubStage::FieldPhaseAfterFields | HarvestSubStage::PostHarvestPurchase
        ) || std::iter::once(&first).chain(&due).any(|queued| {
            queued.offer.follow_up == Some(HarvestFollowUpAction::FinalBonusPointExchange)
                || queued.offer.card_id == "D132"
                || queued.offer.card_id == "C099"
                || queued.offer.card_id == "C071"
                || queued.offer.card_id == "D115"
        }) {
            let next = self.next_decision_id.max(1);
            self.next_decision_id = next.saturating_add(1);
            next
        } else {
            // Keep the historical ids for existing harvest windows.
            1
        };
        let cont = crate::harvest_window_and_adjacency::HarvestWindowContinuation {
            round: self.public.round,
            paused_stage: stage,
            remaining_offers: due,
            feeding: feeding.to_vec(),
            breeding: breeding.to_vec(),
            c063_field_cell: c063_field_cell.to_vec(),
            next_decision_id: decision_id.saturating_add(1),
        };
        let decision = crate::harvest_window_and_adjacency::build_harvest_window_pending_decision(
            self,
            &first,
            cont,
            decision_id,
        );
        self.pending = Some(decision);
        Ok(true)
    }

    pub(crate) fn run_harvest_from_stage(
        &mut self,
        start_stage: crate::harvest_window_and_adjacency::HarvestSubStage,
        feeding: &[FeedingPlan],
        breeding: &[BreedingPlan],
        existing_c063: Option<Vec<Option<usize>>>,
        skip_window_at_start: bool,
    ) -> Result<()> {
        self.run_harvest_pipeline(
            start_stage,
            feeding,
            breeding,
            existing_c063,
            skip_window_at_start,
            false,
        )
    }

    /// One entry point for projections from the pre-field harvest boundary.
    pub(crate) fn project_prepared_harvest_feeding(&mut self, plans: &[FeedingPlan]) -> Result<()> {
        // These choices need the full feeding sequence, including the
        // live count of empty stables, earlier receipts, and E039 bonus points.
        if plans.iter().any(|plan| {
            !plan.e142_exchanges.is_empty()
                || plan.c049_buys > 0
                || plan.c139_reed_units > 0
                || plan.d084_animal.is_some()
                || plan.e039_paintbrush != crate::threshold_and_cache_ops::PaintbrushChoice::Skip
        }) {
            return self.project_harvest_through_feeding(plans);
        }
        self.apply_before_harvest_plans(plans)?;
        self.harvest_fields_for_preview_with_plan(plans)?;
        self.feed_after_fields(plans)
    }

    /// A disposable final-work projection validates submitted feeding plans
    /// using the real pre-field, field, and feeding passes. The real harvest
    /// still owns its decision windows (and validates again after any answer).
    fn project_harvest_through_feeding(&mut self, feeding: &[FeedingPlan]) -> Result<()> {
        if feeding.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        self.run_harvest_pipeline(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            feeding,
            &[],
            None,
            false,
            true,
        )
    }

    fn run_harvest_pipeline(
        &mut self,
        start_stage: crate::harvest_window_and_adjacency::HarvestSubStage,
        feeding: &[FeedingPlan],
        breeding: &[BreedingPlan],
        existing_c063: Option<Vec<Option<usize>>>,
        skip_window_at_start: bool,
        stop_after_feeding: bool,
    ) -> Result<()> {
        use crate::harvest_window_and_adjacency::HarvestSubStage;

        let mut c063_field_cell =
            existing_c063.unwrap_or_else(|| vec![None; self.public.players.len()]);

        // E134: reject storing both a crop and a newborn before any
        // harvest mutation (the field phase grows crops first).
        for plan in feeding {
            if plan.e134_store_crop.is_some() && plan.e134_store_newborn.is_some() {
                return Err("e134 may store at most one item per harvest".into());
            }
        }
        if start_stage <= HarvestSubStage::FieldPhase {
            if !stop_after_feeding
                && !(skip_window_at_start && start_stage == HarvestSubStage::FieldPhase)
                && self.maybe_pause_harvest_window(
                    HarvestSubStage::FieldPhase,
                    feeding,
                    breeding,
                    &c063_field_cell,
                )?
            {
                return Ok(());
            }
            // D098 takes building materials only, before field harvest.
            if self.card_set.enabled() && self.public.round == 14 {
                let owner = self.public.players.iter().position(|player| {
                    player.played_cards.iter().any(|card_id| {
                        self.card_set.definition(card_id).is_some_and(|def| {
                            def.effects.iter().any(|effect| {
                                matches!(effect, CardEffect::BeforeFinalHarvestCollectAllBoardGoods)
                            })
                        })
                    })
                });
                if let Some(owner) = owner {
                    collect_final_harvest_building_resources(
                        &mut self.public,
                        self.config.players,
                        owner,
                    )?;
                }
            }
            // Reusable harvest-start `SpendResource` cards run immediately
            // before the harvest begins, after the FieldPhase window pause
            // above so a resumed harvest cannot apply them twice.
            if self.card_set.enabled() {
                execute_harvest_spend_resources(
                    self,
                    feeding,
                    crate::cards::SpendResourceTrigger::HarvestStart,
                )?;
            }
            // A166 草干し (Haydryer): immediately before each harvest (`harvest_start`),
            // the owner may buy 1 cattle for `max(0, 4 - pastures.len())` food.
            if self.card_set.enabled() {
                for (id, plan) in feeding.iter().enumerate() {
                    if let Some(ref cattle_plan) = plan.a166_cattle_buy {
                        plan.validate()?;
                        let Some(player) = self.public.players.get_mut(id) else {
                            return Err("a166 cattle buy player index out of bounds".into());
                        };
                        let buy_spec = player.played_cards.iter().find_map(|card_id| {
                            self.card_set.definition(card_id).and_then(|def| {
                                def.effects.iter().find_map(|eff| match eff {
                                    CardEffect::HarvestStartBuyAnimalPerPasture {
                                        animal,
                                        base_food,
                                        discount_per_pasture,
                                    } => Some((*animal, *base_food, *discount_per_pasture)),
                                    _ => None,
                                })
                            })
                        });
                        let Some((expected_animal, base_food, discount_per_pasture)) = buy_spec
                        else {
                            return Err("a166 cattle buy requires the printed card".into());
                        };
                        if cattle_plan.animal != expected_animal {
                            return Err("a166 cattle buy must place cattle".into());
                        }
                        let discount =
                            discount_per_pasture.saturating_mul(player.pastures.len() as u32);
                        let cost = base_food.saturating_sub(discount);
                        if player.supply.food < cost {
                            return Err("a166 cattle buy exceeds available food".into());
                        }
                        crate::engine::place_animals(
                            player,
                            cattle_plan,
                            1,
                            &self.card_set.definitions,
                        )?;
                        player.supply.food -= cost;
                        crate::card_events::award_animal_acquisition_bonuses(
                            &self.card_set,
                            player,
                        )?;
                    }
                }
            }
            // B165 獲物調達人 (Game Provider): runs immediately before the harvest
            // field phase (and after the FieldPhase window pause above, so a
            // resumed harvest cannot apply it twice) so discarded grain does not
            // yield during the field phase and gained boars are present for
            // feeding and breeding.
            self.apply_before_harvest_plans(feeding)?;
            // C105 かご運び (Basket Carrier): at the start of each harvest (`harvest_start`),
            // the owner may optionally pay 2 food to receive 1 wood, 1 reed, 1 grain.
            // Once per harvest (frequency: once_per_harvest in spec). Best-effort:
            // if the player does not have C105 or cannot afford 2 food, the exchange
            // resolves to nothing.
            if self.card_set.enabled() {
                for (id, plan) in feeding.iter().enumerate() {
                    if !plan.c105_basket_carrier_purchase {
                        continue;
                    }
                    // Parameters come from the played card's effect variant,
                    // not from hardcoded values, so the vocabulary stays the
                    // source of truth.
                    let spec = self.public.players[id]
                        .played_cards
                        .iter()
                        .find_map(|card_id| {
                            self.card_set.definition(card_id).and_then(|def| {
                                def.effects.iter().find_map(|eff| match eff {
                                    CardEffect::HarvestStartBasketCarrierPurchase {
                                        food_cost,
                                        receive_goods,
                                    } => Some((*food_cost, receive_goods.clone())),
                                    _ => None,
                                })
                            })
                        });
                    let Some((food_cost, receive_goods)) = spec else {
                        continue;
                    };
                    let player = &mut self.public.players[id];
                    if player.supply.food < food_cost {
                        continue;
                    }
                    player.supply.food -= food_cost;
                    let mut grain = 0;
                    for (good, amount) in receive_goods {
                        player.supply.gain(good, amount);
                        if good == Good::Grain {
                            grain += amount;
                        }
                    }
                    crate::card_events::settle_game_grain_receipt(
                        self,
                        id,
                        grain,
                        crate::trigger_phase::GainSource::CardEffect,
                    )?;
                }
            }
            // E149 真夜中の柵作り: at the start of the final harvest (round 14 only),
            // the owner may take up to 2 unbuilt fence materials from each other player
            // and build them for free, allowing over 15 fences. Once per game.
            if self.card_set.enabled() && self.public.round == 14 {
                for (id, plan) in feeding.iter().enumerate() {
                    if !plan.e149_midnight_fence_building {
                        continue;
                    }
                    // Parameters come from the played card's effect variant.
                    let spec = self.public.players[id]
                        .played_cards
                        .iter()
                        .find_map(|card_id| {
                            self.card_set.definition(card_id).and_then(|def| {
                                def.effects.iter().find_map(|eff| match eff {
                                    CardEffect::HarvestStartTakeUnbuiltFencesAndBuild {
                                        max_per_other_player,
                                        allow_over_15_fences,
                                    } => Some((*max_per_other_player, *allow_over_15_fences)),
                                    _ => None,
                                })
                            })
                        });
                    let Some((max_per_other_player, allow_over_15_fences)) = spec else {
                        continue;
                    };
                    // Check once-per-game usage.
                    let used = self.public.card_uses_game.get("E149").copied().unwrap_or(0);
                    if used >= 1 {
                        continue;
                    }
                    // Do nothing if no buildable placement exists: check before
                    // taking materials so a failed build never strips other
                    // players' fence supplies (the once-per-game use is also
                    // left unconsumed in that case).
                    if find_free_fence_site_for_e149(&self.public.players[id], allow_over_15_fences)
                        .is_none()
                    {
                        continue;
                    }
                    // Collect unbuilt fence materials from other players.
                    let mut total_fences_taken = 0u32;
                    for (other_id, other) in self.public.players.iter_mut().enumerate() {
                        if other_id == id {
                            continue;
                        }
                        let other_remaining = other.fence_materials_remaining();
                        let take = other_remaining.min(max_per_other_player);
                        if take > 0 {
                            // Pay fence materials from other player.
                            let _ = other.pay_fence_materials(take);
                            total_fences_taken += take;
                        }
                    }
                    if total_fences_taken == 0 {
                        continue;
                    }
                    let player = &mut self.public.players[id];
                    // Build fences for free on owner's farmyard.
                    // We need to find legal fence placements and build them.
                    // Use the engine's fence building logic but bypass the normal cost/limit checks.
                    // For simplicity, we build single-cell pastures (the most common case).
                    // The deterministic placement picks the first legal cell in farm order.
                    let mut built_count = 0u32;
                    for _ in 0..total_fences_taken {
                        // Find a legal single-cell pasture site.
                        // We use a modified version of single_cell_pasture that respects
                        // allow_over_15_fences.
                        if let Some(cell) =
                            find_free_fence_site_for_e149(player, allow_over_15_fences)
                        {
                            // Build a pasture on this cell for free; the taken
                            // materials already paid for it, so the wood cost
                            // of a normal fence build does not apply.
                            if crate::engine::build_free_single_cell_pasture_for_e149(
                                player,
                                cell,
                                allow_over_15_fences,
                            )
                            .is_ok()
                            {
                                built_count += 1;
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    // Record the once-per-game usage.
                    if built_count > 0 {
                        *self
                            .public
                            .card_uses_game
                            .entry("E149".to_string())
                            .or_insert(0) += 1;
                    }
                }
            }
            // C063 クラフトビール醸造所: the brewery takes 1 grain from a
            // standing grain field at the start of the field phase, before the
            // fields yield. Recorded per player so the feeding step knows the
            // field grain was secured (the supply half is settled there).
            // For indivisible exchange: if supply grain is unavailable at feeding
            // time, the field grain is restored (spec: both or neither).
            if self.card_set.enabled() {
                for (id, plan) in feeding.iter().enumerate() {
                    if !plan.c063_brew {
                        continue;
                    }
                    // E058 昼どきのビール: the owner's field phase is skipped,
                    // so C063's field-grain securing (which happens at the start
                    // of the field phase) is not performed either.
                    if plan.e058_skip_field_and_breeding {
                        continue;
                    }
                    let owns_c063 = self.public.players[id]
                        .played_cards
                        .iter()
                        .any(|c| c == "C063");
                    if !owns_c063 {
                        continue;
                    }
                    let mut found_cell = None;
                    for (cell_idx, cell) in self.public.players[id].farm.iter_mut().enumerate() {
                        if let Tile::Field {
                            crop: Some(Crop::Grain),
                            mut remaining,
                        } = cell.tile
                        {
                            if remaining > 0 {
                                remaining -= 1;
                                cell.tile = if remaining == 0 {
                                    Tile::Field {
                                        crop: None,
                                        remaining: 0,
                                    }
                                } else {
                                    Tile::Field {
                                        crop: Some(Crop::Grain),
                                        remaining,
                                    }
                                };
                                found_cell = Some(cell_idx);
                                break;
                            }
                        }
                    }
                    let Some(cell_idx) = found_cell else { continue };
                    c063_field_cell[id] = Some(cell_idx);
                }
            }
            // A059 じゃがいも畝立て機 (Potato Ridger) needs the pre-removal
            // vegetable count of this field phase (the shared C106/B132
            // `vegetable_yield` truth) to judge 「野菜1以上を収穫するたびに」
            // after the fields have yielded.
            let a059_harvested_vegetables: Vec<u32> = self
                .public
                .players
                .iter()
                .map(crate::cards::vegetable_yield)
                .collect();
            let e134_receipts = self.harvest_fields_with_plan_receipts(feeding)?;
            // Reusable harvest-field-phase `SpendResource` cards run after the
            // fields yield and before the A118 exchanges.
            if self.card_set.enabled() {
                execute_harvest_spend_resources(
                    self,
                    feeding,
                    crate::cards::SpendResourceTrigger::HarvestFieldPhase,
                )?;
            }
            // A118 樹木庭師: plan-driven optional exchanges, run after the field
            // dispatcher granted the printed fixed wood. The plan count is
            // validated (<= 2) and bounded by the food actually available.
            // E058 昼どきのビール: the owner's field phase is skipped, so the
            // field-phase exchange does not run for them.
            for (id, plan) in feeding.iter().enumerate() {
                if plan.e058_skip_field_and_breeding {
                    continue;
                }
                for _ in 0..plan.a118_wood_buys {
                    let p = &mut self.public.players[id];
                    let owns_a118 = p.played_cards.iter().any(|c| c == "A118");
                    if !owns_a118 {
                        return Err("a118 wood buys require the printed card".into());
                    }
                    if p.supply.food < 1 {
                        return Err("a118 wood buys exceed the available food".into());
                    }
                    p.supply.food -= 1;
                    p.supply.gain(Good::Wood, 1);
                }
            }
            // A059 じゃがいも畝立て機 (Potato Ridger): the shared #591
            // harvest-conversion foundation evaluated right after the field
            // phase and before feeding: stock below 3 nothing, exactly 3
            // optional (`FeedingPlan::a059_exchange` opt-in), 4+ mandatory
            // (1 vegetable -> 6 food). Best-effort like the family above.
            if self.card_set.enabled() {
                apply_a059_potato_ridger_after_fields(
                    &mut self.public.players,
                    &a059_harvested_vegetables,
                    feeding,
                    &self.card_set.definitions,
                )?;
            }
            // Preserve the existing live ordering after field exchanges.
            self.store_e134_crop_receipts(feeding, &e134_receipts)?;
        }

        if !stop_after_feeding
            && start_stage <= HarvestSubStage::FieldPhaseAfterFields
            && !(skip_window_at_start && start_stage == HarvestSubStage::FieldPhaseAfterFields)
            && self.maybe_pause_harvest_window(
                HarvestSubStage::FieldPhaseAfterFields,
                feeding,
                breeding,
                &c063_field_cell,
            )?
        {
            return Ok(());
        }

        if start_stage <= HarvestSubStage::FeedingPhaseBeforeFeed {
            if !stop_after_feeding
                && !(skip_window_at_start && start_stage == HarvestSubStage::FeedingPhaseBeforeFeed)
                && self.maybe_pause_harvest_window(
                    HarvestSubStage::FeedingPhaseBeforeFeed,
                    feeding,
                    breeding,
                    &c063_field_cell,
                )?
            {
                return Ok(());
            }
            // Feeding-phase exchanges: automatic gains (D012) and the owner-chosen
            // exchanges (A062, C055, C059, C063, D062, D084). Runs before
            // feeding so converted food can cover the feeding cost. Every choice
            // is plan-driven and best-effort: an unaffordable or not-owned choice
            // resolves to nothing (spec tests A062-not-enough / D062-not-enough).
            self.finish_harvest_feeding(feeding, &c063_field_cell)?;
        }
        if stop_after_feeding {
            return Ok(());
        }

        if start_stage <= HarvestSubStage::FeedingPhaseAfterFeed {
            if !(skip_window_at_start && start_stage == HarvestSubStage::FeedingPhaseAfterFeed)
                && self.maybe_pause_harvest_window(
                    HarvestSubStage::FeedingPhaseAfterFeed,
                    feeding,
                    breeding,
                    &c063_field_cell,
                )?
            {
                return Ok(());
            }
            // C041 農産店 (Farm Store): the owner's optional exchange of exactly 1
            // food for 2 different building resources or 1 vegetable, printed as
            // 「収穫の食料供給フェイズの後に」. It runs in this window, after the
            // meal payment, so only leftover food can be exchanged. Plan-driven
            // via `FeedingPlan::spend_choices`; a declined or unaffordable choice
            // resolves to nothing.
            if self.card_set.enabled() {
                execute_harvest_spend_resources(
                    self,
                    feeding,
                    crate::cards::SpendResourceTrigger::HarvestAfterFeeding,
                )?;
            }
            // D076 生活保護 (Social Benefits): immediately after the feeding
            // phase completes (and before breeding), if the owner has no food
            // (`supply.food == 0`), grant the card's printed relief goods.
            // Skipped harvests (C108 居候) have no feeding phase for the owner.
            apply_post_feeding_reliefs(&mut self.public.players, &self.card_set.definitions)?;
            // E083 牧人の笛: judge the breeding-phase-start condition (an unfenced
            // stable without an animal) BEFORE births, at the printed timing. The
            // gained animals are placed AFTER the breeding plan applies (see
            // below) so the pre-computed breeding plan's births are not disrupted
            // by a capacity the gained animal would take.
            let e083_grants = crate::card_events::breeding_phase_start_grants(
                &self.card_set,
                &self.public.players,
            )
            .into_iter()
            // C108 居候: the owner's skipped harvest has no breeding phase,
            // so the breeding-phase-start grant is not judged for them.
            // E058 昼どきのビール: the owner's skipped breeding phase also
            // has no breeding-phase-start grant.
            .filter(|(index, _, _)| {
                !self.public.players[*index].c108_next_harvest_skip.armed
                    && !feeding
                        .get(*index)
                        .is_some_and(|plan| plan.e058_skip_field_and_breeding)
            })
            .collect::<Vec<_>>();
            // E133 チャンピオンブリーダー (Champion Breeder): the printed
            // bonus is paid on the newborns this breeding phase keeps on the
            // farm (2 newborns -> 1 point, 3 or more -> 2 points), so it is
            // judged right after the owner's plan applies. The definition
            // carries no CardEffect (src/cards/per_card/E133.rs); the card
            // set decides whether the card can be in play at all.
            // E134: stored newborn must be a kept birth of this plan.
            if self.card_set.enabled() && self.card_set.definition("E134").is_some() {
                for (seat_i, plan_p) in feeding.iter().enumerate() {
                    let Some(animal) = plan_p.e134_store_newborn else {
                        continue;
                    };
                    if !self.public.players[seat_i]
                        .played_cards
                        .iter()
                        .any(|c| c == "E134")
                    {
                        return Err("e134 newborn storage requires a played E134".into());
                    }
                    let kept = breeding
                        .get(seat_i)
                        .map(|bp| {
                            bp.births.iter().any(|b| {
                                b.species == animal
                                    && !matches!(
                                        b.destination,
                                        crate::breeding::BirthDestination::Discard
                                    )
                            })
                        })
                        .unwrap_or(false);
                    if !kept {
                        return Err(
                            "e134 stored newborn must be a newborn kept this breeding phase".into(),
                        );
                    }
                }
            }
            let e134_plans: Vec<Option<crate::model::Animal>> =
                feeding.iter().map(|pp| pp.e134_store_newborn).collect();
            let e133_in_play = self.card_set.definition("E133").is_some();
            let mut e134_pending_storage: Vec<(usize, crate::model::Animal)> = Vec::new();
            for (seat_i, (player, plan)) in self.public.players.iter_mut().zip(breeding).enumerate()
            {
                if player.c108_next_harvest_skip.armed {
                    continue;
                }
                // E058 昼どきのビール: the owner chose to skip this harvest's
                // breeding phase (the field-phase skip above granted the +1
                // food instead), so the breeding plan must not apply for them.
                // The feeding phase already ran normally above.
                if feeding
                    .get(seat_i)
                    .is_some_and(|feeding_plan| feeding_plan.e058_skip_field_and_breeding)
                {
                    continue;
                }
                // Apply the plan and E134 transfer on a disposable player so
                // a destination/removal error cannot leave a half-applied
                // breeding phase. E133 still runs before the E134 move, as in
                // the original harvest ordering.
                let mut changed = player.clone();
                plan.apply(&mut changed)?;
                if e133_in_play {
                    crate::cards::per_card_generated::e133::award_breeding_phase_bonus(
                        &mut changed,
                        plan,
                    );
                }
                let e134_birth = if let Some(animal) = e134_plans.get(seat_i).copied().flatten() {
                    let birth = plan
                        .births
                        .iter()
                        .find(|birth| {
                            birth.species == animal
                                && !matches!(
                                    birth.destination,
                                    crate::breeding::BirthDestination::Discard
                                )
                        })
                        .cloned()
                        .ok_or("e134 stored newborn must have a kept birth destination")?;
                    Some((animal, birth))
                } else {
                    None
                };
                if let Some((_, birth)) = &e134_birth {
                    crate::breeding::remove_newborn_at_destination(&mut changed, birth)?;
                }
                *player = changed;
                if let Some((animal, _)) = e134_birth {
                    e134_pending_storage.push((seat_i, animal));
                }
            }
            for (seat_i, animal) in e134_pending_storage {
                let st = self.public.card_storage_mut(seat_i, "E134");
                st.push_stack(crate::card_storage::CardStorageItem::Animal(animal));
            }
            // E083 牧人の笛: place the granted animals after births, following
            // normal animal-acquisition priority. Done before
            // `award_animal_acquisition_bonuses` so A153/B154 threshold bonuses
            // see the gained animal too.
            if !e083_grants.is_empty() {
                crate::card_events::apply_breeding_phase_start_grants(
                    &mut self.public.players,
                    &e083_grants,
                )?;
            }
            // A153/B154: breeding births are animal acquisitions too — the spec
            // trigger `after_animal_acquisition` evaluates after every birth
            // route as well as on the market / card-granted routes.
            if self.card_set.enabled() {
                for p in 0..self.public.players.len() {
                    crate::card_events::award_animal_acquisition_bonuses(
                        &self.card_set,
                        &mut self.public.players[p],
                    )?;
                }
            }
        }

        if start_stage <= HarvestSubStage::BreedingPhase {
            if !(skip_window_at_start && start_stage == HarvestSubStage::BreedingPhase)
                && self.maybe_pause_harvest_window(
                    HarvestSubStage::BreedingPhase,
                    feeding,
                    breeding,
                    &c063_field_cell,
                )?
            {
                return Ok(());
            }
            // Field phase -> feeding -> breeding are done: fire the "end of each
            // harvest" cards (A145 reed, C066 rye bonus). New tail dispatch added
            // by the PR #385 review-fix round (review finding (a)).
            if self.card_set.enabled() {
                self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
                for p in 0..self.public.players.len() {
                    let take_food_instead = feeding
                        .get(p)
                        .map(|plan| plan.c066_take_food_instead)
                        .unwrap_or(false);
                    crate::card_events::dispatch_after_harvest_complete_with_accumulations(
                        &self.card_set,
                        p,
                        &mut self.cards,
                        &mut self.public.players,
                        &mut self.public.card_accumulations,
                        &mut self.public.improvement_market,
                        &mut self.delayed_well,
                        self.public.round,
                        &self.public.used,
                        &mut self.event_budget,
                        &mut self.public.card_uses,
                        &self.card_use_limits,
                        &mut self.pending,
                        take_food_instead,
                    )?;
                }
            }
            // After the breeding phase, a shrinking space has already returned its
            // surplus animals (feed/breeding can spend grain), and B011 畝 pays
            // one food per unused spot on its card.
            let definitions = self.card_set.definitions.clone();
            for player in &mut self.public.players {
                crate::card_animal_hold::enforce_capacity(player, &definitions);
                let food = crate::card_animal_hold::post_breeding_food(player, &definitions);
                if food > 0 {
                    player.supply.gain(Good::Food, food);
                }
            }
            // C034 ナピアグラス培養機: the printed exchange window opens
            // immediately after the harvest completes (「収穫の後すぐに」),
            // after the end-of-harvest tail dispatch above and before the
            // EndOfHarvest window, so a final-harvest D099 offer never
            // swallows it. Plan-driven and best-effort.
            apply_c034_post_harvest_exchange(&mut self.public.players, feeding)?;
        }

        if start_stage <= HarvestSubStage::PostHarvestPurchase
            && !(skip_window_at_start && start_stage == HarvestSubStage::PostHarvestPurchase)
            && self.maybe_pause_harvest_window(
                HarvestSubStage::PostHarvestPurchase,
                feeding,
                breeding,
                &c063_field_cell,
            )?
        {
            return Ok(());
        }

        if start_stage <= HarvestSubStage::EndOfHarvest
            && !(skip_window_at_start && start_stage == HarvestSubStage::EndOfHarvest)
            && self.maybe_pause_harvest_window(
                HarvestSubStage::EndOfHarvest,
                feeding,
                breeding,
                &c063_field_cell,
            )?
        {
            return Ok(());
        }
        for player in &mut self.public.players {
            player.c108_next_harvest_skip.consume_on_harvest();
        }
        Ok(())
    }

    pub(crate) fn begin_harvest_replan(
        &mut self,
        owner: usize,
        window: crate::harvest_window_and_adjacency::HarvestWindowContinuation,
    ) -> Result<crate::pending::Transition> {
        use crate::harvest_window_and_adjacency::HarvestSubStage;
        if window.round != self.public.round
            || window.paused_stage != HarvestSubStage::FieldPhaseAfterFields
            || !window.remaining_offers.is_empty()
            || self
                .queued_harvest_offers
                .iter()
                .any(|queued| queued.offer.stage <= HarvestSubStage::FeedingPhaseBeforeFeed)
        {
            return Err("cannot refresh harvest plans before other field or feeding offers".into());
        }
        self.pause_harvest_replan(
            owner,
            crate::pending::PendingKind::HarvestFeedingPlans,
            HarvestReplanContinuation {
                round: window.round,
                feeding: window.feeding,
                c063_field_cell: window.c063_field_cell,
            },
        )
    }

    fn pause_harvest_replan(
        &mut self,
        owner: usize,
        kind: crate::pending::PendingKind,
        state: HarvestReplanContinuation,
    ) -> Result<crate::pending::Transition> {
        use crate::pending::{Continuation, PendingDecision, Transition};
        let id = self.next_decision_id;
        self.next_decision_id = id.checked_add(1).ok_or("decision id overflow")?;
        let mut pending =
            PendingDecision::new(id, owner, kind, self.state_hash(), serde_json::Value::Null);
        pending.continuation = Continuation::HarvestReplan(Box::new(state));
        self.pending = Some(pending.clone());
        Ok(Transition::Paused(Box::new(pending)))
    }

    pub(crate) fn continue_harvest_replan(
        &mut self,
        owner: usize,
        state: HarvestReplanContinuation,
        resolution: &crate::pending::PendingResolution,
    ) -> Result<crate::pending::Transition> {
        use crate::harvest_window_and_adjacency::HarvestSubStage;
        use crate::pending::{PendingKind, PendingResolution};
        let seats = self.public.players.len();
        if state.round != self.public.round
            || state.feeding.len() != seats
            || state.c063_field_cell.len() != seats
        {
            return Err("harvest plan does not match the paused harvest".into());
        }
        match resolution {
            PendingResolution::HarvestFeedingPlans { plans } => {
                if plans.len() != seats {
                    return Err("feeding plan count mismatch".into());
                }
                for (frozen, plan) in state.feeding.iter().zip(plans) {
                    plan.validate()?;
                    if frozen.a118_wood_buys != plan.a118_wood_buys
                        || frozen.c070_cook != plan.c070_cook
                        || frozen.d113_vegetables != plan.d113_vegetables
                        || frozen.a166_cattle_buy != plan.a166_cattle_buy
                        || frozen.e112_leave_crop_fields != plan.e112_leave_crop_fields
                        || frozen.e073_full_harvest_field != plan.e073_full_harvest_field
                        || frozen.d070_fields != plan.d070_fields
                        || frozen.d071_replants != plan.d071_replants
                        || frozen.c063_brew != plan.c063_brew
                        || frozen.c105_basket_carrier_purchase != plan.c105_basket_carrier_purchase
                        || frozen.e149_midnight_fence_building != plan.e149_midnight_fence_building
                        || frozen.b165_grain_fields != plan.b165_grain_fields
                        || frozen.e110_deposit_wood != plan.e110_deposit_wood
                        || frozen.e134_store_crop != plan.e134_store_crop
                        || frozen.e134_store_newborn != plan.e134_store_newborn
                        || frozen.e058_skip_field_and_breeding != plan.e058_skip_field_and_breeding
                    {
                        return Err("feeding cannot change already resolved field choices".into());
                    }
                }
                self.finish_harvest_feeding(plans, &state.c063_field_cell)?;
                // This checkpoint must be loadable. Validate the printed-card
                // scores independently of earned bonus points, including a
                // paid C063 exchange from the already resolved field choices.
                self.cards
                    .validate_card_points(&self.card_set, &self.public.players)?;
                self.pause_harvest_replan(
                    owner,
                    PendingKind::HarvestBreedingPlans,
                    HarvestReplanContinuation {
                        feeding: plans.clone(),
                        ..state
                    },
                )
            }
            PendingResolution::HarvestBreedingPlans { plans } => {
                if plans.len() != seats {
                    return Err("breeding plan count mismatch".into());
                }
                self.run_harvest_from_stage(
                    HarvestSubStage::FeedingPhaseAfterFeed,
                    &state.feeding,
                    plans,
                    Some(state.c063_field_cell),
                    false,
                )?;
                self.finish_harvest_resume()
            }
            _ => Err("harvest needs a feeding or breeding plan".into()),
        }
    }

    fn advance_existing_harvest_offer(
        &mut self,
        cont: &mut crate::harvest_window_and_adjacency::HarvestWindowContinuation,
    ) -> Option<crate::pending::Transition> {
        while !cont.remaining_offers.is_empty() {
            let next_offer = cont.remaining_offers.remove(0);
            // If an earlier breeding-phase sow (e.g. C071) already filled the
            // last empty field or spent the last seed, skip a queued D115
            // offer that now has no legal sow target instead of pausing with
            // zero options.
            if next_offer.offer.card_id == "D115"
                && self
                    .public
                    .players
                    .get(next_offer.offer.player)
                    .is_some_and(|p| {
                        crate::cards::per_card_generated::d115::sow_options(p).is_empty()
                    })
            {
                continue;
            }
            let decision_id = cont.next_decision_id.max(1);
            cont.next_decision_id = decision_id.saturating_add(1);
            if matches!(
                cont.paused_stage,
                crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhaseAfterFields
                    | crate::harvest_window_and_adjacency::HarvestSubStage::PostHarvestPurchase
            ) || next_offer.offer.follow_up == Some(
                    crate::harvest_window_and_adjacency::HarvestFollowUpAction::FinalBonusPointExchange
                )
                || next_offer.offer.card_id == "D132"
                || next_offer.offer.card_id == "C099"
                || next_offer.offer.card_id == "C071"
                || next_offer.offer.card_id == "D115"
            {
                self.next_decision_id = cont.next_decision_id;
            }
            let decision =
                crate::harvest_window_and_adjacency::build_harvest_window_pending_decision(
                    self,
                    &next_offer,
                    cont.clone(),
                    decision_id,
                );
            self.pending = Some(decision.clone());
            return Some(crate::pending::Transition::Paused(Box::new(decision)));
        }
        None
    }

    /// Finish every existing post-field choice before requesting manual feeding.
    pub(crate) fn continue_night_school_field_bonuses(
        &mut self,
        mut cont: crate::harvest_window_and_adjacency::HarvestWindowContinuation,
    ) -> Result<crate::pending::Transition> {
        use crate::harvest_window_and_adjacency::HarvestSubStage;
        if cont.round != self.public.round
            || cont.paused_stage != HarvestSubStage::FieldPhaseAfterFields
        {
            return Err("Night-School Student field choices have the wrong harvest timing".into());
        }
        if let Some(next) = self.advance_existing_harvest_offer(&mut cont) {
            return Ok(next);
        }
        self.begin_harvest_replan(0, cont)
    }

    pub(crate) fn resume_harvest_window(
        &mut self,
        mut cont: crate::harvest_window_and_adjacency::HarvestWindowContinuation,
    ) -> std::result::Result<crate::pending::Transition, String> {
        if let Some(next) = self.advance_existing_harvest_offer(&mut cont) {
            return Ok(next);
        }
        self.run_harvest_from_stage(
            cont.paused_stage,
            &cont.feeding,
            &cont.breeding,
            Some(cont.c063_field_cell),
            true,
        )?;
        self.finish_harvest_resume()
    }

    fn finish_harvest_resume(&mut self) -> Result<crate::pending::Transition> {
        if let Some(decision) = self.pending.as_ref() {
            return Ok(crate::pending::Transition::Paused(Box::new(
                decision.clone(),
            )));
        }
        // A029 ビールベンチ: a card-declared optional payment at the RoundEnd
        // stage pauses here; the pause propagates and the resolution finishes
        // the round tail via `finish_round_end_after_pause`.
        let round_end = self.run_post_harvest_round_end_stage()?;
        if matches!(round_end, crate::pending::Transition::Paused(_)) {
            return Ok(round_end);
        }
        if self.card_set.enabled() {
            self.dispatch_round_end()?;
        }
        if self.public.round == 14 {
            self.public.finished = true;
        } else {
            self.start_round()?;
        }
        Ok(self
            .pending
            .as_ref()
            .map(|p| crate::pending::Transition::Paused(Box::new(p.clone())))
            .unwrap_or(crate::pending::Transition::Completed))
    }
}
pub(crate) fn asset_value_is_played(set: &crate::cards::CardSet, player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == "B082")
        && set.definition("B082").is_some_and(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::AfterHarvestOptionalPurchase
                )
            })
        })
}

pub(crate) fn asset_value_choices(
    supply: &crate::model::Supply,
) -> Vec<crate::harvest_and_trigger_ops::AssetValuePurchase> {
    crate::harvest_and_trigger_ops::AssetValuePurchase::ALL
        .into_iter()
        .filter(|choice| {
            supply.get(Good::Food) >= choice.food_cost() && supply.get(choice.good()) < u32::MAX
        })
        .collect()
}

fn use_food(p: &mut Player, owed: &mut u32, created: u32) {
    let spent = created.min(*owed);
    *owed -= spent;
    p.supply.food += created - spent;
}
fn animal_food(p: &Player, animal: Animal) -> Option<u32> {
    if p.improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 3,
            Animal::Cattle => 4,
        })
    } else if p
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
    {
        Some(match animal {
            Animal::Sheep => 2,
            Animal::Boar => 2,
            Animal::Cattle => 3,
        })
    } else {
        None
    }
}
fn feed_animals(
    p: &mut Player,
    owed: &mut u32,
    species: Animal,
    preserve_pair: bool,
    c062_used: &mut u32,
) {
    if *owed == 0 {
        return;
    }
    let food = match animal_food(p, species) {
        Some(v) => v,
        None => return,
    };
    // D056 屠畜場 (Fatstock Stretcher): slaughtering a sheep or wild boar
    // through the cooking improvement yields 1 additional food per animal.
    // The bonus joins the conversion yield, so it can also cover the
    // remaining meals (BGA commentary: a fireplace cooks a sheep into 3 food).
    let food = food + crate::d_round_and_cooking_ops::slaughterhouse_bonus_per_animal(p, species);
    // E085 皮なめし職人 (Master Tanner): each boar/cattle-to-food conversion
    // lets the owner place 1 of that food on this card. The allowance is
    // resolved once per call (rooms cannot change while feeding); each
    // conversion site below reserves 1 food from the yield while it lasts
    // (「その食料のうち1つをこのカードの上に置いてもよい」), so a conversion whose
    // whole yield pays meals still places the card food first. The printed
    // 「〜置いてもよい」 is resolved as: place while the card's food is still below
    // the owner's physical room count (placements at or above the threshold
    // have no printed effect; the threshold is re-reached after building more
    // rooms — the BGA wiki reading).
    let mut e085_allowance =
        crate::d_round_and_cooking_ops::e085_placement_allowance(p, species, u32::MAX);
    let initially_removable =
        p.animal_count(species)
            .saturating_sub(if preserve_pair { 2 } else { 0 });
    let mut removable = initially_removable;
    // C062 調理場の拡張: the first animal cooked through each cooking
    // improvement this harvest yields its base rate a second time. The
    // extra joins the yield before the owed split, like the D056 bonus.
    // E085 still reserves 1 food from the base yield only, so the C062
    // extra is paid after the base loop from the converted-animal count.
    // Precomputed before the mutable loops borrow p: per-conversion
    // C062 doubling below cannot re-read played_cards/improvements.
    let c062_slots = crate::c_cooking_and_bundle_ops::c062_doubling_slots(p);
    let c062_base_food = food;
    // Slots are consumed immediately per conversion below (no
    // post-loop batch), so the extra yield can stop later conversions.
    for holding in &mut p.card_animal_holdings {
        if *owed == 0 || removable == 0 {
            break;
        }
        while *owed > 0 && removable > 0 {
            let Some(position) = holding.animals.iter().position(|a| *a == species) else {
                break;
            };
            holding.animals.remove(position);
            removable -= 1;
            // E085: 1 of the yield goes onto the card while the allowance lasts.
            let e085_placed = u32::from(e085_allowance > 0);
            e085_allowance -= e085_placed;
            p.e085_food_on_card += e085_placed;
            let yield_food = food - e085_placed;
            let spent = (*owed).min(yield_food);
            *owed -= spent;
            p.supply.food += yield_food - spent;
            // C062: consume an unused slot immediately for this
            // conversion, so the extra base yield joins this yield
            // before the next conversion is considered.
            if *c062_used < c062_slots {
                *c062_used += 1;
                let spent_extra = (*owed).min(c062_base_food);
                *owed -= spent_extra;
                p.supply.food += c062_base_food - spent_extra;
            }
        }
    }
    for pasture in &mut p.pastures {
        if *owed == 0 || removable == 0 {
            break;
        }
        if pasture.animal == Some(species) {
            while *owed > 0 && removable > 0 && pasture.quantity > 0 {
                pasture.quantity -= 1;
                removable -= 1;
                // E085: 1 of the yield goes onto the card while the allowance lasts.
                let e085_placed = u32::from(e085_allowance > 0);
                e085_allowance -= e085_placed;
                p.e085_food_on_card += e085_placed;
                let yield_food = food - e085_placed;
                let spent = (*owed).min(yield_food);
                *owed -= spent;
                p.supply.food += yield_food - spent;
                // C062: consume an unused slot immediately for this
                // conversion, so the extra base yield joins this yield
                // before the next conversion is considered.
                if *c062_used < c062_slots {
                    *c062_used += 1;
                    let spent_extra = (*owed).min(c062_base_food);
                    *owed -= spent_extra;
                    p.supply.food += c062_base_food - spent_extra;
                }
            }
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
        }
    }
    if *owed > 0 && removable > 0 && p.pet == Some(species) {
        p.pet = None;
        removable -= 1;
        // E085: 1 of the yield goes onto the card while the allowance lasts.
        let e085_placed = u32::from(e085_allowance > 0);
        e085_allowance -= e085_placed;
        p.e085_food_on_card += e085_placed;
        use_food(p, owed, food - e085_placed);
        if *c062_used < c062_slots {
            *c062_used += 1;
            let spent_extra = (*owed).min(c062_base_food);
            *owed -= spent_extra;
            p.supply.food += c062_base_food - spent_extra;
        }
    }
    for stable in &mut p.farm {
        if *owed == 0 || removable == 0 {
            break;
        }
        if stable.stable_animal == Some(species) {
            stable.stable_animal = None;
            removable -= 1;
            // E085: 1 of the yield goes onto the card while the allowance lasts.
            let e085_placed = u32::from(e085_allowance > 0);
            e085_allowance -= e085_placed;
            p.e085_food_on_card += e085_placed;
            let yield_food = food - e085_placed;
            let spent = (*owed).min(yield_food);
            *owed -= spent;
            p.supply.food += yield_food - spent;
            // C062: consume an unused slot immediately for this
            // conversion, so the extra base yield joins this yield
            // before the next conversion is considered.
            if *c062_used < c062_slots {
                *c062_used += 1;
                let spent_extra = (*owed).min(c062_base_food);
                *owed -= spent_extra;
                p.supply.food += c062_base_food - spent_extra;
            }
        }
    }
    // D036 counts an actual feeding conversion, not a skipped priority or discard.
    if species == Animal::Sheep && removable < initially_removable {
        p.sheep_converted_to_food = true;
    }
}
fn feed(p: &mut Player, plan: &FeedingPlan) -> Result<()> {
    plan.validate()?;
    // E159 老いた守銭奴 (Old Miser): each family member needs 1 less food
    // (adults 2→1, newborns 1→0). The discounted owed amount is computed
    // once before the priority passes so preserved breeding pairs and the
    // extra-crafting pass reuse the same figure.
    let adult_cost = 2u32.saturating_sub(p.feeding_discount_per_person);
    // E030 子供のおもちゃ (Child's Toy): each newborn requires 2 food instead
    // of 1 while the card is played (ledger card_text 「…食料1ではなく食料2が
    // 必要となる」). The shared per-person discount still reduces the
    // EFFECTIVE newborn requirement, so the base is inflated before the
    // discount is subtracted (see the ops helper).
    let newborn_cost = crate::housing_family_exceptions_ops::e030_newborn_feeding_cost(
        p.played_cards.iter().any(|id| id == "E030"),
        p.feeding_discount_per_person,
    );
    let mut owed = (p.family - p.newborns) as u32 * adult_cost + p.newborns as u32 * newborn_cost;
    let mut used_workshops = BTreeSet::new();
    // C053 三つ足やかん (Gypsy's Crock): snapshot the convertible stocks so
    // the goods converted through the cooking improvement during this
    // feeding (fireplace-rate vegetables and slaughtered animals) can be
    // settled as one simultaneous batch after the priority passes below.
    // (Vegetables and animals only ever decrease inside `feed`.)
    let vegetables_at_feed_start = p.supply.vegetable;
    let sheep_at_feed_start = p.animal_count(Animal::Sheep);
    let boar_at_feed_start = p.animal_count(Animal::Boar);
    let cattle_at_feed_start = p.animal_count(Animal::Cattle);
    // C062 調理場の拡張: improvement slots already doubled this feeding
    // phase, shared between the vegetable pass and every animal pass.
    let mut c062_used: u32 = 0;

    for source in &plan.priorities {
        if owed == 0 {
            break;
        }
        match source {
            FeedSource::StoredFood => {
                let n = owed.min(p.supply.food);
                owed -= n;
                p.supply.food -= n;
            }
            FeedSource::Joinery | FeedSource::Pottery | FeedSource::Basketry => {
                let (card, good, yield_food) = match source {
                    FeedSource::Joinery => (Improvement::Joinery, Good::Wood, 2),
                    FeedSource::Pottery => (Improvement::Pottery, Good::Clay, 2),
                    _ => (Improvement::Basketry, Good::Reed, 3),
                };
                if p.improvements.contains(&card) && p.supply.get(good) > 0 {
                    p.supply.pay(good, 1)?;
                    use_food(p, &mut owed, yield_food);
                    used_workshops.insert(card);
                }
            }
            FeedSource::Vegetables => {
                let value = if p
                    .improvements
                    .iter()
                    .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
                {
                    3
                } else if p
                    .improvements
                    .iter()
                    .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3))
                {
                    2
                } else {
                    1
                };
                while owed > 0 && p.supply.vegetable > 0 {
                    p.supply.vegetable -= 1;
                    use_food(p, &mut owed, value);
                    // C062 調理場の拡張: the first vegetable converted through
                    // each cooking improvement this harvest yields its base
                    // rate a second time. Only a cooking rate (>1) counts, so
                    // a raw 1:1 vegetable conversion never doubles.
                    if value > 1 {
                        let extra = crate::c_cooking_and_bundle_ops::c062_doubled_food(
                            p, 1, c062_used, value,
                        );
                        if extra > 0 {
                            c062_used += extra / value;
                        }
                        use_food(p, &mut owed, extra);
                    }
                }
            }
            FeedSource::Grain => {
                while owed > 0 && p.supply.grain > 0 {
                    p.supply.grain -= 1;
                    owed -= 1;
                }
            }
            FeedSource::Sheep => feed_animals(
                p,
                &mut owed,
                Animal::Sheep,
                plan.preserve_pairs_first,
                &mut c062_used,
            ),
            FeedSource::Boar => feed_animals(
                p,
                &mut owed,
                Animal::Boar,
                plan.preserve_pairs_first,
                &mut c062_used,
            ),
            FeedSource::Cattle => feed_animals(
                p,
                &mut owed,
                Animal::Cattle,
                plan.preserve_pairs_first,
                &mut c062_used,
            ),
        }
    }
    if owed > 0 && plan.preserve_pairs_first {
        // Do not take begging markers while edible livestock still exists.
        for source in &plan.priorities {
            match source {
                FeedSource::Sheep => {
                    feed_animals(p, &mut owed, Animal::Sheep, false, &mut c062_used)
                }
                FeedSource::Boar => feed_animals(p, &mut owed, Animal::Boar, false, &mut c062_used),
                FeedSource::Cattle => {
                    feed_animals(p, &mut owed, Animal::Cattle, false, &mut c062_used)
                }
                _ => (),
            }
        }
    }
    // C053 三つ足やかん: 1 additional food per pair of goods converted
    // through the cooking improvement during this feeding joins the feeding
    // yield, so it can also cover a remaining meal (the D056 feeding
    // pattern). Raw conversions and workshop processing never counted
    // toward the batch.
    let crock_bonus = crate::d_round_and_cooking_ops::gypsy_crock_feeding_bonus(
        p,
        vegetables_at_feed_start,
        sheep_at_feed_start,
        boar_at_feed_start,
        cattle_at_feed_start,
    );
    if crock_bonus > 0 {
        use_food(p, &mut owed, crock_bonus);
    }
    // A workshop may process one resource per harvest whether or not the
    // family still needs feeding. It may not process a second time.
    // The feeding phase is complete for this player: cards whose capacity
    // counts completed feeding phases (A148, B086) grow by one.
    p.feeding_phases_completed += 1;
    for card in &plan.extra_crafting {
        if used_workshops.contains(card) || !p.improvements.contains(card) {
            return Err("craft workshop not owned or already used this harvest".into());
        }
        let (good, produced) = match card {
            Improvement::Joinery => (Good::Wood, 2),
            Improvement::Pottery => (Good::Clay, 2),
            Improvement::Basketry => (Good::Reed, 3),
            _ => return Err("invalid craft workshop".into()),
        };
        p.supply.pay(good, 1)?;
        use_food(p, &mut owed, produced);
        used_workshops.insert(*card);
    }
    // E091 is an optional owner decision after actual Joinery use, not
    // merely ownership of the workshop. Charge the printed payment and
    // any C037 tile cost before applying exactly the selected legal site.
    if let Some(cell) = plan.e091_plow {
        if !used_workshops.contains(&Improvement::Joinery)
            || !p.played_cards.iter().any(|card_id| card_id == "E091")
        {
            return Err("E091 requires the owner to use Joinery this harvest".into());
        }
        let mut chosen = p.clone();
        chosen.supply.pay(Good::Food, 1)?;
        if !crate::sow_hooks::valid_plow_sites_for_player(&chosen).contains(&cell) {
            return Err("E091 requires an affordable legal plow cell".into());
        }
        chosen.pay_field_tile_food_cost()?;
        chosen.farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        crate::field_sow_special_ops::dispatch_field_gained(
            &mut chosen,
            crate::field_sow_special_ops::FieldGainedEvent {
                source: crate::field_sow_special_ops::FieldGainSource::Other,
                fields_gained: 1,
            },
        );
        *p = chosen;
    }
    p.begging += owed;
    Ok(())
}

pub(crate) fn apply_automatic_feeding_gains(player: &mut Player, definitions: &[CardDefinition]) {
    for id in &player.played_cards {
        let Some(card) = definitions.iter().find(|card| card.id == *id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::HarvestFeedingGain {
                good: Some(good),
                amount,
            } = effect
            {
                player.supply.gain(*good, *amount);
            }
            if let CardEffect::HarvestFeedingGainIfHouse {
                good,
                clay_amount,
                stone_amount,
            } = effect
            {
                let amount = match player.house {
                    House::Clay => *clay_amount,
                    House::Stone => *stone_amount,
                    House::Wood => 0,
                };
                player.supply.gain(*good, amount);
            }
        }
    }
}

/// D076 生活保護 (Social Benefits): immediately after each player's harvest
/// feeding phase (before breeding), if the owner has no food
/// (`supply.food == 0`), grant each `(good, amount)` from
/// `CardEffect::HarvestFeedingEndGainIfNoFood`.
///
/// Evaluated after feeding costs (including optional exchanges, extra crafting,
/// E091 plow, and begging markers) settle, and before breeding. A harvest
/// skipped by `C108 居候` (`c108_next_harvest_skip.armed`) has no feeding phase
/// for that owner and never fires. Checked addition per good prevents silent
/// overflow, matching `safe_gain`.
pub(crate) fn apply_post_feeding_reliefs(
    players: &mut [Player],
    definitions: &[CardDefinition],
) -> Result<()> {
    if definitions.is_empty() {
        return Ok(());
    }
    for player in players.iter_mut() {
        if player.c108_next_harvest_skip.armed || player.supply.food != 0 {
            continue;
        }
        let mut grants: Vec<(Good, u32)> = Vec::new();
        for card_id in &player.played_cards {
            let Some(card) = definitions.iter().find(|def| def.id == *card_id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::HarvestFeedingEndGainIfNoFood { gains } = effect {
                    grants.extend(gains.iter().copied());
                }
            }
        }
        if grants.is_empty() {
            continue;
        }
        let mut next_supply = player.supply.clone();
        for (good, amount) in grants {
            let next = next_supply
                .get(good)
                .checked_add(amount)
                .ok_or("card resource overflow")?;
            next_supply.set(good, next);
        }
        player.supply = next_supply;
    }
    Ok(())
}

/// Resolve the feeding-phase effects granted during this harvest: automatic
/// gains (D012) and the owner-chosen exchanges (A062, C055, C059, C063,
/// D062, D084). Called from [`Game::harvest`] before [`feed`] so converted
/// food can cover the feeding cost.
///
/// Every choice is plan-driven and best-effort: a choice for a card the
/// player does not own, or that the player cannot afford, resolves to
/// nothing (spec tests A062-not-enough / D062-not-enough). `c063_field_cell`
/// is produced by the start-of-field-phase pass in [`Game::harvest`], which
/// secures 1 grain from a standing grain field before the fields yield.
/// For C063 indivisible exchange: if supply grain is unavailable, the field
/// grain is restored using the stored cell index on the current player.
/// A059 じゃがいも畝立て機 (Potato Ridger): shared harvest-conversion
/// foundation (#591) applied right after the field phase of each harvest
/// that granted the owner at least one vegetable (「野菜1以上を収穫する
/// たびに」). Stock below 3 vegetables does nothing, exactly 3 makes the
/// exchange optional (`FeedingPlan::a059_exchange` opt-in, decided at the
/// pre-harvest feeding plan like the A062/C055/C059/A118 family), and 4+
/// makes it mandatory. The transfer amounts come from the card's dormant
/// `HarvestFieldOptionalExchange` marker so the definition stays the
/// vocabulary-level source of truth; best-effort like the family (an
/// unaffordable exchange resolves to nothing).
pub(crate) fn apply_a059_potato_ridger_after_fields(
    players: &mut [Player],
    harvested_vegetables: &[u32],
    plans: &[FeedingPlan],
    card_definitions: &[CardDefinition],
) -> Result<()> {
    for (id, player) in players.iter_mut().enumerate() {
        // C108 居候: the skipped harvest has no field phase, so the
        // post-field window never opens for the owner.
        // E058 昼どきのビール: the owner's field phase is skipped, so no
        // vegetables are harvested and the post-field window never opens.
        if player.c108_next_harvest_skip.armed
            || plans
                .get(id)
                .is_some_and(|plan| plan.e058_skip_field_and_breeding)
            || !player.played_cards.iter().any(|c| c == "A059")
        {
            continue;
        }
        let Some((cost_good, cost_amount, gain_good, gain_amount)) = card_definitions
            .iter()
            .find(|definition| definition.id == "A059")
            .and_then(|definition| {
                definition.effects.iter().find_map(|effect| match effect {
                    CardEffect::HarvestFieldOptionalExchange {
                        cost,
                        cost_amount,
                        gain,
                        gain_amount,
                    } => Some((*cost, *cost_amount, *gain, *gain_amount)),
                    _ => None,
                })
            })
        else {
            continue;
        };
        let execute = match crate::harvest_conversion_ops::evaluate_a059_potato_ridger(
            harvested_vegetables.get(id).copied().unwrap_or(0),
            player.supply.get(Good::Vegetable),
        ) {
            crate::harvest_conversion_ops::PotatoRidgerDecision::NotEligible => false,
            crate::harvest_conversion_ops::PotatoRidgerDecision::Optional { .. } => {
                plans.get(id).is_some_and(|plan| plan.a059_exchange)
            }
            crate::harvest_conversion_ops::PotatoRidgerDecision::Mandatory { .. } => true,
        };
        if !execute || player.supply.get(cost_good) < cost_amount {
            continue;
        }
        player.supply.pay(cost_good, cost_amount)?;
        player.supply.gain(gain_good, gain_amount);
    }
    Ok(())
}

/// D062's single linked grain/food choice, shared by live feeding and preview.
/// Preserve the existing best-effort ownership and affordability rule.
fn apply_d062_feeding_exchange(player: &mut Player, plan: &FeedingPlan) -> Result<()> {
    if plan.d062_grain >= 2
        && player.played_cards.iter().any(|id| id == "D062")
        && player.supply.grain >= plan.d062_grain
    {
        let food = match plan.d062_grain {
            2 => 3,
            3 => 6,
            4 => 9,
            _ => return Err("d062_grain is validated to 0/2/3/4".into()),
        };
        let next = player
            .supply
            .food
            .checked_add(food)
            .ok_or("food overflow")?;
        player.supply.grain -= plan.d062_grain;
        player.supply.food = next;
    }
    Ok(())
}

/// Shared optional vegetable-to-food exchange for C059/C109. Keep each
/// printed source separate and preserve their original order in live feeding.
fn apply_vegetable_feeding_exchange(
    player: &mut Player,
    selected: bool,
    card_id: &str,
) -> Result<()> {
    if selected
        && player.played_cards.iter().any(|id| id == card_id)
        && player.supply.vegetable >= 1
    {
        let food = player.supply.food.checked_add(5).ok_or("food overflow")?;
        player.supply.vegetable -= 1;
        player.supply.food = food;
    }
    Ok(())
}

/// D108's printed optional exchange, shared by real feeding and its Web
/// projection. The existing best-effort affordability/ownership rule remains.
fn apply_d108_feeding_exchange(player: &mut Player, plan: &FeedingPlan) -> Result<()> {
    if plan.d108_exchange
        && player.played_cards.iter().any(|id| id == "D108")
        && player.supply.stone >= 1
    {
        let food = player.supply.food.checked_add(3).ok_or("food overflow")?;
        player.supply.stone -= 1;
        player.supply.food = food;
    }
    Ok(())
}

fn execute_harvest_feeding_exchanges(
    players: &mut [Player],
    plans: &[FeedingPlan],
    c063_field_cell: &[Option<usize>],
    card_definitions: &[CardDefinition],
) -> Result<()> {
    for (id, (player, plan)) in players.iter_mut().zip(plans.iter()).enumerate() {
        let owns =
            |card_id: &str, played_cards: &[String]| played_cards.iter().any(|c| c == card_id);
        // C108 居候: the owner skips the whole harvest (field, feeding, and
        // breeding phases), so the feeding phase's automatic gains and
        // optional exchanges must not resolve for them.
        if player.c108_next_harvest_skip.armed {
            continue;
        }
        apply_automatic_feeding_gains(player, card_definitions);

        // A062 樽詰ビール (Beer Keg): exchange n grain (1..=3) for exactly
        // 3 food and n - 1 bonus points.
        if plan.a062_grain > 0
            && owns("A062", &player.played_cards)
            && player.supply.grain >= plan.a062_grain
        {
            let n = plan.a062_grain;
            player.supply.grain -= n;
            player.supply.food = player.supply.food.checked_add(3).ok_or("food overflow")?;
            player.bonus_points = player
                .bonus_points
                .checked_add(i32::try_from(n - 1).map_err(|_| "points overflow")?)
                .ok_or("points overflow")?;
        }

        // C055 アトリエ (Studio): exactly one of wood/clay -> 2 food or
        // stone -> 3 food.
        if let Some(good) = plan.c055_convert {
            if owns("C055", &player.played_cards) && player.supply.get(good) >= 1 {
                player.supply.pay(good, 1)?;
                let food = match good {
                    Good::Wood | Good::Clay => 2,
                    Good::Stone => 3,
                    _ => unreachable!("c055_convert is validated to wood/clay/stone"),
                };
                player.supply.food = player
                    .supply
                    .food
                    .checked_add(food)
                    .ok_or("food overflow")?;
            }
        }

        // C059 シュナップス蒸留所 (Schnapps Distillery): cook 1 vegetable
        // into 5 food.
        apply_vegetable_feeding_exchange(player, plan.c059_cook, "C059")?;

        // C063 クラフトビール醸造所 (Craft Brewery): 1 grain from supply
        // plus the field grain secured at the start of the field phase ->
        // 4 food and 2 bonus points. Indivisible exchange: both grains must
        // be available, otherwise the field grain is restored.
        if plan.c063_brew && owns("C063", &player.played_cards) {
            if let Some(cell_idx) = c063_field_cell[id] {
                if player.supply.grain >= 1 {
                    // Both grains available: consume supply grain, grant rewards
                    player.supply.grain -= 1;
                    player.supply.food =
                        player.supply.food.checked_add(4).ok_or("food overflow")?;
                    player.bonus_points = player
                        .bonus_points
                        .checked_add(2)
                        .ok_or("points overflow")?;
                } else {
                    // Supply grain unavailable: restore field grain (indivisible exchange fails).
                    // The field phase may have cleared the crop to `None` when the secured grain
                    // was the last one on the field; restore it so the exchange is truly
                    // "both or neither".
                    if let Some(cell) = player.farm.get_mut(cell_idx) {
                        match cell.tile {
                            Tile::Field {
                                crop: Some(Crop::Grain),
                                mut remaining,
                            } => {
                                remaining += 1;
                                cell.tile = Tile::Field {
                                    crop: Some(Crop::Grain),
                                    remaining,
                                };
                            }
                            Tile::Field {
                                crop: None,
                                remaining: 0,
                            } => {
                                cell.tile = Tile::Field {
                                    crop: Some(Crop::Grain),
                                    remaining: 1,
                                };
                            }
                            _ => {}
                        }
                    }
                }
            }
        }

        apply_d062_feeding_exchange(player, plan)?;

        // D084 飼料ペレット (Feed Pellets): convert 1 vegetable into 1
        // animal of a type already owned, placed into an existing pasture
        // or stable with room.
        if let Some(animal) = plan.d084_animal {
            if owns("D084", &player.played_cards)
                && player.supply.vegetable >= 1
                && player.animal_count(animal) > 0
                && place_one_animal(player, animal)
            {
                player.supply.vegetable -= 1;
            }
        }

        // E153 石の彫刻家 (Stone Sculptor): exchange exactly 1 stone for
        // 1 food and 1 bonus point, at most once per harvest and only when
        // the owner actually holds the stone (best-effort: an unaffordable
        // request resolves to nothing, never a partial payment). The bonus
        // point lands on `bonus_points`, the ledger `score.rs` reports as
        // its own `bonus_points` category rather than in `cards`.
        if plan.e153_stone_exchange
            && owns("E153", &player.played_cards)
            && player.supply.stone >= 1
        {
            player.supply.stone -= 1;
            player.supply.food = player.supply.food.checked_add(1).ok_or("food overflow")?;
            player.bonus_points = player
                .bonus_points
                .checked_add(1)
                .ok_or("bonus points overflow")?;
        }

        // E039 絵筆 (Paintbrush): turn exactly 1 clay into 2 food or 1
        // bonus point, at most once per harvest and only when the owner
        // actually holds the clay (best-effort: an unaffordable or declined
        // request resolves to nothing, never a partial payment). The
        // conversion itself lives in
        // `threshold_and_cache_ops::apply_e039_paintbrush_harvest`; a bonus
        // point lands on `bonus_points` like the sibling E153 exchange. Runs
        // in the feeding phase before the meal payment, so the food branch
        // can feed the family.
        if plan.e039_paintbrush != crate::threshold_and_cache_ops::PaintbrushChoice::Skip
            && owns("E039", &player.played_cards)
            && player.supply.clay >= 1
        {
            let outcome = crate::threshold_and_cache_ops::apply_e039_paintbrush_harvest(
                plan.e039_paintbrush,
                &mut player.supply,
            )?;
            player.bonus_points = player
                .bonus_points
                .checked_add(outcome.bonus_points_gained)
                .ok_or("bonus points overflow")?;
        }

        // C109 シュナップス蒸留者 (Schnapps Distiller): cook 1 vegetable
        // into 5 food.
        apply_vegetable_feeding_exchange(player, plan.c109_cook, "C109")?;

        apply_d108_feeding_exchange(player, plan)?;

        // C049 ビール屋台 (Beer Stall): for each empty unfenced stable,
        // optionally convert 1 grain into 5 food. The plan carries the
        // requested count; execution clamps at the actual number of
        // unfenced empty stables counted by `c049_unfenced_empty_stables`
        // (the same predicate the Web feeding hint quotes). Best-effort: a
        // request that exceeds available grain or unfenced empty stables
        // resolves to the affordable count rather than aborting the
        // harvest.
        if plan.c049_buys > 0 && owns("C049", &player.played_cards) {
            let unfenced_empty = c049_unfenced_empty_stables(player);
            let conversions = plan.c049_buys.min(unfenced_empty).min(player.supply.grain);
            if conversions > 0 {
                player.supply.grain -= conversions;
                player.supply.food = player
                    .supply
                    .food
                    .checked_add(conversions * 5)
                    .ok_or("food overflow")?;
            }
        }
    }
    Ok(())
}

/// C139's feeding choice is present only for its actual played exchange and
/// an active feeding phase. Zero available reed is still a valid quote (the
/// player may obtain reed from an earlier selected harvest-start exchange).
pub(crate) fn c139_feeding_units_available(player: &Player, card_set: &CardSet) -> Option<u32> {
    let has_card = player.played_cards.iter().any(|id| id == "C139");
    if player.c108_next_harvest_skip.armed || !has_card {
        return None;
    }
    let card = card_set.definition("C139")?;
    card.effects
        .iter()
        .any(|effect| match effect {
            CardEffect::HarvestFeedingOptionalExchange { options } => {
                options.iter().any(|option| {
                    option.give.as_slice() == [(Good::Reed, 1)]
                        && !option.take_field_grain
                        && option.receive_food == 2
                        && option.receive_points == 0
                        && !option.receive_animal
                })
            }
            _ => false,
        })
        .then_some(player.supply.reed)
}

/// The repeated voluntary C139 exchange is the last explicit conversion
/// before paying for meals, so earlier actual C105 gains and E109 purchases
/// are reflected in its available reed. No partial payment or silent clamp.
fn apply_c139_feeding_conversions(
    players: &mut [Player],
    plans: &[FeedingPlan],
    card_set: &CardSet,
) -> Result<()> {
    for (player, plan) in players.iter().zip(plans) {
        let units = plan.c139_reed_units;
        if units == 0 {
            continue;
        }
        let available = c139_feeding_units_available(player, card_set)
            .ok_or("C139 conversion requires the owner's played card and a feeding phase")?;
        if units > available {
            return Err("C139 conversion exceeds available reed".into());
        }
        let food = units.checked_mul(2).ok_or("C139 food overflow")?;
        player
            .supply
            .food
            .checked_add(food)
            .ok_or("C139 food overflow")?;
    }
    for (player, plan) in players.iter_mut().zip(plans) {
        if plan.c139_reed_units > 0 {
            crate::anytime_free_action_ops::apply_basketmakers_wife_conversion(
                &mut player.supply,
                plan.c139_reed_units,
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod c139_feeding_tests {
    use super::*;

    #[test]
    fn c139_feeding_choice_checks_ownership_skip_amount_and_exact_payment() {
        let set = crate::cards::card_set_for_game(3, true);
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("C139".into());
        owner.supply.reed = 3;
        owner.supply.food = 2;
        let mut other = Player::new(1, 0);
        other.supply.reed = 3;
        let mut players = vec![owner, other];
        let plan = FeedingPlan {
            c139_reed_units: 2,
            ..FeedingPlan::default()
        };
        assert_eq!(c139_feeding_units_available(&players[0], &set), Some(3));
        assert_eq!(c139_feeding_units_available(&players[1], &set), None);
        let before = players.clone();
        assert!(
            apply_c139_feeding_conversions(&mut players, &[plan.clone(), plan.clone()], &set)
                .is_err()
        );
        assert_eq!(players, before);
        apply_c139_feeding_conversions(&mut players, &[plan.clone(), FeedingPlan::default()], &set)
            .unwrap();
        assert_eq!(players[0].supply.reed, 1);
        assert_eq!(players[0].supply.food, 6);
        assert_eq!(players[1], before[1]);
        let after = players.clone();
        assert!(apply_c139_feeding_conversions(
            &mut players,
            &[plan.clone(), FeedingPlan::default()],
            &set,
        )
        .is_err());
        assert_eq!(players, after);
        players[0].c108_next_harvest_skip.armed = true;
        let skipped = players.clone();
        assert!(apply_c139_feeding_conversions(
            &mut players,
            &[plan, FeedingPlan::default()],
            &set
        )
        .is_err());
        assert_eq!(players, skipped);
        apply_c139_feeding_conversions(
            &mut players,
            &[FeedingPlan::default(), FeedingPlan::default()],
            &set,
        )
        .unwrap();
        assert_eq!(players, skipped);
    }
}

/// C049 ビール屋台 (Beer Stall): the number of stables that satisfy the
/// printed 「柵で囲まれていない空の厩」 unit — a built stable on an empty
/// farm cell that holds no animal. A fenced stable sits on a cell whose tile
/// became `Tile::Pasture`, so it is excluded; a field or room cell cannot
/// carry a stable at all, and `stable_animal` marks a stable in use. The
/// feeding executor above and the Web feeding hint
/// (`web::web_feeding_hints`, `c049_buys_max`) share this predicate so the
/// presented ceiling and the settled conversion cannot drift apart.
pub fn c049_unfenced_empty_stables(player: &Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|cell| {
            cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none()
        })
        .count() as u32
}

/// Plan-driven generic harvest SpendResource execution (`FeedingPlan::spend_choices`).
/// For every card with a `CardEffect::SpendResource` whose `trigger` matches
/// `expected`, the recorded `spend_choices[card_id]` option index is validated,
/// affordability-checked, and applied atomically. Missing or invalid indexes
/// decline (best-effort like the sibling plan-driven harvest exchanges), and a
/// card whose option became unaffordable between plan construction and
/// execution declines instead of failing the harvest.
fn execute_harvest_spend_resources(
    game: &mut Game,
    plans: &[FeedingPlan],
    expected: crate::cards::SpendResourceTrigger,
) -> Result<()> {
    if plans.is_empty() {
        return Ok(());
    }
    // Use indexes so the borrow of each definition ends before the actual
    // receipt is settled against the whole game (including growth listeners).
    for definition_index in 0..game.card_set.definitions.len() {
        let effect_count = game.card_set.definitions[definition_index].effects.len();
        for effect_index in 0..effect_count {
            for (player_index, plan) in plans.iter().enumerate() {
                let resolved = {
                    let definition = &game.card_set.definitions[definition_index];
                    let CardEffect::SpendResource {
                        trigger, options, ..
                    } = &definition.effects[effect_index]
                    else {
                        continue;
                    };
                    if *trigger != expected
                        || (plan.e058_skip_field_and_breeding
                            && expected == crate::cards::SpendResourceTrigger::HarvestFieldPhase)
                    {
                        continue;
                    }
                    let player = &game.public.players[player_index];
                    if player.c108_next_harvest_skip.armed
                        || !player.played_cards.contains(&definition.id)
                    {
                        continue;
                    }
                    let Some(&choice) = plan.spend_choices.get(definition.id.as_str()) else {
                        continue;
                    };
                    let Some(option) = options.get(choice) else {
                        continue;
                    };
                    let resolved = option.resolve(player, None);
                    if !resolved.is_affordable(player) {
                        continue;
                    }
                    resolved
                };
                let grain = resolved
                    .gain_goods
                    .iter()
                    .filter(|(good, _)| *good == Good::Grain)
                    .try_fold(0_u32, |sum, (_, amount)| {
                        sum.checked_add(*amount)
                            .ok_or("harvest grain receipt overflow")
                    })?;
                crate::card_events::apply_resolved_spend_option(
                    &mut game.public.players[player_index],
                    &resolved,
                    &game.card_set,
                )?;
                crate::card_events::settle_game_grain_receipt(
                    game,
                    player_index,
                    grain,
                    crate::trigger_phase::GainSource::CardEffect,
                )?;
            }
        }
    }
    Ok(())
}

/// Resolve C034 ナピアグラス培養機 (Elephantgrass Plant) immediately after
/// the harvest completes: the owner may exchange exactly 1 reed for 1 bonus
/// point. Plan-driven and best-effort like the sibling harvest exchanges:
/// a decline (default), a missing card, or an unaffordable request resolves
/// to nothing, never a partial payment. The bonus point lands on
/// `bonus_points`, the same earned-points ledger as the sibling E153
/// exchange, so `card_points` keeps equaling the printed-points sum.
pub(crate) fn apply_c034_post_harvest_exchange(
    players: &mut [Player],
    plans: &[FeedingPlan],
) -> Result<()> {
    for (player, plan) in players.iter_mut().zip(plans.iter()) {
        if !plan.c034_reed_exchange
            || !player.played_cards.iter().any(|card| card == "C034")
            || player.supply.reed < 1
        {
            continue;
        }
        let points =
            crate::harvest_exchange_ops::apply_napier_grass_post_harvest(&mut player.supply, true)?;
        let points = i32::try_from(points).map_err(|_| "bonus points overflow")?;
        player.bonus_points = player
            .bonus_points
            .checked_add(points)
            .ok_or("bonus points overflow")?;
    }
    Ok(())
}

/// Resolve A061 箕 (Winnowing Fan) after the field phase of each harvest: the
/// owner may exchange exactly 1 grain for 2 food when a bread-marked (baking)
/// improvement is in play. Plan-driven (`FeedingPlan::a061_bake`) and
/// best-effort like the sibling harvest exchanges: a decline, a missing card,
/// a missing definition parameter, no baking improvement, or no grain
/// resolves to nothing, never a partial payment.
///
/// Parameters come from the played card's `HarvestFieldOptionalExchange`
/// variant (the A118 樹木庭師 field-phase-exchange vocabulary) instead of
/// hardcoded values, so the vocabulary stays the source of truth. The
/// printed 「パンマーク進歩を使って」 gate reuses the engine's bake-action
/// predicate (`engine::can_bake_bread`: grain in supply plus the
/// fireplace/hearth/oven family — the same set the E067 穀物袋 handler
/// counts). The conversion is deliberately NOT routed through the
/// `engine::bake_bread*` helpers, so no `AfterBakeBread` trigger chain
/// fires: the printed 「これは「パンを焼く」アクションとみなさない」
/// (`harvest_conversion_ops` records the same `counts_as_bake_action =
/// false` metadata for this card).
pub(crate) fn a061_winnowing_fan_terms(player: &Player, card_set: &CardSet) -> Option<(u32, u32)> {
    if player.c108_next_harvest_skip.armed || !player.played_cards.iter().any(|card| card == "A061")
    {
        return None;
    }
    let (pay_grain, gain_food) = card_set.definition("A061").and_then(|def| {
        def.effects.iter().find_map(|effect| match effect {
            CardEffect::HarvestFieldOptionalExchange {
                cost,
                cost_amount,
                gain,
                gain_amount,
            } if *cost == Good::Grain && *gain == Good::Food => Some((*cost_amount, *gain_amount)),
            _ => None,
        })
    })?;
    (crate::engine::can_bake_registered(card_set, player) && player.supply.grain >= pay_grain)
        .then_some((pay_grain, gain_food))
}

fn apply_a061_winnowing_fan(
    players: &mut [Player],
    plans: &[FeedingPlan],
    card_set: &CardSet,
) -> Result<()> {
    for (player, plan) in players.iter_mut().zip(plans.iter()) {
        if !plan.a061_bake || plan.e058_skip_field_and_breeding {
            continue;
        }
        let Some((pay_grain, gain_food)) = a061_winnowing_fan_terms(player, card_set) else {
            continue;
        };
        player.supply.grain -= pay_grain;
        player.supply.food = player
            .supply
            .food
            .checked_add(gain_food)
            .ok_or("food overflow")?;
    }
    Ok(())
}

/// Resolve C107 (Baker) at the start of each harvest feeding phase.
fn apply_c107_baker(
    players: &mut [Player],
    plans: &[FeedingPlan],
    card_set: &CardSet,
) -> Result<()> {
    for (player, plan) in players.iter_mut().zip(plans.iter()) {
        if !plan.c107_bake_bread || player.c108_next_harvest_skip.armed {
            continue;
        }
        let owns = player.played_cards.iter().any(|id| {
            card_set.definition(id).is_some_and(|d| {
                d.effects
                    .iter()
                    .any(|e| matches!(e, CardEffect::HarvestFeedingBakeBread))
            })
        });
        if !owns || !crate::engine::can_bake_registered(card_set, player) {
            continue;
        }
        let _ = crate::engine::bake_registered_max(card_set, player);
    }
    Ok(())
}

/// Place one `animal` into the first pasture holding this species (or an
/// empty pasture) with free capacity, else into the first unfenced stable
/// with legal residual capacity (including the ordinary C089 single stable). Returns false when there is no room: the calling exchange
/// then resolves to nothing (no animal is taken).
/// D084 飼料ペレット (Feed Pellets): owned animal types whose exchange could
/// actually place one animal (a pasture or unfenced stable with room). The
/// Web feeding form offers only these legal choices.
pub(crate) fn d084_placeable_animals(player: &Player) -> Vec<Animal> {
    [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .into_iter()
        .filter(|&animal| {
            player.animal_count(animal) > 0 && place_one_animal(&mut player.clone(), animal)
        })
        .collect()
}

fn place_one_animal(player: &mut Player, animal: Animal) -> bool {
    let capacities: Vec<u32> = player
        .pastures
        .iter()
        .map(|past| player.pasture_capacity(past))
        .collect();
    for (i, past) in player.pastures.iter_mut().enumerate() {
        if past.quantity < capacities[i] && (past.animal == Some(animal) || past.animal.is_none()) {
            past.animal = Some(animal);
            past.quantity += 1;
            return true;
        }
    }
    if let Some(i) = (0..player.farm.len())
        .find(|&i| crate::breeding::normal_birth_stable_free_space(player, i, animal) > 0)
    {
        let cell = &mut player.farm[i];
        if cell.stable_animal == Some(animal) {
            cell.stable_extra += 1;
        } else {
            cell.stable_animal = Some(animal);
        }
        return true;
    }
    false
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod craft_option_tests;

#[cfg(test)]
mod harvest_feeding_tests;

pub(crate) fn e112_standing_grain_fields(player: &crate::model::Player) -> Vec<usize> {
    if player.c108_next_harvest_skip.armed {
        return Vec::new();
    }
    player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    remaining: 1..
                }
            )
            .then_some(index)
        })
        .collect()
}

/// E073 大鎌 (Scythe): the owner's standing planted fields — the legal targets
/// for the single full harvest of a field phase. Both crop kinds qualify; an
/// empty field has nothing extra to give and is not a legal target.
pub(crate) fn e073_planted_fields(player: &crate::model::Player) -> Vec<usize> {
    if player.c108_next_harvest_skip.armed {
        return Vec::new();
    }
    player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(_),
                    remaining: 1..
                }
            )
            .then_some(index)
        })
        .collect()
}

#[cfg(test)]
mod d071_replant_plan_tests;

/// Save-format compatibility for the plan fields that must stay invisible
/// while declined: saves and browser fixtures stamped before the field
/// existed carry a pending decision WITHOUT the key, and `integrity_hash`
/// covers the serialized pending bytes. Serializing a `false`/declined
/// default would change those bytes and reject every pre-field save on load
/// (the "saved game bookkeeping integrity mismatch" failure).
#[cfg(test)]
mod feeding_plan_save_compat_tests;
