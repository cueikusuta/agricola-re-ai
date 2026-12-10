//! Harvest operations, with external decisions specified in a replayable plan.
//! Official order: field phase, feeding phase, breeding phase.
use crate::breeding::BreedingPlan;
use crate::cards::{CardDefinition, CardEffect};
use crate::engine::Result;
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
    /// D084 飼料ペレット (Feed Pellets): during the feeding phase of each
    /// harvest the owner may convert 1 vegetable into 1 animal of a type
    /// already owned (placed into an existing pasture/stable with room).
    /// None declines.
    #[serde(default)]
    pub d084_animal: Option<Animal>,
    /// C092 秋の母 (Autumn Mother): immediately before each harvest (before
    /// the field phase), if an empty room is available and family < 5, pay
    /// 3 food to take a Family Growth action (newborn fed 1 food in the same
    /// harvest). Default `false` declines.
    #[serde(default)]
    pub c092_grow_family: bool,
    /// C107 パン職人 (Baker): at the start of each harvest's feeding phase
    /// (after the field phase), optionally take a Bake Bread action for this
    /// many grain. Default `0` declines.
    #[serde(default)]
    pub c107_bake_grain: u32,
    /// C113 冬場の管理人 (Winter Caretaker): at the end of each harvest (after
    /// feeding and breeding), optionally pay 2 food to buy 1 vegetable.
    /// Default `false` declines.
    #[serde(default)]
    pub c113_buy_vegetable: bool,
    /// E091 畑作り (Plow Builder): how many times to run the printed
    /// "pay 1 food, plow 1 field" exchange during the harvest field phase.
    /// The printed text allows one purchase per harvest (「収穫の間に…食料1を
    /// 支払って畑1を耕せる」), so validation caps it at 1. Executed plan-driven
    /// by the same step that runs A118's purchase; the dispatcher scan stays
    /// dormant. Default 0.
    #[serde(default)]
    pub e091_plow_buys: u32,
    /// D155 黒檀細工職人 (Ebonist): during the feeding phase of each harvest
    /// the owner may turn exactly 1 wood into 1 food + 1 grain
    /// (agricola.cloudfree.jp ?p=2766). `false` declines; the card allows at
    /// most one use per harvest.
    #[serde(default)]
    pub d155_wood: bool,
    /// D133 ビール露店経営者 (Beer Tent Operator): during the feeding phase of
    /// each harvest the owner may turn 1 wood + 1 grain into 1 bonus point and
    /// 2 food (agricola.cloudfree.jp ?p=2788). `false` declines; optional with
    /// no printed frequency cap, and the plan's once-per-harvest shape keeps
    /// the recorded plan bounded and replayable.
    #[serde(default)]
    pub d133_brew: bool,
    /// E058 昼どきのビール route (畑上農作物の直接操作・収穫ルール変更
    /// mechanism): skip this player's field phase AND breeding phase for this
    /// harvest and gain exactly 1 food instead (「畑フェイズと繁殖フェイズを
    /// スキップすることで、代わりにちょうど食料1を得る」). Feeding still
    /// happens. Requires the owner to hold E058; enforced at execution in
    /// [`Game::harvest`].
    #[serde(default)]
    pub e058_skip_field_and_breeding: bool,
    /// D072 厩舎肥料 route (same mechanism): fields to additionally harvest
    /// one good from during the field phase, after the normal yields
    /// (「柵で囲われていない厩の数に等しい数の畑から、追加で1つ品物を収穫」).
    /// At most [`crate::field_ops::unfenced_stable_count`] distinct fields;
    /// requires the owner to hold D072. Enforced at execution.
    #[serde(default)]
    pub d072_extra_field_harvests: Vec<usize>,
    /// E073 大鎌 route (same mechanism): this field yields its ENTIRE stack
    /// during the field phase instead of one good (「ちょうど1つの畑を選び、
    /// そこに植えられた品物全てを収穫」). Requires the owner to hold E073.
    /// Enforced at execution.
    #[serde(default)]
    pub e073_full_harvest_field: Option<usize>,
    /// E112 穀物泥棒 route (same mechanism): these wheat fields yield WITHOUT
    /// removing the crop from the stack — the player gains 1 grain from the
    /// common stock and the wheat stays standing (「小麦をその畑に残して共通
    /// のストックから小麦1を得る」). Requires the owner to hold E112.
    /// Enforced at execution.
    #[serde(default)]
    pub e112_leave_crop_fields: Vec<usize>,
    /// D070 わら肥料 route (same mechanism): BEFORE this harvest's field
    /// phase takes any crop, the owner may pay 1 grain from the stock and
    /// place 1 vegetable on each of up to TWO fields that already stand a
    /// vegetable crop (「収穫の畑フェイズが始まる前に、任意でストックの小麦1
    /// を支払い、野菜のある畑を最大2つまで選んで、それぞれの畑に野菜1つずつ
    /// 置く」). One grain covers the whole action; the same field may not be
    /// named twice, and 0/1/2 fields are all legal (declining is the empty
    /// list). Requires the owner to hold D070; enforced at execution.
    #[serde(default)]
    pub d070_manure_fields: Vec<usize>,
    /// C049 ビール屋台 (Beer Stall): how many "1 grain -> 5 food" exchanges to
    /// run during this harvest's feeding phase, one per empty stable that is
    /// NOT enclosed by fences. Validated against the printed per-stable count
    /// at execution time (best-effort: an unaffordable choice resolves to
    /// nothing). 0 declines.
    #[serde(default)]
    pub c049_buys: u32,
    /// C041 農産店 (Farm Store): the printed receive set to take with this
    /// harvest's post-feeding exchange (2 different resources, or 1 vegetable),
    /// as the choose-from set of goods. `None` declines. Validated against the
    /// card definition at execution time; a set the card does not print — or
    /// one the owner cannot pay for — resolves to nothing.
    #[serde(default)]
    pub c041_receive: Option<Vec<Good>>,
}
impl Default for FeedingPlan {
    fn default() -> Self {
        Self {
            priorities: FeedSource::ALL.to_vec(),
            preserve_pairs_first: true,
            extra_crafting: vec![],
            c066_take_food_instead: false,
            a118_wood_buys: 0,
            a062_grain: 0,
            c055_convert: None,
            c059_cook: false,
            c063_brew: false,
            d062_grain: 0,
            d084_animal: None,
            c092_grow_family: false,
            c107_bake_grain: 0,
            c113_buy_vegetable: false,
            e091_plow_buys: 0,
            d155_wood: false,
            d133_brew: false,
            e058_skip_field_and_breeding: false,
            d072_extra_field_harvests: vec![],
            e073_full_harvest_field: None,
            e112_leave_crop_fields: vec![],
            d070_manure_fields: vec![],
            c049_buys: 0,
            c041_receive: None,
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
        if self.a118_wood_buys > A118_MAX_WOOD_BUYS {
            return Err("a118 wood buys exceed the printed cap of 2".into());
        }
        if self.e091_plow_buys > E091_MAX_PLOW_BUYS {
            return Err("e091 plow buys exceed the printed cap of 1".into());
        }
        if self.a062_grain > 3 {
            return Err("a062 grain exchange must be 0..=3".into());
        }
        if !matches!(self.d062_grain, 0 | 2 | 3 | 4) {
            return Err("d062 grain exchange must be 0, 2, 3 or 4".into());
        }
        if let Some(good) = self.c055_convert {
            if !matches!(good, Good::Wood | Good::Clay | Good::Stone) {
                return Err("c055 conversion must be wood, clay or stone".into());
            }
        }
        validate_field_cell_list(&self.d072_extra_field_harvests, "d072 extra field harvests")?;
        validate_field_cell_list(&self.e112_leave_crop_fields, "e112 leave-crop fields")?;
        validate_field_cell_list(&self.d070_manure_fields, "d070 manure fields")?;
        if self.d070_manure_fields.len() as u32 > D070_MAX_MANURE_FIELDS {
            return Err("d070 manure fields exceed the printed cap of 2".into());
        }
        if let Some(cell) = self.e073_full_harvest_field {
            validate_field_cell_list(std::slice::from_ref(&cell), "e073 full-harvest field")?;
        }
        // C049 prints one exchange per empty unfenced stable; the printed
        // stable count is at most 4, so anything above that can never be
        // legal. The live per-farm cap is re-checked at execution time.
        if self.c049_buys > 4 {
            return Err("c049 exchanges exceed the printed stable count".into());
        }
        // C041 prints "2 different resources or 1 vegetable": at most two
        // goods, never the same good twice, and never food (the card PAYS food
        // and never receives it). The card definition still has the final say
        // at execution time, so a set the card does not print is simply
        // declined there.
        if let Some(receive) = &self.c041_receive {
            let distinct: BTreeSet<_> = receive.iter().copied().collect();
            if receive.is_empty()
                || receive.len() > 2
                || distinct.len() != receive.len()
                || receive.contains(&Good::Food)
            {
                return Err("c041 receive set must be 1-2 distinct non-food goods".into());
            }
        }
        Ok(())
    }
}

/// Structural check shared by the field-phase modification plan fields: the
/// listed cells must be distinct farmyard indexes. Ownership, plowed-field
/// shape and the D072 unfenced-stable cap are enforced at execution in
/// [`Game::harvest`], where the player state is available.
fn validate_field_cell_list(cells: &[usize], what: &str) -> Result<()> {
    let mut seen = BTreeSet::new();
    for &cell in cells {
        if cell >= FARM_CELLS || !seen.insert(cell) {
            return Err(format!("{what} must list distinct farmyard cells"));
        }
    }
    Ok(())
}

/// A118 樹木庭師 printed exchange cap: 「追加で木材2まで」.
pub const A118_MAX_WOOD_BUYS: u32 = 2;

/// D070 わら肥料 printed cap: the manure may reach 「最大2つ」 fields for the
/// single grain payment (「野菜のある畑を最大2つまで選んで」).
pub const D070_MAX_MANURE_FIELDS: u32 = 2;

/// E091 畑作り printed cap: one 「食料1を支払って畑1を耕せる」 purchase per
/// harvest field phase.
pub const E091_MAX_PLOW_BUYS: u32 = 1;
/// Per-player modifications applied to ONE field phase, derived by
/// [`Game::harvest`] from the player's plan and state (and by card handlers
/// that run a one-off field yield). Runtime-only: derived per harvest, never
/// serialized — the durable representation is the `FeedingPlan` fields and
/// `Player::harvest_skip_pending`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldYieldMods {
    /// C108 居候 / E058 昼どきのビール route: this player's field phase does
    /// not happen — no card dispatch, no yields, no stone collection.
    pub skip: bool,
    /// D072 厩舎肥料 route: fields to additionally harvest one good from,
    /// after the normal yields.
    pub d072_extra_field_harvests: Vec<usize>,
    /// E073 大鎌 route: this field yields its entire stack this field phase
    /// instead of one good.
    pub e073_full_harvest_field: Option<usize>,
    /// E112 穀物泥棒 route: these fields yield without removing the crop from
    /// the stack (the standing wheat stays).
    pub e112_leave_crop_fields: BTreeSet<usize>,
}

/// The pure per-field yield loop for ONE player, honoring `mods`:
///
/// - every planted field with a standing crop yields one good of its kind
///   from the common stock into the player's supply, and one good is removed
///   from the stack (2016 Lookout field phase);
/// - the E073 route field yields its ENTIRE stack instead;
/// - the E112 route fields yield without removing from the stack;
/// - the D072 route fields then each yield one additional good (an emptied
///   field yields nothing: best-effort, matching the plan pattern).
///
/// This is the yield step only: no card dispatch, no C006 stone collection,
/// no D032 bookkeeping. `mods.skip` yields nothing. Card handlers that run a
/// one-off field phase without a dispatcher call (the C072 収穫祭計画 / E025
/// 豊作 handler route) call this directly on their player; the production
/// harvest path goes through [`Game::field_phase_for_player`].
pub fn yield_fields_now(player: &mut Player, mods: &FieldYieldMods) -> Result<()> {
    if mods.skip {
        return Ok(());
    }
    // Collect first: `supply.gain` and the farm are both behind `player`, so
    // the growing set must not be borrowed while mutated.
    let growing: Vec<(usize, Crop, u32)> = player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(i, cell)| match cell.tile {
            Tile::Field {
                crop: Some(kind),
                remaining,
            } if remaining > 0 => Some((i, kind, remaining as u32)),
            _ => None,
        })
        .collect();
    for (i, kind, remaining) in growing {
        let times = if mods.e073_full_harvest_field == Some(i) {
            remaining
        } else {
            1
        };
        player.supply.gain(crate::field_ops::good_of(kind), times);
        if !mods.e112_leave_crop_fields.contains(&i) {
            let left = remaining - times;
            player.farm[i].tile = if left == 0 {
                Tile::Field {
                    crop: None,
                    remaining: 0,
                }
            } else {
                Tile::Field {
                    crop: Some(kind),
                    remaining: left as u8,
                }
            };
        }
    }
    // D072 route: one extra yield per listed field, after the normal loop.
    for &i in &mods.d072_extra_field_harvests {
        if let Some((kind, remaining)) = crate::field_ops::field_stack(player, i) {
            player.supply.gain(crate::field_ops::good_of(kind), 1);
            let left = remaining - 1;
            player.farm[i].tile = if left == 0 {
                Tile::Field {
                    crop: None,
                    remaining: 0,
                }
            } else {
                Tile::Field {
                    crop: Some(kind),
                    remaining: left,
                }
            };
        }
        // Nothing standing: the extra harvest resolves to nothing.
    }
    Ok(())
}

/// The policy sees only a public observation after field crops are harvested;
/// the engine logs all resulting plans for deterministic action-only replay.
pub trait HarvestDetailPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan;
    fn plan_breeding(&self, obs: &Observation) -> BreedingPlan {
        BreedingPlan::simple(&obs.public.players[obs.player_id])
    }
}
pub struct SimpleHarvestDetails;
impl HarvestDetailPolicy for SimpleHarvestDetails {
    /// Default plan: no optional exchanges, except E091 畑作り — its printed
    /// purchase (1 food -> 1 plowed field) is unconditional value whenever the
    /// owner has the food to spare after feeding. The purchase is only planned
    /// when the food stock covers the meal plus the purchase, so the default
    /// policy never starves to plow a field.
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        let p = &obs.public.players[obs.player_id];
        let owns_e091 = p.played_cards.iter().any(|c| c == "E091");
        if owns_e091 && p.improvements.contains(&Improvement::Joinery) {
            let owed = u32::from(p.family - p.newborns) * 2 + u32::from(p.newborns);
            if p.supply.food > owed {
                plan.e091_plow_buys = 1;
            }
        }
        plan
    }
}

impl Game {
    /// Only an internal preview copy is used to query policies at the
    /// beginning of the harvest. The real field phase happens in harvest().
    pub(crate) fn harvest_fields(&mut self) -> Result<()> {
        // Cardless games have no harvest effects at all, so skip the dispatch
        // entirely: this is the hot path for the cardless baseline.
        let carded = self.card_set.enabled();
        // The field phase is one effect chain across all players, so the budget
        // is reset once here rather than per player.
        if carded {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        }
        self.capture_d032_final_harvest_snapshot();
        self.apply_e149_midnight_fencer()?;
        let mods = vec![FieldYieldMods::default(); self.public.players.len()];
        for (p, mods) in mods.iter().enumerate() {
            self.field_phase_for_player(p, mods)?;
        }
        Ok(())
    }

    /// Resolve E149 once, before any player's final-harvest field phase. The
    /// fence pieces available from each player are snapshotted first so two
    /// Midnight Fencers cannot claim the same unbuilt pieces. Any pieces not
    /// needed by a legal pasture remain with their original owner.
    fn apply_e149_midnight_fencer(&mut self) -> Result<()> {
        if self.public.round != 14
            || !self.card_set.enabled()
            || self.card_set.definition("E149").is_none()
        {
            return Ok(());
        }
        let player_count = self.public.players.len();
        let mut unbuilt: Vec<usize> = self
            .public
            .players
            .iter()
            .map(|player| 15usize.saturating_sub(player.fences.len().min(15)))
            .collect();
        let first = self.public.start_player % player_count;

        for offset in 0..player_count {
            let owner = (first + offset) % player_count;
            if !self.public.players[owner]
                .played_cards
                .iter()
                .any(|card| card == "E149")
            {
                continue;
            }
            let donor_limits: Vec<(usize, usize)> = (0..player_count)
                .filter(|&donor| donor != owner)
                .map(|donor| (donor, unbuilt[donor].min(2)))
                .collect();
            let available: u32 = donor_limits.iter().map(|(_, count)| *count as u32).sum();
            let built =
                crate::engine::build_e149_pasture(&mut self.public.players[owner], available)?
                    as usize;
            let mut to_take = built;
            for (donor, limit) in donor_limits {
                let taken = to_take.min(limit);
                unbuilt[donor] -= taken;
                to_take -= taken;
                if to_take == 0 {
                    break;
                }
            }
            debug_assert_eq!(to_take, 0);
        }
        Ok(())
    }

    /// Capture the D032 snapshot (goods standing in fields) at the start of
    /// the final-harvest field phase, BEFORE any field's `remaining` is
    /// decremented. The spec counts goods that stood before the final
    /// harvest, not what remains after each field yields one good. Shared by
    /// the standard field phase ([`Self::harvest_fields`]) and the standard
    /// harvest ([`Self::harvest`]); a card-triggered one-off field phase
    /// ([`Self::immediate_field_phase`]) deliberately does not touch it —
    /// the snapshot is bookkeeping of THE final harvest's field phase.
    pub(crate) fn capture_d032_final_harvest_snapshot(&mut self) {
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
                player.field_goods_before_final_harvest = Some(goods);
            }
        }
    }

    /// The field phase for ONE player: the harvest-field card dispatch, the
    /// per-field yield loop honoring `mods`, and C006 stone collection. The
    /// event budget is the caller's responsibility (the standard paths reset
    /// it once per phase chain, before the per-player loop).
    ///
    /// `mods.skip` skips the whole phase for this player (C108 居候 / E058
    /// 昼どきのビール route): no dispatch, no yields, no stone collection —
    /// the phase does not happen, so its card effects do not fire either.
    pub(crate) fn field_phase_for_player(
        &mut self,
        player: usize,
        mods: &FieldYieldMods,
    ) -> Result<()> {
        // Route the harvest trigger through the dispatcher so the event
        // budget and per-card use limits apply.
        if self.card_set.enabled() && !mods.skip {
            crate::card_events::dispatch_harvest_field(
                &self.card_set,
                player,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.improvement_market,
                &mut self.public.well_food_schedule,
                self.public.round,
                &self.public.used,
                // Current public accumulations, read-only: A104 木材収穫者
                // counts the wood accumulation spaces at the field phase.
                // The map is not consumed or mutated here.
                &self.public.accumulations,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
            )?;
        }
        let grain_before = self.public.players[player].supply.grain;
        crate::harvest::yield_fields_now(&mut self.public.players[player], mods)?;
        // Issue #595: B021 干し草小屋 / C120 農作業従事者 — grain stocked at
        // this field phase fires the GrainStored counters once (batch semantics).
        if !mods.skip && self.public.players[player].supply.grain > grain_before {
            crate::card_events::fire_card_counter_manual_site(
                &self.card_set,
                std::slice::from_mut(&mut self.public.players[player]),
                crate::cards::CardCounterWhen::GrainStored,
                1,
                &mut self.public.card_uses_game,
            )?;
        }
        // C006 石取り作業 / Stone Clearing (BGA spec
        // `harvest_at: "next_field_phase"`): stones placed on fields are
        // collected by the owner at the field phase and the per-field
        // counter is reset. Single source of truth shared with the legacy
        // `cards::harvest_field_rewards` via
        // [`crate::cards::harvest_field_stones`]. A skipped field phase
        // leaves the stones standing.
        if !mods.skip {
            crate::cards::harvest_field_stones(&self.card_set, &mut self.public.players[player])?;
        }
        Ok(())
    }

    /// 畑フェイズの単体起動 (C072 収穫祭計画 / E025 豊作 route): perform the
    /// field phase of a harvest for ONE player immediately, outside the
    /// harvest round structure. The player's harvest-field card effects fire,
    /// their fields yield once, and C006 stones are collected. Deliberately
    /// NOT part of this entry point: the D032 final-harvest snapshot, the
    /// plan-driven yield modifications, feeding, breeding and the
    /// end-of-harvest dispatch — those belong to the standard harvest path
    /// ([`Self::harvest`]) or to separate phases.
    pub fn immediate_field_phase(&mut self, player: usize) -> Result<()> {
        if player >= self.public.players.len() {
            return Err("player index out of range".into());
        }
        if self.card_set.enabled() {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        }
        self.field_phase_for_player(player, &FieldYieldMods::default())
    }

    /// Called only on the preview AFTER field harvesting, to generate
    /// breeding decisions from the actual post-feeding public state.
    /// `skip` marks players whose harvest is skipped entirely (C108 居候
    /// route): they are not fed and owe nothing.
    pub(crate) fn feed_after_fields(&mut self, plans: &[FeedingPlan], skip: &[bool]) -> Result<()> {
        if plans.len() != self.public.players.len() || skip.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (id, (player, plan)) in self.public.players.iter_mut().zip(plans).enumerate() {
            if !skip[id] {
                feed(player, plan)?;
            }
        }
        Ok(())
    }

    /// C092 秋の母 (Autumn Mother): immediately before each harvest (before the
    /// field phase), apply any opted-in pre-harvest Family Growth action. Shared
    /// by `harvest()` and harvest previews so newborn feeding requirements stay
    /// aligned across preview and commit.
    pub(crate) fn apply_pre_harvest_family_growth(
        &mut self,
        feeding: &[FeedingPlan],
    ) -> Result<()> {
        if feeding.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (id, plan) in feeding.iter().enumerate() {
            if !plan.c092_grow_family {
                continue;
            }
            let player = &self.public.players[id];
            let Some(food_cost) = pre_harvest_growth_cost(&self.card_set, player) else {
                return Err("c092 family growth requires the printed card".into());
            };
            let mut candidate = player.clone();
            candidate
                .supply
                .pay(Good::Food, food_cost)
                .map_err(|_| "c092 family growth exceeds available food".to_string())?;
            crate::engine::grow(&mut candidate, true)?;
            self.public.players[id] = candidate;
        }
        Ok(())
    }

    /// C107 パン職人 (Baker): at the start of each harvest's feeding phase
    /// (after the field phase yields grain, before feeding), run any opted-in
    /// Bake Bread action and notify post-harvest bake listeners (e.g. A063 in
    /// round 14). Shared by `harvest()` and harvest previews.
    pub(crate) fn apply_harvest_feeding_bakes(&mut self, feeding: &[FeedingPlan]) -> Result<()> {
        if feeding.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (id, plan) in feeding.iter().enumerate() {
            if plan.c107_bake_grain == 0 {
                continue;
            }
            if !owns_harvest_baker(&self.card_set, &self.public.players[id]) {
                return Err("c107 bake requires the printed card".into());
            }
            crate::engine::bake_bread(&mut self.public.players[id], plan.c107_bake_grain)?;
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            crate::card_events::dispatch_after_harvest_bake(
                &self.card_set,
                id,
                &mut self.cards,
                &mut self.public.players,
                &mut self.public.improvement_market,
                &mut self.public.well_food_schedule,
                self.public.round,
                &self.public.used,
                &mut self.event_budget,
                &mut self.public.card_uses,
                &self.card_use_limits,
                &mut self.pending,
                false,
            )?;
        }
        Ok(())
    }

    /// C113 冬場の管理人 (Winter Caretaker): at the end of each harvest (after
    /// feeding, breeding, and unconditional `AfterHarvestComplete` gains), run
    /// any opted-in end-of-harvest optional exchange.
    fn apply_after_harvest_optional_exchanges(&mut self, feeding: &[FeedingPlan]) -> Result<()> {
        if feeding.len() != self.public.players.len() {
            return Err("feeding plan per player required".into());
        }
        for (id, plan) in feeding.iter().enumerate() {
            if !plan.c113_buy_vegetable {
                continue;
            }
            let player = &self.public.players[id];
            let Some(exchange) = after_harvest_exchange(&self.card_set, player) else {
                return Err("c113 vegetable buy requires the printed card".into());
            };
            let (cost_good, cost_amount, gain_good, gain_amount) = exchange;
            let p = &mut self.public.players[id];
            if p.supply.get(cost_good) < cost_amount {
                return Err("c113 vegetable buy exceeds available food".into());
            }
            let gained = p
                .supply
                .get(gain_good)
                .checked_add(gain_amount)
                .ok_or("resource overflow")?;
            p.supply.pay(cost_good, cost_amount)?;
            p.supply.set(gain_good, gained);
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
        if breeding.len() != self.public.players.len() || feeding.len() != self.public.players.len()
        {
            return Err("harvest plan per player required".into());
        }
        // 畑上農作物の直接操作・収穫ルール変更 mechanism — per-player harvest
        // skip routes, applied before anything else:
        // 1. C108 居候 state route: a pending skip is consumed and skips this
        //    player's whole harvest (no yields, no feeding, no breeding, no
        //    end-of-harvest dispatch). The card's own on-play effect sets the
        //    flag; consumption is the shared mechanism.
        // 2. E058 昼どきのビール plan route: the owner skips the field phase
        //    AND the breeding phase for this harvest and gains exactly 1 food
        //    instead; feeding still happens.
        let mut whole_harvest_skipped = vec![false; self.public.players.len()];
        for (id, p) in self.public.players.iter_mut().enumerate() {
            if p.harvest_skip_pending {
                p.harvest_skip_pending = false;
                whole_harvest_skipped[id] = true;
            }
        }
        let mut field_phase_skipped = vec![false; self.public.players.len()];
        for id in 0..self.public.players.len() {
            if !feeding[id].e058_skip_field_and_breeding {
                continue;
            }
            let owns_e058 = self.public.players[id]
                .played_cards
                .iter()
                .any(|c| c == "E058");
            if !owns_e058 {
                return Err("e058 field/breeding skip requires the printed card".into());
            }
            field_phase_skipped[id] = true;
            self.public.players[id].supply.gain(Good::Food, 1);
        }
        // C092 秋の母: optional Family Growth immediately before each harvest
        // (before the field phase); the newborn must be fed 1 food below.
        self.apply_pre_harvest_family_growth(feeding)?;
        // C063 クラフトビール醸造所: the brewery takes 1 grain from a
        // standing grain field at the start of the field phase, before the
        // fields yield. Recorded per player so the feeding step knows the
        // field grain was secured (the supply half is settled there).
        // For indivisible exchange: if supply grain is unavailable at feeding
        // time, the field grain is restored (spec: both or neither). A player
        // whose field phase is skipped secures nothing — the phase does not
        // happen.
        let mut c063_field_cell = vec![None; self.public.players.len()];
        if self.card_set.enabled() {
            for (id, plan) in feeding.iter().enumerate() {
                if !plan.c063_brew || whole_harvest_skipped[id] || field_phase_skipped[id] {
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
        // Per-player field-phase modifications, derived from the plans and
        // gated by card ownership. An affirmative modification without the
        // printed card is an engine/policy bug and errors loudly (the a118
        // precedent), while the default plan stays dormant.
        let mut mods = vec![FieldYieldMods::default(); self.public.players.len()];
        for (id, mods) in mods.iter_mut().enumerate() {
            let plan = &feeding[id];
            let p = &self.public.players[id];
            let owns = |card: &str| p.played_cards.iter().any(|c| c == card);
            if !plan.d072_extra_field_harvests.is_empty() {
                if !owns("D072") {
                    return Err("d072 extra field harvests require the printed card".into());
                }
                let stables = crate::field_ops::unfenced_stable_count(p);
                if plan.d072_extra_field_harvests.len() as u32 > stables {
                    return Err("d072 extra field harvests exceed the unfenced stable count".into());
                }
                for &cell in &plan.d072_extra_field_harvests {
                    crate::field_ops::ensure_field(p, cell)?;
                }
                mods.d072_extra_field_harvests = plan.d072_extra_field_harvests.clone();
            }
            if let Some(cell) = plan.e073_full_harvest_field {
                if !owns("E073") {
                    return Err("e073 full-harvest field requires the printed card".into());
                }
                crate::field_ops::ensure_field(p, cell)?;
                mods.e073_full_harvest_field = Some(cell);
            }
            if !plan.e112_leave_crop_fields.is_empty() {
                if !owns("E112") {
                    return Err("e112 leave-crop fields require the printed card".into());
                }
                for &cell in &plan.e112_leave_crop_fields {
                    crate::field_ops::ensure_field(p, cell)?;
                }
                mods.e112_leave_crop_fields = plan.e112_leave_crop_fields.iter().copied().collect();
            }
            mods.skip = whole_harvest_skipped[id] || field_phase_skipped[id];
        }
        self.capture_d032_final_harvest_snapshot();
        // D070 わら肥料 route (畑上農作物の直接操作・収穫ルール変更
        // mechanism): the manure decision happens BEFORE the field phase
        // takes any crop, so it runs here — after the D032 snapshot (the
        // placed goods stand during the harvest, so they are not "goods that
        // stood before the final harvest") and immediately before the
        // per-player field-phase loop. The placed goods extend the stacks
        // that this same field phase yields from. A player whose field phase
        // does not happen (C108 whole-harvest skip / E058 field-phase skip)
        // never reaches the moment the card names, so the route is skipped
        // for them.
        for (id, plan) in feeding.iter().enumerate() {
            if plan.d070_manure_fields.is_empty()
                || whole_harvest_skipped[id]
                || field_phase_skipped[id]
            {
                continue;
            }
            execute_d070_manure(&mut self.public.players[id], &plan.d070_manure_fields)?;
        }
        // The field phase is one effect chain across all players, so the
        // budget is reset once here rather than per player.
        if self.card_set.enabled() {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        }
        for (id, mods) in mods.iter().enumerate() {
            self.field_phase_for_player(id, mods)?;
        }
        // A118 樹木庭師: plan-driven optional exchanges, run after the field
        // dispatcher granted the printed fixed wood. The plan count is
        // validated (<= 2) and bounded by the food actually available. A
        // whole-harvest-skipped player runs no part of their harvest.
        for (id, plan) in feeding.iter().enumerate() {
            if whole_harvest_skipped[id] {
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
        // C107 パン職人: optional Bake Bread action at the start of the feeding
        // phase (after fields yield grain, before feeding).
        self.apply_harvest_feeding_bakes(feeding)?;
        // E091 畑作り: plan-driven optional purchase, one food for one plowed
        // field per harvest field phase. Runs after the fields yielded (the
        // printed trigger is "using Joinery during the harvest", i.e. owning
        // the crafting workshop) and before feeding, so a bought field can
        // never be mistaken for a harvested one. The owner must hold the
        // Joinery major and the food; the count is validated (<= 1).
        for (id, plan) in feeding.iter().enumerate() {
            for _ in 0..plan.e091_plow_buys {
                let p = &mut self.public.players[id];
                let owns_e091 = p.played_cards.iter().any(|c| c == "E091");
                if !owns_e091 {
                    return Err("e091 plow buys require the printed card".into());
                }
                if !p.improvements.contains(&Improvement::Joinery) {
                    return Err("e091 plow buys require the Joinery improvement".into());
                }
                if p.supply.food < 1 {
                    return Err("e091 plow buys exceed the available food".into());
                }
                p.supply.food -= 1;
                crate::engine::auto_plow_fields(p, 1, true, false)?;
            }
        }
        // Feeding-phase exchanges: automatic gains (D012) and the owner-chosen
        // exchanges (A062, C055, C059, C063, D062, D084). Runs before
        // feeding so converted food can cover the feeding cost. Every choice
        // is plan-driven and best-effort: an unaffordable or not-owned choice
        // resolves to nothing (spec tests A062-not-enough / D062-not-enough).
        // A whole-harvest-skipped player has no feeding phase at all.
        execute_harvest_feeding_exchanges(
            &mut self.public.players,
            feeding,
            &c063_field_cell,
            &self.card_set.definitions,
            &whole_harvest_skipped,
        )?;
        self.feed_after_fields(feeding, &whole_harvest_skipped)?;
        // C041 農産店 (Farm Store): the printed exchange happens AFTER the
        // feeding phase ("給餌フェイズのあと"), so it runs here — after the cost
        // is paid — and its goods are never edible for this harvest's feeding.
        execute_after_feeding_exchanges(
            &mut self.public.players,
            feeding,
            &self.card_set.definitions,
        )?;
        // Breeding: skipped entirely for a whole-harvest-skipped player
        // (C108) and for an E058 skip (「繁殖フェイズをスキップ」).
        for (id, (player, plan)) in self.public.players.iter_mut().zip(breeding).enumerate() {
            if !whole_harvest_skipped[id] && !field_phase_skipped[id] {
                plan.apply(player)?;
            }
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
        // Field phase -> feeding -> breeding are done: fire the "end of each
        // harvest" cards (A145 reed, C066 rye bonus). New tail dispatch added
        // by the PR #385 review-fix round (review finding (a)). A player
        // whose whole harvest was skipped (C108) had no harvest, so their
        // end-of-harvest effects do not fire.
        if self.card_set.enabled() {
            self.event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            for (p, skipped) in whole_harvest_skipped.iter().enumerate() {
                if *skipped {
                    continue;
                }
                let take_food_instead = feeding
                    .get(p)
                    .map(|plan| plan.c066_take_food_instead)
                    .unwrap_or(false);
                crate::card_events::dispatch_after_harvest_complete(
                    &self.card_set,
                    p,
                    &mut self.cards,
                    &mut self.public.players,
                    &mut self.public.improvement_market,
                    &mut self.public.well_food_schedule,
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
        self.apply_after_harvest_optional_exchanges(feeding)?;
        Ok(())
    }
}
/// D070 わら肥料 route execution (畑上農作物の直接操作・収穫ルール変更
/// mechanism). Runs BEFORE the field phase yields: one grain is paid from the
/// supply and one vegetable is placed on each listed field that already
/// stands a vegetable crop (「収穫の畑フェイズが始まる前に、任意でストックの
/// 小麦1を支払い、野菜のある畑を最大2つまで選んで、それぞれの畑に野菜1つ
/// ずつ置く」). The same field cannot be named twice and the cap is 2 — the
/// printed maximum for the single payment.
///
/// The placement goes through the shared [`crate::field_ops::add_crop`]
/// vocabulary (the A072 石灰肥料 route's primitive): the good adds one
/// harvest's worth to the stack, it is NOT a sow (no 3-grain / 2-vegetable sow
/// yield) and no card trigger fires. A named field without a standing
/// vegetable crop (an empty field, a grain field, or a non-field cell) is an
/// engine/policy bug and errors loudly, same as the a118 precedent; so does
/// an affirmative plan without the printed card, or without the grain to pay.
fn execute_d070_manure(player: &mut Player, fields: &[usize]) -> Result<()> {
    if fields.is_empty() {
        return Ok(());
    }
    if !player.played_cards.iter().any(|c| c == "D070") {
        return Err("d070 manure requires the printed card".into());
    }
    if fields.len() as u32 > D070_MAX_MANURE_FIELDS {
        return Err("d070 manure fields exceed the printed cap of 2".into());
    }
    // Check every target BEFORE paying or placing: a rejected plan must leave
    // the farm and the stock exactly as they were.
    for &cell in fields {
        match crate::field_ops::field_stack(player, cell) {
            Some((Crop::Vegetable, _)) => {}
            _ => return Err("d070 manure names a field without a standing vegetable crop".into()),
        }
    }
    player.supply.pay(Good::Grain, 1)?;
    for &cell in fields {
        crate::field_ops::add_crop(player, cell, Crop::Vegetable)?;
    }
    Ok(())
}

fn pre_harvest_growth_cost(set: &crate::cards::CardSet, player: &Player) -> Option<u32> {
    if !set.enabled() {
        return None;
    }
    for cid in &player.played_cards {
        if let Some(def) = set.definition(cid) {
            for effect in &def.effects {
                if let CardEffect::HarvestStartOptionalFamilyGrowth { food_cost } = effect {
                    return Some(*food_cost);
                }
            }
        }
    }
    None
}

fn owns_harvest_baker(set: &crate::cards::CardSet, player: &Player) -> bool {
    if !set.enabled() {
        return false;
    }
    for cid in &player.played_cards {
        if let Some(def) = set.definition(cid) {
            for effect in &def.effects {
                if matches!(effect, CardEffect::HarvestFeedingOptionalBakeBread) {
                    return true;
                }
            }
        }
    }
    false
}

fn after_harvest_exchange(
    set: &crate::cards::CardSet,
    player: &Player,
) -> Option<(Good, u32, Good, u32)> {
    if !set.enabled() {
        return None;
    }
    for cid in &player.played_cards {
        if let Some(def) = set.definition(cid) {
            for effect in &def.effects {
                if let CardEffect::AfterHarvestOptionalExchange {
                    cost_good,
                    cost_amount,
                    gain_good,
                    gain_amount,
                } = effect
                {
                    return Some((*cost_good, *cost_amount, *gain_good, *gain_amount));
                }
            }
        }
    }
    None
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
fn feed_animals(p: &mut Player, owed: &mut u32, species: Animal, preserve_pair: bool) {
    if *owed == 0 {
        return;
    }
    let food = match animal_food(p, species) {
        Some(v) => v,
        None => return,
    };
    let mut removable = p
        .animal_count(species)
        .saturating_sub(if preserve_pair { 2 } else { 0 });
    for pasture in &mut p.pastures {
        if *owed == 0 || removable == 0 {
            break;
        }
        if pasture.animal == Some(species) {
            while *owed > 0 && removable > 0 && pasture.quantity > 0 {
                pasture.quantity -= 1;
                removable -= 1;
                let spent = (*owed).min(food);
                *owed -= spent;
                p.supply.food += food - spent;
            }
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
        }
    }
    if *owed > 0 && removable > 0 && p.pet == Some(species) {
        p.pet = None;
        removable -= 1;
        use_food(p, owed, food);
    }
    for stable in &mut p.farm {
        if *owed == 0 || removable == 0 {
            break;
        }
        if stable.stable_animal == Some(species) {
            stable.stable_animal = None;
            removable -= 1;
            let spent = (*owed).min(food);
            *owed -= spent;
            p.supply.food += food - spent;
        }
    }
}
fn feed(p: &mut Player, plan: &FeedingPlan) -> Result<()> {
    plan.validate()?;
    let mut owed = (p.family - p.newborns) as u32 * 2 + p.newborns as u32;
    let mut used_workshops = BTreeSet::new();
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
                }
            }
            FeedSource::Grain => {
                while owed > 0 && p.supply.grain > 0 {
                    p.supply.grain -= 1;
                    owed -= 1;
                }
            }
            FeedSource::Sheep => {
                feed_animals(p, &mut owed, Animal::Sheep, plan.preserve_pairs_first)
            }
            FeedSource::Boar => feed_animals(p, &mut owed, Animal::Boar, plan.preserve_pairs_first),
            FeedSource::Cattle => {
                feed_animals(p, &mut owed, Animal::Cattle, plan.preserve_pairs_first)
            }
        }
    }
    if owed > 0 && plan.preserve_pairs_first {
        // Do not take begging markers while edible livestock still exists.
        for source in &plan.priorities {
            match source {
                FeedSource::Sheep => feed_animals(p, &mut owed, Animal::Sheep, false),
                FeedSource::Boar => feed_animals(p, &mut owed, Animal::Boar, false),
                FeedSource::Cattle => feed_animals(p, &mut owed, Animal::Cattle, false),
                _ => (),
            }
        }
    }
    // A workshop may process one resource per harvest whether or not the
    // family still needs feeding. It may not process a second time.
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
    p.begging += owed;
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
fn execute_harvest_feeding_exchanges(
    players: &mut [Player],
    plans: &[FeedingPlan],
    c063_field_cell: &[Option<usize>],
    card_definitions: &[CardDefinition],
    skip: &[bool],
) -> Result<()> {
    // Build a map from card_id to its effects for quick lookup.
    let card_effects: std::collections::HashMap<&str, &Vec<CardEffect>> = card_definitions
        .iter()
        .map(|c| (c.id.as_str(), &c.effects))
        .collect();

    for (id, (player, plan)) in players.iter_mut().zip(plans.iter()).enumerate() {
        // A whole-harvest-skipped player (C108 居候 route) has no feeding
        // phase at all: no automatic gains, no exchanges.
        if skip[id] {
            continue;
        }
        let owns =
            |card_id: &str, played_cards: &[String]| played_cards.iter().any(|c| c == card_id);
        // Collect automatic harvest feeding gains (D012 food) first
        // to avoid borrowing player while mutating it.
        let mut auto_gains = Vec::new();
        for cid in &player.played_cards {
            if let Some(effects) = card_effects.get(cid.as_str()) {
                for effect in effects.iter() {
                    if let CardEffect::HarvestFeedingGain { good, amount } = effect {
                        auto_gains.push((*good, *amount));
                    }
                }
            }
        }
        // Apply collected automatic gains
        for (good, amount) in auto_gains {
            if let Some(good) = good {
                player.supply.gain(good, amount);
            }
        }

        // Issue #595: feeding-phase card counters — E052 小部屋 (move all
        // food parked on the card into stock) and E110 歯医者 (1 food per
        // wood parked on the card; the wood stays as a multiplier).
        for cid in player.played_cards.clone() {
            let Some(effects) = card_effects.get(cid.as_str()) else {
                continue;
            };
            for effect in effects.iter() {
                match effect {
                    CardEffect::TakeGoodsFromCard {
                        when: crate::cards::CardCounterWhen::FeedingPhaseStart,
                        good,
                        take,
                        to_owner,
                    } => {
                        let avail = player
                            .card_goods_on_card
                            .get(cid.as_str())
                            .and_then(|m| m.get(good))
                            .copied()
                            .unwrap_or(0);
                        let want = match take {
                            crate::cards::CardCounterTake::Amount(n) => {
                                if avail >= *n {
                                    *n
                                } else {
                                    0
                                }
                            }
                            crate::cards::CardCounterTake::UpTo(n) => avail.min(*n),
                            crate::cards::CardCounterTake::All => avail,
                        };
                        if want > 0 {
                            let m = player
                                .card_goods_on_card
                                .get_mut(cid.as_str())
                                .expect("count > 0 implies entry");
                            let cur = m.get_mut(good).expect("same entry");
                            *cur -= want;
                            if *to_owner {
                                player.supply.gain(*good, want);
                            }
                        }
                    }
                    CardEffect::GainPerGoodsOnCard {
                        when: crate::cards::CardCounterWhen::FeedingPhaseStart,
                        good_on_card,
                        gained,
                        amount_per,
                    } => {
                        let n = player
                            .card_goods_on_card
                            .get(cid.as_str())
                            .and_then(|m| m.get(good_on_card))
                            .copied()
                            .unwrap_or(0)
                            .saturating_mul(*amount_per);
                        if n > 0 {
                            player.supply.gain(*gained, n);
                        }
                    }
                    _ => {}
                }
            }
        }

        // A062 樽詰ビール (Beer Keg): exchange n grain (1..=3) for exactly
        // 3 food and n - 1 bonus points.
        if plan.a062_grain > 0
            && owns("A062", &player.played_cards)
            && player.supply.grain >= plan.a062_grain
        {
            let n = plan.a062_grain;
            player.supply.grain -= n;
            player.supply.food = player.supply.food.checked_add(3).ok_or("food overflow")?;
            player.card_points = player
                .card_points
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
        if plan.c059_cook && owns("C059", &player.played_cards) && player.supply.vegetable >= 1 {
            player.supply.vegetable -= 1;
            player.supply.food = player.supply.food.checked_add(5).ok_or("food overflow")?;
        }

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
                    player.card_points =
                        player.card_points.checked_add(2).ok_or("points overflow")?;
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

        // D062 ビールタップ (Beer Tap): exchange exactly 2/3/4 grain for
        // 3/6/9 food (one shared choice per harvest).
        if plan.d062_grain >= 2
            && owns("D062", &player.played_cards)
            && player.supply.grain >= plan.d062_grain
        {
            let n = plan.d062_grain;
            player.supply.grain -= n;
            let food = match n {
                2 => 3,
                3 => 6,
                4 => 9,
                _ => unreachable!("d062_grain is validated to 0/2/3/4"),
            };
            player.supply.food = player
                .supply
                .food
                .checked_add(food)
                .ok_or("food overflow")?;
        }

        // D155 黒檀細工職人 (Ebonist): turn exactly 1 wood into 1 food and
        // 1 grain. The printed exchange is optional per harvest and needs all
        // three goods available at once (1 wood in supply).
        if plan.d155_wood && owns("D155", &player.played_cards) && player.supply.wood >= 1 {
            player.supply.pay(Good::Wood, 1)?;
            player.supply.food = player.supply.food.checked_add(1).ok_or("food overflow")?;
            player.supply.grain = player.supply.grain.checked_add(1).ok_or("grain overflow")?;
        }

        // D133 ビール露店経営者 (Beer Tent Operator): turn 1 wood + 1 grain
        // into 1 bonus point and 2 food.
        if plan.d133_brew
            && owns("D133", &player.played_cards)
            && player.supply.wood >= 1
            && player.supply.grain >= 1
        {
            player.supply.pay(Good::Wood, 1)?;
            player.supply.pay(Good::Grain, 1)?;
            player.supply.food = player.supply.food.checked_add(2).ok_or("food overflow")?;
            // Effect-granted points live in `bonus_points`, never in
            // `card_points` (that cache must equal the printed points of the
            // played cards at all times: `CardState::validate_card_points`).
            player.bonus_points = player
                .bonus_points
                .checked_add(1)
                .ok_or("points overflow")?;
        }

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

        // C049 ビール屋台 (Beer Stall): one "1 grain -> 5 food" exchange per
        // empty stable that is NOT enclosed by fences, during the feeding
        // phase of each harvest. The printed per-stable cap is read from the
        // LIVE farm (a stable standing inside a fenced pasture never
        // qualifies), and each exchange is best-effort: a missing grain or a
        // farm with no qualifying stable resolves to nothing, exactly like the
        // sibling feeding exchanges.
        if plan.c049_buys > 0 && owns("C049", &player.played_cards) {
            let (grain, food_per_stable) = card_effects
                .get("C049")
                .and_then(|effects| {
                    effects.iter().find_map(|effect| match effect {
                        CardEffect::HarvestFeedingGrainPerEmptyStable {
                            grain,
                            food_per_stable,
                        } => Some((*grain, *food_per_stable)),
                        _ => None,
                    })
                })
                // No printed definition in this set -> the card cannot pay
                // anything; declining is the only sound resolution.
                .unwrap_or((0, 0));
            let capacity = empty_unfenced_stable_count(player).min(plan.c049_buys);
            for _ in 0..capacity {
                if grain == 0 || food_per_stable == 0 || player.supply.grain < grain {
                    break;
                }
                player.supply.grain -= grain;
                player.supply.food = player
                    .supply
                    .food
                    .checked_add(food_per_stable)
                    .ok_or("food overflow")?;
            }
        }
    }
    Ok(())
}

/// Resolve the harvest effects printed to happen AFTER the feeding phase.
/// Only C041 農産店 (Farm Store) lives here: it pays food, so it must not be
/// able to feed the family. Every choice is plan-driven and best-effort — a
/// receive set the card does not print, or one the owner cannot pay for,
/// resolves to nothing (the sibling feeding exchanges' contract).
pub(crate) fn execute_after_feeding_exchanges(
    players: &mut [Player],
    plans: &[FeedingPlan],
    card_definitions: &[CardDefinition],
) -> Result<()> {
    for (player, plan) in players.iter_mut().zip(plans.iter()) {
        let Some(receive) = &plan.c041_receive else {
            continue;
        };
        if !player.played_cards.iter().any(|c| c == "C041") {
            continue;
        }
        let Some(card) = card_definitions.iter().find(|c| c.id == "C041") else {
            continue;
        };
        let Some(effect) = card.effects.iter().find_map(|effect| match effect {
            CardEffect::AfterFeedingOptionalExchange {
                give,
                receive_options,
            } => Some((give, receive_options)),
            _ => None,
        }) else {
            continue;
        };
        let (give, receive_options) = effect;
        if !receive_options.iter().any(|option| option == receive) {
            continue;
        }
        // Atomic payment: a multi-good cost is paid against a copy and only
        // committed once every good succeeded (the `ChoosePayment` contract),
        // so a shortage can never leave half the price paid.
        let mut paid = player.supply.clone();
        if give
            .iter()
            .try_for_each(|(good, amount)| paid.pay(*good, *amount))
            .is_err()
        {
            continue;
        }
        player.supply = paid;
        for good in receive {
            player.supply.gain(*good, 1);
        }
    }
    Ok(())
}

/// Number of empty stables that are NOT enclosed by fences: a stable standing
/// on a pasture cell is fenced by construction (`Tile::Pasture` is created by
/// the fencing action), so only stable cells over an empty farmyard cell
/// qualify. Used by C049 ビール屋台.
fn empty_unfenced_stable_count(player: &Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|cell| {
            cell.stable
                && cell.stable_animal.is_none()
                && !matches!(cell.tile, Tile::Pasture { .. })
        })
        .count() as u32
}

/// Place one `animal` into the first pasture holding this species (or an
/// empty pasture) with free capacity, else into the first empty unfenced
/// stable cell. Returns false when there is no room: the calling exchange
/// then resolves to nothing (no animal is taken).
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
    if let Some(i) = player
        .farm
        .iter()
        .position(|c| c.stable && matches!(c.tile, Tile::Empty) && c.stable_animal.is_none())
    {
        player.farm[i].stable_animal = Some(animal);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {

    use super::*;
    #[test]
    fn newborn_costs_one_food_and_is_reset_after_harvest() {
        let mut player = Player::new(0, 3);
        player.family = 3;
        player.newborns = 1;
        feed(&mut player, &FeedingPlan::default()).unwrap();
        assert_eq!(player.begging, 2);
    }
    #[test]
    fn edible_breeding_pair_must_be_used_to_feed() {
        let mut player = Player::new(0, 0);
        player.improvements.push(Improvement::Hearth4);
        player.pet = Some(Animal::Sheep);
        player.farm[14].stable = true;
        player.farm[14].stable_animal = Some(Animal::Sheep);
        feed(&mut player, &FeedingPlan::default()).unwrap();
        assert_eq!(player.begging, 0);
        assert_eq!(player.animal_count(Animal::Sheep), 0);
    }
    #[test]
    fn priorities_can_preserve_grain_when_food_is_sufficient() {
        let mut original = Player::new(0, 2);
        original.supply.grain = 4;
        original.improvements.push(Improvement::Hearth4);
        original.pet = Some(Animal::Cattle);
        let mut eat_grain = original.clone();
        let mut eat_cattle = original.clone();
        let grain_first = FeedingPlan::default();
        let mut cattle_first = FeedingPlan::default();
        cattle_first.priorities.swap(5, 8);
        cattle_first.preserve_pairs_first = false;
        feed(&mut eat_grain, &grain_first).unwrap();
        feed(&mut eat_cattle, &cattle_first).unwrap();
        assert!(eat_cattle.supply.grain > eat_grain.supply.grain);
    }
    #[test]
    fn plan_rejects_missing_and_repeated_sources() {
        let mut plan = FeedingPlan::default();
        plan.priorities.push(FeedSource::Cattle);
        assert!(plan.validate().is_err());
        plan.priorities.pop();
        plan.priorities.pop();
        assert!(plan.validate().is_err());
    }
}

#[cfg(test)]
mod craft_option_tests {
    use super::*;

    #[test]
    fn craft_processing_is_optional_even_after_all_meals_paid() {
        let mut player = Player::new(0, 4);
        player.improvements.push(Improvement::Joinery);
        player.supply.wood = 2;
        let plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery],
            ..FeedingPlan::default()
        };
        feed(&mut player, &plan).unwrap();
        assert_eq!(player.begging, 0);
        assert_eq!(player.supply.wood, 1);
        assert_eq!(player.supply.food, 2);

        let mut player = Player::new(0, 4);
        player.improvements.push(Improvement::Joinery);
        player.supply.wood = 2;
        feed(&mut player, &FeedingPlan::default()).unwrap();
        assert_eq!(player.supply.wood, 2);
        assert_eq!(player.supply.food, 0);
    }

    #[test]
    fn each_owned_craft_workshop_may_process_once_per_harvest() {
        let mut player = Player::new(0, 4);
        player.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]);
        player.supply.wood = 1;
        player.supply.clay = 1;
        player.supply.reed = 1;
        let plan = FeedingPlan {
            extra_crafting: vec![
                Improvement::Joinery,
                Improvement::Pottery,
                Improvement::Basketry,
            ],
            ..FeedingPlan::default()
        };
        feed(&mut player, &plan).unwrap();
        assert_eq!(player.supply.food, 7);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.supply.reed, 0);
    }

    #[test]
    fn invalid_workshop_reuse_and_unowned_conversion_are_rejected() {
        let mut player = Player::new(0, 0);
        player.improvements.push(Improvement::Joinery);
        player.supply.wood = 2;
        let plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery],
            ..FeedingPlan::default()
        };
        assert!(feed(&mut player, &plan).is_err());

        let mut plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery, Improvement::Joinery],
            ..FeedingPlan::default()
        };
        assert!(plan.validate().is_err());
        plan.extra_crafting = vec![Improvement::Hearth4];
        assert!(plan.validate().is_err());

        let mut player = Player::new(0, 4);
        player.supply.wood = 1;
        let plan = FeedingPlan {
            extra_crafting: vec![Improvement::Joinery],
            ..FeedingPlan::default()
        };
        assert!(feed(&mut player, &plan).is_err());
    }

    #[test]
    fn old_feeding_plan_json_defaults_extra_crafting_to_no_processing() {
        let serialized = serde_json::to_string(&FeedingPlan::default()).unwrap();
        let mut value: serde_json::Value = serde_json::from_str(&serialized).unwrap();
        value.as_object_mut().unwrap().remove("extra_crafting");
        let recovered: FeedingPlan = serde_json::from_value(value).unwrap();
        assert!(recovered.extra_crafting.is_empty());
    }
}

#[cfg(test)]
mod harvest_feeding_tests {
    use super::*;
    use crate::cards::{
        CardDefinition, CardEffect, CardKind, FeedingExchangeOption, PostPlayDestination,
    };
    use crate::model::{Animal, Cell, Crop, Good, Pasture, Player, Tile};

    fn make_player_with_cards(cards: &[&str]) -> Player {
        let mut player = Player::new(0, 0);
        for c in cards {
            player.played_cards.push(c.to_string());
        }
        player
    }

    fn card_defs() -> Vec<CardDefinition> {
        vec![
            CardDefinition {
                use_limit: None,
                id: "A062".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 1)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 2)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 1,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 3)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 2,
                            receive_animal: false,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "C055".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
                points: 1,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Wood, 1)],
                            take_field_grain: false,
                            receive_food: 2,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Clay, 1)],
                            take_field_grain: false,
                            receive_food: 2,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Stone, 1)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "C059".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Stone, 2), (Good::Vegetable, 1)],
                points: 2,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 5,
                        receive_points: 0,
                        receive_animal: false,
                    }],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "C063".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 2), (Good::Clay, 1)],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Grain, 1)],
                        take_field_grain: true,
                        receive_food: 4,
                        receive_points: 2,
                        receive_animal: false,
                    }],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "D012".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingGain {
                    good: Some(Good::Food),
                    amount: 1,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "D062".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Grain, 1)],
                points: 1,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 2)],
                            take_field_grain: false,
                            receive_food: 3,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 3)],
                            take_field_grain: false,
                            receive_food: 6,
                            receive_points: 0,
                            receive_animal: false,
                        },
                        FeedingExchangeOption {
                            give: vec![(Good::Grain, 4)],
                            take_field_grain: false,
                            receive_food: 9,
                            receive_points: 0,
                            receive_animal: false,
                        },
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "D084".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingOptionalExchange {
                    options: vec![FeedingExchangeOption {
                        give: vec![(Good::Vegetable, 1)],
                        take_field_grain: false,
                        receive_food: 0,
                        receive_points: 0,
                        receive_animal: true,
                    }],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            // C041 農産店: 1 food -> two DIFFERENT resources, or 1 vegetable.
            CardDefinition {
                use_limit: None,
                id: "C041".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 2), (Good::Clay, 2)],
                points: 0,
                effects: vec![CardEffect::AfterFeedingOptionalExchange {
                    give: vec![(Good::Food, 1)],
                    receive_options: vec![
                        vec![Good::Wood, Good::Clay],
                        vec![Good::Wood, Good::Reed],
                        vec![Good::Wood, Good::Stone],
                        vec![Good::Clay, Good::Reed],
                        vec![Good::Clay, Good::Stone],
                        vec![Good::Reed, Good::Stone],
                        vec![Good::Vegetable],
                    ],
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
            // C049 ビール屋台: 1 grain -> 5 food per empty unfenced stable.
            CardDefinition {
                use_limit: None,
                id: "C049".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![CardEffect::HarvestFeedingGrainPerEmptyStable {
                    grain: 1,
                    food_per_stable: 5,
                }],
                post_play: PostPlayDestination::PlayedArea,
            },
        ]
    }

    #[test]
    fn a062_exchanges_grain_for_food_and_points() {
        let mut player = make_player_with_cards(&["A062"]);
        player.supply.grain = 3;
        let plan = FeedingPlan {
            a062_grain: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 3);
        assert_eq!(p.card_points, 2);
    }

    #[test]
    fn a062_declines_when_zero() {
        let mut player = make_player_with_cards(&["A062"]);
        player.supply.grain = 3;
        let plan = FeedingPlan {
            a062_grain: 0,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 3);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn a062_fails_when_not_enough_grain() {
        let mut player = make_player_with_cards(&["A062"]);
        player.supply.grain = 1;
        let plan = FeedingPlan {
            a062_grain: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 1);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn a062_fails_when_not_owned() {
        let mut player = make_player_with_cards(&[]);
        player.supply.grain = 3;
        let plan = FeedingPlan {
            a062_grain: 2,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 3);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c055_converts_wood_clay_stone_to_food() {
        for (give, expected_food) in [(Good::Wood, 2), (Good::Clay, 2), (Good::Stone, 3)] {
            let mut player = make_player_with_cards(&["C055"]);
            player.supply.set(give, 1);
            let plan = FeedingPlan {
                c055_convert: Some(give),
                ..Default::default()
            };
            let mut players = [player];
            execute_harvest_feeding_exchanges(
                &mut players,
                &[plan],
                &[None],
                &card_defs(),
                &[false],
            )
            .unwrap();
            let p = &mut players[0];
            assert_eq!(p.supply.get(give), 0);
            assert_eq!(p.supply.food, expected_food);
        }
    }

    #[test]
    fn c055_fails_when_not_enough_resource() {
        let mut player = make_player_with_cards(&["C055"]);
        player.supply.wood = 0;
        let plan = FeedingPlan {
            c055_convert: Some(Good::Wood),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c059_cooks_vegetable_to_food() {
        let mut player = make_player_with_cards(&["C059"]);
        player.supply.vegetable = 1;
        let plan = FeedingPlan {
            c059_cook: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn c059_fails_when_no_vegetable() {
        let mut player = make_player_with_cards(&["C059"]);
        player.supply.vegetable = 0;
        let plan = FeedingPlan {
            c059_cook: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c063_indivisible_exchange_succeeds_with_both_grains() {
        let mut player = make_player_with_cards(&["C063"]);
        player.supply.grain = 1;
        player.farm[0] = Cell {
            tile: Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            },
            stable: false,
            stable_animal: None,
            field_stones: 0,
        };
        let c063_field_cell = [Some(0)];
        let plan = FeedingPlan {
            c063_brew: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(
            &mut players,
            &[plan],
            &c063_field_cell,
            &card_defs(),
            &[false],
        )
        .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 4);
        assert_eq!(p.card_points, 2);
    }

    #[test]
    fn c063_indivisible_exchange_restores_field_grain_when_supply_missing() {
        let mut player = make_player_with_cards(&["C063"]);
        player.supply.grain = 0;
        player.farm[0] = Cell {
            tile: Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            },
            stable: false,
            stable_animal: None,
            field_stones: 0,
        };
        let c063_field_cell = [Some(0)];
        let plan = FeedingPlan {
            c063_brew: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(
            &mut players,
            &[plan],
            &c063_field_cell,
            &card_defs(),
            &[false],
        )
        .unwrap();
        let p = &mut players[0];
        // Supply grain missing -> field grain restored, no food/points
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.card_points, 0);
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }

    #[test]
    fn c063_indivisible_exchange_restores_emptied_field_grain_when_supply_missing() {
        // The field phase took the last grain from the field, clearing its crop to None.
        // When supply grain is missing at feeding, the indivisible exchange fails and the
        // field grain must be restored (crop back to Some(Grain), remaining 1).
        let mut player = make_player_with_cards(&["C063"]);
        player.supply.grain = 0;
        player.farm[0] = Cell {
            tile: Tile::Field {
                crop: None,
                remaining: 0,
            },
            stable: false,
            stable_animal: None,
            field_stones: 0,
        };
        let c063_field_cell = [Some(0)];
        let plan = FeedingPlan {
            c063_brew: true,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(
            &mut players,
            &[plan],
            &c063_field_cell,
            &card_defs(),
            &[false],
        )
        .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.card_points, 0);
        assert_eq!(
            p.farm[0].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            }
        );
    }

    #[test]
    fn d012_automatic_food_gain() {
        let player = make_player_with_cards(&["D012"]);
        let plan = FeedingPlan::default();
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.food, 1);
    }

    #[test]
    fn d062_exchanges_grain_for_food() {
        let mut player = make_player_with_cards(&["D062"]);
        player.supply.grain = 4;
        let plan = FeedingPlan {
            d062_grain: 4,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 9);
    }

    #[test]
    fn d062_fails_when_not_enough_grain() {
        let mut player = make_player_with_cards(&["D062"]);
        player.supply.grain = 2;
        let plan = FeedingPlan {
            d062_grain: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.grain, 2);
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn d084_converts_vegetable_to_owned_animal() {
        let mut player = make_player_with_cards(&["D084"]);
        player.supply.vegetable = 1;
        // Add a farm cell and pasture with capacity for 2 animals
        player.farm.push(Cell::default());
        let cell_idx = player.farm.len() - 1;
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![cell_idx],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        let plan = FeedingPlan {
            d084_animal: Some(Animal::Sheep),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 0);
        assert_eq!(p.pastures[0].quantity, 2);
    }

    #[test]
    fn d084_fails_when_animal_type_not_owned() {
        let mut player = make_player_with_cards(&["D084"]);
        player.supply.vegetable = 1;
        player.farm.push(Cell::default());
        let cell_idx = player.farm.len() - 1;
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![cell_idx],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        // Request cow but only own sheep
        let plan = FeedingPlan {
            d084_animal: Some(Animal::Cattle),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 1); // not consumed
        assert_eq!(p.pastures[0].quantity, 1);
    }

    #[test]
    fn d084_fails_when_no_pasture_room() {
        let mut player = make_player_with_cards(&["D084"]);
        player.supply.vegetable = 1;
        player.farm.push(Cell::default());
        let cell_idx = player.farm.len() - 1;
        // Capacity is 2 for 1 cell, so quantity=2 is at capacity
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![cell_idx],
            animal: Some(Animal::Sheep),
            quantity: 2,
        }); // at capacity
        let plan = FeedingPlan {
            d084_animal: Some(Animal::Sheep),
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &mut players[0];
        assert_eq!(p.supply.vegetable, 1); // not consumed
    }

    // ---------------- C041 農産店 (Farm Store) ----------------
    // "給餌フェイズのあと" — the exchange runs AFTER feeding, so its goods can
    // never pay this harvest's food. The printed choice is 2 different
    // resources OR 1 vegetable, for exactly 1 food.

    fn c041_player() -> Player {
        let mut player = make_player_with_cards(&["C041"]);
        player.supply.food = 5;
        player
    }

    #[test]
    fn c041_exchanges_food_for_two_different_resources() {
        let plan = FeedingPlan {
            c041_receive: Some(vec![Good::Wood, Good::Clay]),
            ..Default::default()
        };
        let mut players = [c041_player()];
        execute_after_feeding_exchanges(&mut players, &[plan], &card_defs()).unwrap();
        let p = &players[0];
        assert_eq!(p.supply.food, 4, "exactly 1 food is paid");
        assert_eq!(p.supply.wood, 1);
        assert_eq!(p.supply.clay, 1);
        assert_eq!(p.supply.reed, 0);
    }

    #[test]
    fn c041_exchanges_food_for_one_vegetable() {
        let plan = FeedingPlan {
            c041_receive: Some(vec![Good::Vegetable]),
            ..Default::default()
        };
        let mut players = [c041_player()];
        execute_after_feeding_exchanges(&mut players, &[plan], &card_defs()).unwrap();
        let p = &players[0];
        assert_eq!(p.supply.food, 4);
        assert_eq!(p.supply.vegetable, 1);
    }

    #[test]
    fn c041_rejects_a_receive_set_the_card_does_not_print() {
        // Two identical goods are "not two different resources", and a fourth
        // resource is not on any printed option: both resolve to nothing.
        for receive in [
            vec![Good::Wood, Good::Wood],
            vec![Good::Wood, Good::Clay, Good::Reed],
        ] {
            let plan = FeedingPlan {
                c041_receive: Some(receive),
                ..Default::default()
            };
            let mut players = [c041_player()];
            execute_after_feeding_exchanges(&mut players, &[plan], &card_defs()).unwrap();
            let p = &players[0];
            assert_eq!(p.supply.food, 5, "an unprinted set must not be paid for");
            assert_eq!(p.supply.wood, 0);
            assert_eq!(p.supply.clay, 0);
            assert_eq!(p.supply.reed, 0);
        }
    }

    #[test]
    fn c041_declines_without_food() {
        let mut player = c041_player();
        player.supply.food = 0;
        let plan = FeedingPlan {
            c041_receive: Some(vec![Good::Wood, Good::Clay]),
            ..Default::default()
        };
        let mut players = [player];
        execute_after_feeding_exchanges(&mut players, &[plan], &card_defs()).unwrap();
        let p = &players[0];
        assert_eq!(p.supply.wood, 0, "an unaffordable exchange must not pay");
        assert_eq!(p.supply.clay, 0);
    }

    #[test]
    fn c041_requires_ownership() {
        let mut player = make_player_with_cards(&[]);
        player.supply.food = 5;
        let plan = FeedingPlan {
            c041_receive: Some(vec![Good::Wood, Good::Clay]),
            ..Default::default()
        };
        let mut players = [player];
        execute_after_feeding_exchanges(&mut players, &[plan], &card_defs()).unwrap();
        let p = &players[0];
        assert_eq!(p.supply.food, 5);
        assert_eq!(p.supply.wood, 0);
    }

    // ---------------- C049 ビール屋台 (Beer Stall) ----------------
    // During each harvest's feeding phase, 1 grain -> 5 food per EMPTY stable
    // that is NOT enclosed by fences.

    fn c049_player() -> Player {
        let mut player = make_player_with_cards(&["C049"]);
        player.supply.grain = 4;
        player
    }

    /// Put `count` empty unfenced stables on empty farmyard cells.
    fn add_empty_stables(player: &mut Player, cells: &[usize]) {
        for i in cells {
            player.farm[*i].tile = Tile::Empty;
            player.farm[*i].stable = true;
            player.farm[*i].stable_animal = None;
        }
    }

    #[test]
    fn c049_exchanges_once_per_empty_unfenced_stable() {
        let mut player = c049_player();
        add_empty_stables(&mut player, &[9, 10, 11]);
        let plan = FeedingPlan {
            c049_buys: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &players[0];
        assert_eq!(p.supply.grain, 1, "3 grain paid for 3 stables");
        assert_eq!(p.supply.food, 15, "3 x 5 food");
    }

    #[test]
    fn c049_is_capped_by_the_empty_unfenced_stable_count() {
        let mut player = c049_player();
        add_empty_stables(&mut player, &[9]);
        let plan = FeedingPlan {
            c049_buys: 4,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &players[0];
        assert_eq!(
            p.supply.grain, 3,
            "only one qualifying stable, one exchange"
        );
        assert_eq!(p.supply.food, 5);
    }

    #[test]
    fn c049_ignores_fenced_stables_and_occupied_stables() {
        let mut player = c049_player();
        // A stable standing inside a fenced pasture does not qualify.
        player.farm[10].tile = Tile::Pasture { id: 0 };
        player.farm[10].stable = true;
        // An empty unfenced stable that already keeps an animal is not empty.
        player.farm[9].tile = Tile::Empty;
        player.farm[9].stable = true;
        player.farm[9].stable_animal = Some(Animal::Sheep);
        let plan = FeedingPlan {
            c049_buys: 2,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &players[0];
        assert_eq!(p.supply.grain, 4, "no qualifying stable -> no exchange");
        assert_eq!(p.supply.food, 0);
    }

    #[test]
    fn c049_stops_when_grain_runs_out() {
        let mut player = c049_player();
        player.supply.grain = 1;
        add_empty_stables(&mut player, &[9, 10, 11]);
        let plan = FeedingPlan {
            c049_buys: 3,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &players[0];
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.supply.food, 5, "only the affordable exchange runs");
    }

    #[test]
    fn c049_requires_ownership() {
        let mut player = make_player_with_cards(&[]);
        player.supply.grain = 2;
        add_empty_stables(&mut player, &[9]);
        let plan = FeedingPlan {
            c049_buys: 1,
            ..Default::default()
        };
        let mut players = [player];
        execute_harvest_feeding_exchanges(&mut players, &[plan], &[None], &card_defs(), &[false])
            .unwrap();
        let p = &players[0];
        assert_eq!(p.supply.grain, 2);
        assert_eq!(p.supply.food, 0);
    }
}

/// Representative tests for the 畑上農作物の直接操作・収穫ルール変更
/// mechanism (Kanban t_27ddfef5): per-player harvest skip (C108 居候 state
/// route / E058 昼どきのビール plan route), per-player yield modification
/// (D072 厩舎肥料 / E073 大鎌 / E112 穀物泥棒 plan routes), and the one-off
/// single-player field phase (C072 収穫祭計画 / E025 豊作 route). The 18
/// target cards themselves are implemented in separate cards; these tests
/// pin the shared mechanism they consume.
#[cfg(test)]
mod field_stack_harvest_mechanism_tests {
    use super::*;
    use crate::model::{Animal, Config, Game, Pasture};

    fn cardless_game_in_harvest_round() -> Game {
        let mut game = Game::new(Config::default());
        game.public.round = 4;
        game
    }

    fn plant(game: &mut Game, player: usize, cell: usize, crop: Crop, remaining: u8) {
        game.public.players[player].farm[cell].tile = Tile::Field {
            crop: Some(crop),
            remaining,
        };
    }

    fn stack(game: &Game, player: usize, cell: usize) -> Option<(Crop, u8)> {
        crate::field_ops::field_stack(&game.public.players[player], cell)
    }

    fn breeding_plans(game: &Game) -> Vec<BreedingPlan> {
        game.public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect()
    }

    /// A pasture of two fenced-in cells holding two sheep, with room for one
    /// more, so `BreedingPlan::simple` produces a birth.
    fn sheep_pasture_with_room(player: &mut Player) {
        player.farm[10].tile = Tile::Pasture { id: 0 };
        player.farm[11].tile = Tile::Pasture { id: 0 };
        player.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
    }

    #[test]
    fn c108_skip_flag_consumes_the_whole_harvest() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 3);
        plant(&mut game, 1, 3, Crop::Vegetable, 2);
        // Enough stored food so feeding never eats the yielded crops.
        game.public.players[1].supply.food = 10;
        game.public.players[0].harvest_skip_pending = true;
        sheep_pasture_with_room(&mut game.public.players[0]);
        game.harvest(
            &[FeedingPlan::default(), FeedingPlan::default()],
            &breeding_plans(&game),
        )
        .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0, "a skipped harvest yields nothing");
        assert_eq!(p0.begging, 0, "a skipped harvest owes no food");
        assert_eq!(
            stack(&game, 0, 2),
            Some((Crop::Grain, 3)),
            "the standing crop stays on the field"
        );
        assert!(!p0.harvest_skip_pending, "the skip flag is consumed");
        assert_eq!(
            p0.animal_count(Animal::Sheep),
            2,
            "a skipped harvest breeds nothing"
        );
        // The other player harvests, feeds and breeds normally.
        let p1 = &game.public.players[1];
        assert_eq!(p1.supply.vegetable, 1);
        assert_eq!(stack(&game, 1, 3), Some((Crop::Vegetable, 1)));
    }

    #[test]
    fn e058_skip_yields_nothing_grants_one_food_and_keeps_feeding() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 3);
        game.public.players[0].played_cards.push("E058".into());
        game.public.players[0].supply.food = 6;
        sheep_pasture_with_room(&mut game.public.players[0]);
        let plan = FeedingPlan {
            e058_skip_field_and_breeding: true,
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0, "the field phase does not happen");
        assert_eq!(
            stack(&game, 0, 2),
            Some((Crop::Grain, 3)),
            "the standing crop stays"
        );
        // 6 food + 1 granted - 4 owed (2 family) = 3: feeding still happened.
        assert_eq!(p0.supply.food, 3);
        assert_eq!(p0.begging, 0);
        assert_eq!(
            p0.animal_count(Animal::Sheep),
            2,
            "the breeding phase is skipped"
        );
    }

    #[test]
    fn e058_skip_without_the_printed_card_is_rejected() {
        let mut game = cardless_game_in_harvest_round();
        let plan = FeedingPlan {
            e058_skip_field_and_breeding: true,
            ..Default::default()
        };
        assert!(game
            .harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .is_err());
    }

    #[test]
    fn d072_extra_field_harvests_add_one_yield_per_listed_field() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 2);
        plant(&mut game, 0, 3, Crop::Vegetable, 3);
        game.public.players[0].farm[4].stable = true;
        game.public.players[0].played_cards.push("D072".into());
        // Enough stored food so feeding never eats the yielded crops.
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            d072_extra_field_harvests: vec![3],
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        // Field 2 yields normally; field 3 yields normally plus the extra one.
        assert_eq!(p0.supply.grain, 1);
        assert_eq!(p0.supply.vegetable, 2);
        assert_eq!(stack(&game, 0, 2), Some((Crop::Grain, 1)));
        assert_eq!(stack(&game, 0, 3), Some((Crop::Vegetable, 1)));
    }

    #[test]
    fn d072_extra_harvests_beyond_the_unfenced_stable_count_are_rejected() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 2);
        plant(&mut game, 0, 3, Crop::Vegetable, 2);
        game.public.players[0].farm[4].stable = true;
        game.public.players[0].played_cards.push("D072".into());
        let plan = FeedingPlan {
            d072_extra_field_harvests: vec![2, 3],
            ..Default::default()
        };
        assert!(game
            .harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .is_err());
    }

    #[test]
    fn d072_extra_harvests_without_the_printed_card_are_rejected() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 2);
        let plan = FeedingPlan {
            d072_extra_field_harvests: vec![2],
            ..Default::default()
        };
        assert!(game
            .harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .is_err());
    }

    #[test]
    fn e073_full_harvest_field_yields_the_entire_stack() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 2);
        plant(&mut game, 0, 3, Crop::Vegetable, 3);
        game.public.players[0].played_cards.push("E073".into());
        // Enough stored food so feeding never eats the yielded crops.
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            e073_full_harvest_field: Some(3),
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 1, "the other field yields normally");
        assert_eq!(
            p0.supply.vegetable, 3,
            "the chosen field yields its entire stack"
        );
        assert_eq!(stack(&game, 0, 3), None, "the chosen field is emptied");
    }

    #[test]
    fn e112_leave_crop_yields_without_removing_the_stack() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 3);
        game.public.players[0].played_cards.push("E112".into());
        // Enough stored food so feeding never eats the yielded crops.
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            e112_leave_crop_fields: vec![2],
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 1, "the yield comes from the common stock");
        assert_eq!(
            stack(&game, 0, 2),
            Some((Crop::Grain, 3)),
            "the wheat stays standing on the field"
        );
    }

    #[test]
    fn d070_manure_places_one_vegetable_on_two_vegetable_fields_before_yields() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Vegetable, 2);
        plant(&mut game, 0, 3, Crop::Vegetable, 1);
        game.public.players[0].played_cards.push("D070".into());
        game.public.players[0].supply.grain = 1;
        // Enough stored food so feeding never eats the yielded crops.
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            d070_manure_fields: vec![2, 3],
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0, "the single grain payment is made");
        // 2+1 gained before the yields, minus one yield per field (2 and 1).
        assert_eq!(p0.supply.vegetable, 2, "both fields yield one vegetable");
        assert_eq!(stack(&game, 0, 2), Some((Crop::Vegetable, 2)));
        assert_eq!(stack(&game, 0, 3), Some((Crop::Vegetable, 1)));
    }

    #[test]
    fn d070_manure_may_target_one_field_or_none_at_all() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Vegetable, 2);
        plant(&mut game, 0, 3, Crop::Vegetable, 2);
        game.public.players[0].played_cards.push("D070".into());
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 10;
        // One field only: the printed 「1つだけ・使わないも可」.
        let plan = FeedingPlan {
            d070_manure_fields: vec![3],
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 0, "one grain still pays for one field");
        assert_eq!(p0.supply.vegetable, 2, "both fields yield normally");
        assert_eq!(
            stack(&game, 0, 3),
            Some((Crop::Vegetable, 2)),
            "the manured field holds one more good after its yield"
        );
        assert_eq!(
            stack(&game, 0, 2),
            Some((Crop::Vegetable, 1)),
            "the untouched field just yields"
        );
    }

    #[test]
    fn d070_manure_without_the_grain_is_rejected() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Vegetable, 1);
        game.public.players[0].played_cards.push("D070".into());
        // No grain: the printed payment cannot be made (spec test
        // D070-insufficient-grain).
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            d070_manure_fields: vec![2],
            ..Default::default()
        };
        assert!(game
            .harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .is_err());
    }

    #[test]
    fn d070_manure_without_the_printed_card_is_rejected() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Vegetable, 1);
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            d070_manure_fields: vec![2],
            ..Default::default()
        };
        assert!(game
            .harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .is_err());
    }

    #[test]
    fn d070_manure_rejects_a_field_without_a_standing_vegetable_crop() {
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Grain, 2);
        plant(&mut game, 0, 3, Crop::Vegetable, 1);
        game.public.players[0].played_cards.push("D070".into());
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 10;
        // The printed card only reaches 「野菜のある畑」.
        let plan = FeedingPlan {
            d070_manure_fields: vec![2, 3],
            ..Default::default()
        };
        assert!(game
            .harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .is_err());
    }

    #[test]
    fn d070_manure_plan_validates_the_distinct_cells_and_the_cap_of_two() {
        let plan = FeedingPlan {
            d070_manure_fields: vec![2, 3],
            ..Default::default()
        };
        assert!(plan.validate().is_ok());
        let mut too_many = plan.clone();
        too_many.d070_manure_fields = vec![2, 3, 4];
        assert!(too_many.validate().is_err());
        let mut twice = plan.clone();
        twice.d070_manure_fields = vec![2, 2];
        assert!(twice.validate().is_err());
        let mut out_of_range = plan.clone();
        out_of_range.d070_manure_fields = vec![15];
        assert!(out_of_range.validate().is_err());
    }

    #[test]
    fn d070_manure_plan_serializes_and_stays_backward_compatible() {
        let plan = FeedingPlan {
            d070_manure_fields: vec![2],
            ..Default::default()
        };
        let json = serde_json::to_string(&plan).unwrap();
        assert!(json.contains("d070_manure_fields"));
        let back: FeedingPlan = serde_json::from_str(&json).unwrap();
        assert_eq!(back.d070_manure_fields, plan.d070_manure_fields);
        // `#[serde(default)]`: a pre-D070 plan JSON (no such key) still loads,
        // with the route dormant.
        let mut value = serde_json::to_value(FeedingPlan::default()).unwrap();
        value
            .as_object_mut()
            .expect("plan object")
            .remove("d070_manure_fields");
        let back: FeedingPlan = serde_json::from_value(value).unwrap();
        assert!(back.d070_manure_fields.is_empty());
    }

    #[test]
    fn d070_manure_does_not_fire_when_the_field_phase_does_not_happen() {
        // E058 昼どきのビール: the field phase is skipped, so the moment the
        // card names (「畑フェイズが始まる前に」) never arrives.
        let mut game = cardless_game_in_harvest_round();
        plant(&mut game, 0, 2, Crop::Vegetable, 2);
        game.public.players[0].played_cards.push("D070".into());
        game.public.players[0].played_cards.push("E058".into());
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 6;
        let plan = FeedingPlan {
            e058_skip_field_and_breeding: true,
            d070_manure_fields: vec![2],
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 1, "no payment without a field phase");
        assert_eq!(
            stack(&game, 0, 2),
            Some((Crop::Vegetable, 2)),
            "no manure without a field phase"
        );
    }

    #[test]
    fn d070_manure_placed_goods_are_not_part_of_the_final_harvest_snapshot() {
        // The D070 route runs AFTER the D032 snapshot: goods placed during
        // the harvest are not "goods that stood before the final harvest".
        let mut game = Game::new(Config::default());
        game.public.round = 14;
        plant(&mut game, 0, 2, Crop::Vegetable, 2);
        game.public.players[0].played_cards.push("D070".into());
        game.public.players[0].supply.grain = 1;
        game.public.players[0].supply.food = 10;
        let plan = FeedingPlan {
            d070_manure_fields: vec![2],
            ..Default::default()
        };
        game.harvest(&[plan, FeedingPlan::default()], &breeding_plans(&game))
            .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(
            p0.field_goods_before_final_harvest,
            Some(2),
            "the snapshot counts the two goods standing before the route ran"
        );
        assert_eq!(
            stack(&game, 0, 2),
            Some((Crop::Vegetable, 2)),
            "manure (+1) then one yield (-1) leaves the stack as it stood"
        );
    }

    #[test]
    fn immediate_field_phase_yields_one_player_once_without_d032_bookkeeping() {
        let mut game = Game::new(Config::default());
        game.public.round = 14;
        plant(&mut game, 0, 2, Crop::Grain, 2);
        plant(&mut game, 1, 3, Crop::Vegetable, 1);
        game.immediate_field_phase(0).unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 1);
        assert_eq!(stack(&game, 0, 2), Some((Crop::Grain, 1)));
        assert_eq!(
            game.public.players[1].supply.vegetable, 0,
            "only the chosen player's farm yields"
        );
        assert!(
            p0.field_goods_before_final_harvest.is_none(),
            "the D032 final-harvest snapshot is the standard path's bookkeeping"
        );
        assert!(game.immediate_field_phase(2).is_err());
    }

    #[test]
    fn default_plans_keep_the_standard_harvest_and_d032_bookkeeping() {
        let mut game = Game::new(Config::default());
        game.public.round = 14;
        plant(&mut game, 0, 2, Crop::Grain, 1);
        // Enough stored food so feeding never eats the yielded crops.
        game.public.players[0].supply.food = 10;
        game.harvest(
            &[FeedingPlan::default(), FeedingPlan::default()],
            &breeding_plans(&game),
        )
        .unwrap();
        let p0 = &game.public.players[0];
        assert_eq!(p0.supply.grain, 1, "the default plan stays dormant");
        assert_eq!(stack(&game, 0, 2), None);
        assert_eq!(
            p0.field_goods_before_final_harvest,
            Some(1),
            "the D032 snapshot counts goods standing before the final harvest"
        );
    }

    #[test]
    fn mechanism_plan_fields_reject_duplicate_or_out_of_range_cells() {
        let plan = FeedingPlan {
            d072_extra_field_harvests: vec![2, 2],
            ..Default::default()
        };
        assert!(plan.validate().is_err());
        let plan = FeedingPlan {
            d072_extra_field_harvests: vec![crate::model::FARM_CELLS],
            ..Default::default()
        };
        assert!(plan.validate().is_err());
        let plan = FeedingPlan {
            e112_leave_crop_fields: vec![3, 3],
            ..Default::default()
        };
        assert!(plan.validate().is_err());
        let plan = FeedingPlan {
            e073_full_harvest_field: Some(crate::model::FARM_CELLS),
            ..Default::default()
        };
        assert!(plan.validate().is_err());
    }

    #[test]
    fn harvest_skip_pending_serializes_only_when_set() {
        // `#[serde(default, skip_serializing_if = ...)]` keeps pre-mechanism
        // saves byte-identical while the flag is unset.
        let p = Player::new(0, 0);
        let json = serde_json::to_string(&p).unwrap();
        assert!(!json.contains("harvest_skip_pending"));
        let mut p = p;
        p.harvest_skip_pending = true;
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains("harvest_skip_pending"));
        let back: Player = serde_json::from_str(&json).unwrap();
        assert!(back.harvest_skip_pending);
    }
}

#[cfg(test)]
mod e149_midnight_fencer_tests {
    use super::*;
    use crate::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::model::{Config, Tile};

    fn game_with_e149(players: usize) -> Game {
        let definition = CardDefinition {
            use_limit: None,
            id: "E149".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        };
        let mut game = Game::with_cards(
            Config {
                players,
                seed: 149,
                additional_action_space_enabled: false,
            },
            CardSet {
                definitions: vec![definition],
            },
        )
        .expect("E149 scenario game");
        game.public.players[0].played_cards.push("E149".to_owned());
        game
    }

    #[test]
    fn e149_only_triggers_at_the_start_of_the_final_harvest() {
        let mut game = game_with_e149(4);
        game.public.round = 13;
        game.apply_e149_midnight_fencer().unwrap();
        assert!(game.public.players[0].fences.is_empty());

        game.public.round = 14;
        game.apply_e149_midnight_fencer().unwrap();
        assert_eq!(game.public.players[0].fences.len(), 6);
        assert_eq!(game.public.players[0].supply.wood, 0);
    }

    #[test]
    fn e149_does_not_trigger_without_the_card_in_play() {
        let mut game = game_with_e149(4);
        game.public.round = 14;
        game.public.players[0].played_cards.clear();
        game.apply_e149_midnight_fencer().unwrap();
        assert!(game.public.players[0].fences.is_empty());
    }

    #[test]
    fn e149_two_player_budget_cannot_create_a_four_fence_pasture() {
        let mut game = game_with_e149(2);
        game.public.round = 14;
        for cell in &mut game.public.players[0].farm {
            cell.tile = Tile::Empty;
        }
        game.apply_e149_midnight_fencer().unwrap();
        assert!(game.public.players[0].fences.is_empty());
    }

    #[test]
    fn e149_can_exceed_fifteen_fences_but_not_its_twenty_one_limit() {
        let mut game = game_with_e149(4);
        game.public.round = 14;
        let owner = &mut game.public.players[0];
        for cell in &mut owner.farm {
            cell.tile = Tile::Empty;
        }
        let regions = vec![vec![1, 2, 3, 4, 9, 14]];
        owner.supply.wood = 14;
        crate::engine::build_pastures(owner, &regions, None).unwrap();
        assert_eq!(owner.fences.len(), 14);

        game.apply_e149_midnight_fencer().unwrap();
        assert!(game.public.players[0].fences.len() > 15);
        assert!(game.public.players[0].fences.len() <= 21);
        assert_eq!(game.public.players[0].supply.wood, 0);
    }
}
