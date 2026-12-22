//! Card-set metadata is supplied by callers; copyrighted card text is never bundled.
//! This is a deliberately small deterministic effect vocabulary, not a claim that
//! the full Agricola Revised deck has been implemented.
use crate::card_stack::CardStackToken;
use crate::model::{
    Animal, Crop, FirstRenovationStoneDiscount, Good, House, Improvement, Player,
    RoundSpacePayload, Space, Tile,
};
use crate::registry::{
    build_default_registry, card_set_from_pool, card_set_from_registry, CardId, CardPool,
    CardRegistry,
};
use rand::{seq::SliceRandom, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod after_worker_space;
mod animal_holding;
mod band_a;
mod band_b;
mod band_c;
mod band_d;
mod band_e;
mod card_set;
mod counter_cards;
#[cfg(test)]
mod place_on_round_spaces_tests;
mod play_cost;
mod presets;
mod scoring;
#[cfg(test)]
mod spend_resource_tests;
#[cfg(test)]
mod tests;
mod types;

pub use after_worker_space::*;
pub use animal_holding::*;
pub use band_a::*;
pub use band_b::*;
pub use band_c::*;
pub use band_d::*;
pub use band_e::*;
pub use card_set::*;
pub use counter_cards::*;
#[cfg(test)]
use play_cost::prerequisites_met;
pub use play_cost::*;
use play_cost::{accommodate_one_animal, pay_building_resources, safe_gain};
pub use presets::*;
use scoring::all_player_end_game_bonus_points;
pub use scoring::*;
pub use types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Occupation,
    MinorImprovement,
    /// A single card that represents several roles at once (D025 魔女の踊り場:
    /// a sowable card-field, an occupation, and a no-effect Fireplace major
    /// improvement). Role counting stays fail-closed: per BGG #2555413 the
    /// card counts as at most ONE of its roles per single condition check, and
    /// the per-check role-choice foundation is not implemented yet, so no
    /// counting helper may count a MultiType card toward a role automatically.
    /// Playability is also fail-closed: MultiType cards are playable only via
    /// the minor-improvement channel (`play_cost.rs` play-channel gate) and
    /// stay out of the deal pool until the multi-role foundation lands
    /// (`registry.rs::has_unwired_gameplay_effect`).
    MultiType,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardEffect {
    /// Test-only probe: an effect whose resolution requires a player decision.
    /// Compiled only in the crate's own test build, so the production card pool
    /// and `CardSet::content_hash` are unaffected. It exists so the dispatcher's
    /// Interrupt branch (handler -> `EffectResult::Pending` -> `PendingDecision`
    /// -> pause) is exercised end to end instead of being an untested path.
    #[cfg(test)]
    PendingProbe {
        options: Vec<(Good, u32)>,
    },
    OnPlayGain {
        good: Good,
        amount: u32,
    },
    AfterWorkerGain {
        space: Space,
        good: Good,
        amount: u32,
    },
    EndGameBonus {
        rule: ScoreBonusRule,
    },
    Prerequisite {
        rule: CardRequirement,
    },
    OnPlayGainPerStored {
        stored: Good,
        divisor: u32,
        good: Good,
        amount: u32,
    },
    OnPlayGainIfHouse {
        house: House,
        rooms: u8,
        good: Good,
        amount: u32,
    },
    StartRoundGain {
        good: Good,
        amount: u32,
        house: Option<House>,
        rooms: Option<u8>,
    },
    HarvestFieldGain {
        rule: HarvestFieldRule,
        good: Good,
        amount: u32,
    },
    /// B132 地主 (Estate Master): at each harvest field phase, if every
    /// farmyard space is used, gain `points_per_vegetable` bonus points per
    /// vegetable harvested this field phase (one per growing vegetable field
    /// at field-phase start, before crops are removed). Points accumulate in
    /// `Player::bonus_points` and count at final scoring; `card_points`
    /// (printed points only) is deliberately untouched because it must always
    /// equal the sum of printed points of played cards.
    HarvestFieldGainPointsIfFarmyardFull {
        points_per_vegetable: u32,
    },
    AfterWorkerGainIfUsed {
        space: Space,
        required_space: Space,
        good: Good,
        amount: u32,
    },
    Passive {
        rule: PassiveRule,
    },
    AfterClayConstructionGain {
        good: Good,
        amount: u32,
    },
    AfterHarvestBakeGain {
        amount: u32,
    },
    /// C111 小動物飼育員 (Small Animal Breeder): at each round start, if the
    /// owner's food stock is at least the current round number, gain `amount`
    /// of `good` (the printed card grants 1 food). The threshold is the round
    /// number, so this is expressed as its own variant instead of widening the
    /// serialized shape of `StartRoundGain` (existing saves and content hashes
    /// must keep their exact bytes). The official card text reads "Before the
    /// start of each round" (data/bga-card-specs/C111.json), so the judgement
    /// must see the food stock BEFORE the round's well food distribution
    /// lands — `Game::start_round` grants the delayed well after the
    /// round-start dispatch (docs/impl-source-check.md H-10);
    /// tests/c111_well_food_timing.rs pins the boundary.
    StartRoundGainIfFoodAtLeastRound {
        good: Good,
        amount: u32,
    },
    /// C116 調度品職人 (Furniture Maker): each time the owner plays an
    /// occupation AFTER this card, gain `amount` of `good` per food paid as
    /// that occupation's occupation cost (the food paid on the Lessons /
    /// ExtraLessons action space). The occupation's own printed cost is the
    /// separate "individual cost" of the 2016 Lookout appendix and never
    /// feeds this multiplier. Fired from the play dispatcher's after-play
    /// scan; the legacy `cards::play` helper does not re-scan earlier cards
    /// and therefore never fires it.
    AfterOccupationGainPerFoodCost {
        good: Good,
        amount: u32,
    },
    /// E111 世捨て人 (Recluse), round-start half: at each round start, if the
    /// owner has played no minor improvements, gain `amount` of `good`. The
    /// condition needs a card-definition lookup, so the generic condition
    /// scan reports it as triggerable and the handler performs the check.
    StartRoundGainIfNoMinorPlayed {
        good: Good,
        amount: u32,
    },
    /// E111 世捨て人 (Recluse), harvest half: at the start of each harvest
    /// (the field phase is the first step of the harvest), if the owner has
    /// played no minor improvements, gain `amount` of `good`. Like the round
    /// variant, the handler performs the definition-dependent check.
    HarvestFieldGainIfNoMinorPlayed {
        good: Good,
        amount: u32,
    },
    /// A117 木材調達人 (Wood Carrier): when playing this card, gain `amount`
    /// of `good` per improvement already in front of the owner (base
    /// improvements plus played minor-improvement cards; this card itself is
    /// an occupation and never counts).
    OnPlayGainPerImprovementPlayed {
        good: Good,
        amount: u32,
    },
    /// On-play gain scaled by a counted quantity: gain `amount` of `good` per
    /// unit of `count_kind` the player owns at play time.
    OnPlayGainPerCount {
        count_kind: CountKind,
        good: Good,
        amount: u32,
    },
    /// C007 刈り鋏 (Blade Shears): on play, the owner chooses one gain option.
    /// `amount` is a fixed gain unless `per_animal` is set, in which case the
    /// gained amount is `amount * player.animal_count(per_animal)` (e.g. "1
    /// food per sheep"). Resolved through the engine's `ChooseGain` pending
    /// decision; the legacy `cards::play` helper applies the first option.
    OnPlayChoiceGain {
        options: Vec<ChoiceGainOption>,
    },
    /// C001 オーバーホール (Overhaul): raze all fences, add up to `free_fences`
    /// free fences (max 15 total), and rebuild pastures while preserving animals.
    OnPlayRebuildPasturesWithFreeFences {
        free_fences: u8,
    },
    /// C008 植物性肥料 (Plant Fertilizer): add 1 good of the same type to each
    /// sown field with exactly 1 good remaining.
    OnPlayAddGoodToSingleRemainingFields,
    /// D001 ジグザグ鍬 (Zigzag Plow): optionally plow 1 empty farmyard cell
    /// that completes a 4-field S/Z zigzag tetromino.
    OnPlayPlowZigzagField,
    /// E003 脱穀棒 (Flail): return the owner's worker from `space` back home
    /// so it can be placed again this round.
    OnPlayReturnWorkerFromSpace {
        space: Space,
    },
    /// E004 落雷 (Lightning Strike): discard all grain from one sown grain field
    /// and gain `wood_per_grain` wood per discarded grain.
    OnPlayDiscardGrainFieldForWood {
        wood_per_grain: u32,
    },
    /// E005 夜の戦利品 (Night Loot): take 1 each of `count` distinct building
    /// resources from accumulation spaces with stock >= 1.
    OnPlayTakeDistinctBuildingResourcesFromAccumulations {
        count: u8,
    },
    /// C006 石取り作業 (Stone Clearing): on play, place `amount` of `good`
    /// (stone) on each of the owner's empty fields. Fields count as cultivated
    /// until the stones are harvested at the next field phase.
    OnPlayAddStoneToEmptyFields {
        good: Good,
        amount: u32,
    },
    /// C006 石取り作業 / C007 刈り鋏 (BGA spec `post_play.destination =
    /// "left_neighbor_hand"`): the card does not stay in front of the owner;
    /// after its play resolves, it is passed to the left neighbor's hand.
    /// This is zone-move metadata, not a resolvable effect: the engine's
    /// PlayMinor/PlayOccupation arms move the card after the play chain
    /// completes, and every dispatcher/policy match treats it as a no-op.
    PostPlayPassLeft,
    /// A004 幅木 (Baseboards): alternative play cost (`one_of` 2 food / 1 grain).
    OnPlayPayAlternativeCost {
        options: Vec<Vec<(Good, u32)>>,
    },
    /// A004 幅木 (Baseboards): gain 1 wood per room + 1 extra wood if rooms > family.
    OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople,
    /// A009 子供の動物市場 (Young Animal Market): exchange `give_amount` of `give`
    /// for `receive_amount` of `receive` (1 sheep -> 1 cattle).
    OnPlayExchangeAnimal {
        give: Animal,
        give_amount: u32,
        receive: Animal,
        receive_amount: u32,
    },
    /// B004 薪の山 (Wood Pile): gain 1 wood per own person currently on accumulation spaces.
    OnPlayGainWoodPerAccumulationSpace,
    /// C009 自動水受け皿 (Automatic Water Trough): if able to hold animals,
    /// optionally buy 1 animal from `options` for its food cost.
    OnPlayBuyAnimalWithFood {
        options: Vec<(Animal, u32)>,
    },
    /// D006 珪化木 (Petrified Wood): exchange up to `max_amount` of `give` 1-for-1 for `receive`.
    OnPlayExchangeUpTo {
        give: Good,
        receive: Good,
        max_amount: u32,
    },
    /// D008 シダの胞子 (Fern Seeds): immediately sow 1 `crop` onto an empty field.
    OnPlaySowCrop {
        crop: crate::model::Crop,
        max_fields: u8,
    },
    /// E009 物々交換所 (Bartering Hut): up to `max_exchanges` times, exchange
    /// 2/3/4 mixed building resources for 1 sheep/boar/cattle.
    OnPlayBarterBuildingResourcesForAnimals {
        max_exchanges: u8,
    },
    /// A145 綱作り (Ropemaker): at the end of each harvest (After phase of
    /// EventKind::Harvest), gain `amount` of `good`. The generic condition
    /// scan reports it as triggerable for Harvest; the handler performs the
    /// unconditional gain.
    AfterHarvestGain {
        good: Good,
        amount: u32,
    },
    /// C066 永遠のライ麦畑 (Eternal Rye Cultivation): at the end of each
    /// harvest, if the owner has at least `threshold` of `good`, gain
    /// `amount` of `gain`. The generic condition scan reports it as triggerable
    /// for Harvest; the handler performs the threshold check
    /// (same pattern as E111 世捨て人).
    AfterHarvestGainIfAtLeast {
        good: Good,
        threshold: u32,
        gain: Good,
        amount: u32,
    },
    /// C066 永遠のライ麦畑 (Eternal Rye Cultivation): at the end of each
    /// harvest, if the owner has at least `threshold` of `good`, the owner
    /// gains the printed bonus: below `upgrade_threshold` unconditionally
    /// `amount` of `gain`; at or above it the owner CHOOSES `amount` of
    /// `gain` OR `upgrade_amount` of `upgrade_gain`
    /// （「3以上ある場合は代わりに小麦1を得る」). The default (spec test
    /// C066-three and `SimpleHarvestDetails`) takes the upgrade gain; the
    /// `FeedingPlan` flag `c066_take_food_instead` opts back into the
    /// primary gain. PR #385 review finding (b): the previous two
    /// unconditional effects double-granted at grain>=3.
    AfterHarvestChooseGainIfAtLeast {
        good: Good,
        threshold: u32,
        gain: Good,
        amount: u32,
        upgrade_threshold: u32,
        upgrade_gain: Good,
        upgrade_amount: u32,
    },
    /// A118 樹木庭師 (Treegardener): optional exchange during harvest field
    /// phase. If the owner pays `cost_amount` of `cost`, gain `gain_amount`
    /// of `gain`. Executed plan-driven (FeedingPlan::a118_wood_buys, capped
    /// at 2 per harvest) by the engine's field phase; the dispatcher scan is
    /// dormant for this variant — see effect_condition_holds. The definition
    /// remains so the registry/draft catalog still describe the printed
    /// exchange. PR #385 review finding (c).
    HarvestFieldOptionalExchange {
        cost: Good,
        cost_amount: u32,
        gain: Good,
        gain_amount: u32,
    },
    /// C068 書棚 (Bookcase): each time the owner plays an occupation AFTER
    /// this card, gain `amount` of `good`. Fixed amount per occupation played,
    /// independent of the occupation's cost. Fired from the play dispatcher's
    /// after-play scan; the legacy `cards::play` helper does not re-scan earlier
    /// cards and therefore never fires it.
    AfterOccupationGain {
        good: Good,
        amount: u32,
    },
    /// C141 羊の世話人 / A050 ミルクがめ (self half): each time ANY player uses
    /// the specified space, the card owner gains `amount` of `good`. Unlike
    /// `AfterWorkerGain` which only fires when the card owner themselves uses
    /// the space, this variant fires for any player's use (including the owner).
    AfterAnyWorkerGain {
        space: Space,
        good: Good,
        amount: u32,
    },
    /// A050 ミルクがめ (others half): each time ANY player uses the specified
    /// space, all players EXCEPT the card owner gain `amount` of `good`.
    /// This is a separate variant to keep the effect vocabulary focused and
    /// avoid widening `AfterAnyWorkerGain` with an `others_amount` field.
    AfterAnyWorkerOthersGain {
        space: Space,
        good: Good,
        amount: u32,
    },
    /// D061 わらのたわら (Bale of Straw): at the start of each harvest, if the
    /// card owner has at least `threshold` fields sown with `crop`, gain
    /// `amount` of `good`. The condition is evaluated in the handler because
    /// it requires inspecting the player's farm state.
    HarvestStartGainIfFields {
        crop: Crop,
        threshold: u8,
        good: Good,
        amount: u32,
    },
    /// Unconditional resource gain at the start of each harvest (E061).
    HarvestStartGain {
        good: Good,
        amount: u32,
    },
    /// C083 若牛 (Early Cattle): on play, gain `amount` of `animal` (cattle).
    /// The player must provide an AnimalPlan for placement.
    OnPlayGainAnimal {
        animal: Animal,
        amount: u32,
    },
    /// C147 牛の飼育士 (Cowherd): each time the owner uses `space` (CattleMarket),
    /// gain `amount` of `animal` (cattle). The player must provide an AnimalPlan
    /// for placement.
    AfterWorkerGainAnimal {
        space: Space,
        animal: Animal,
        amount: u32,
    },

    /// B017 森林鋤 / B060 仕込み水: after using the trigger space, may pay cost
    /// to gain a resource or perform an action.
    AfterWorkerSpendPlowField {
        space: Space,
        good: Good,
        amount: u32,
        plow: u32,
    },

    /// B047 ニシン鍋: after using the trigger space, schedule food on the next N round spaces.
    AfterWorkerScheduleFood {
        space: Space,
        rounds: u32,
    },
    /// C124 石材輸入業者 (Stone Importer): in the breeding phase of each harvest
    /// (1st..=6th harvest = rounds 4, 7, 9, 11, 13, 14), optionally pay the
    /// harvest-specific food cost once to gain `gain_amount` of `gain_good`.
    HarvestBreedingOptionalBuy {
        food_costs_by_harvest: [u32; 6],
        gain_good: Good,
        gain_amount: u32,
    },
    /// D125 森林交易人 (Forest Trader): after using any listed accumulation
    /// space, optionally buy 1 building resource (wood/clay/reed for
    /// `wood_clay_reed_food_cost` food, or stone for `stone_food_cost` food).
    AfterWorkerOptionalBuyBuildingResource {
        spaces: Vec<Space>,
        wood_clay_reed_food_cost: u32,
        stone_food_cost: u32,
    },
    /// D092 児童相談員 (Child Ombudsman): from `min_round` onward, after any
    /// own worker action, if the owner has an empty room and fewer than 5
    /// family members, may grow family at the cost of `bonus_point_delta`
    /// bonus points (-2).
    AfterWorkerOptionalFamilyGrowthForPenalty {
        min_round: u8,
        bonus_point_delta: i32,
    },
    /// E144 セールスマン (Wares Salesman): whenever any player plays/builds a
    /// card or improvement that converts a building resource (Wood/Clay/Reed/
    /// Stone) to food, the owner receives 1 of that building resource and 1 Reed.
    OnAnyPlayerBuildingResourceConverterPlayed,
    /// A168 動物訓練士 (Animal Trainer): after using `space` (Lessons),
    /// optionally buy 1 sheep/boar/cattle for `sheep_food`/`boar_food`/`cattle_food` food.
    AfterWorkerOptionalBuyAnimalFromTable {
        space: Space,
        sheep_food: u32,
        boar_food: u32,
        cattle_food: u32,
    },
    /// A147 家畜追い (Animal Dealer): after using any animal market space,
    /// optionally pay `food_cost` food to buy 1 more animal of the same type.
    AfterAnimalMarketOptionalBuySameAnimal {
        food_cost: u32,
    },
    /// A093 ベッド造り (Bed Maker): after building at least 1 room, optionally
    /// pay `wood_cost` wood + `grain_cost` grain to take a room-requiring
    /// Family Growth action.
    AfterBuildRoomOptionalFamilyGrowth {
        wood_cost: u32,
        grain_cost: u32,
    },

    /// B051 採掘シャベル: after using the trigger space, gain food equal to the
    /// number of wild boars on your farm.
    AfterWorkerGainPerAnimal {
        space: Space,
        good: Good,
        per: u32,
    },

    /// B060 仕込み水: after using the trigger space, may pay grain to schedule food
    /// on the next N round spaces.
    AfterWorkerPayToScheduleFood {
        space: Space,
        pay_good: Good,
        pay_amount: u32,
        rounds: u32,
    },

    /// B063 味見: after using the trigger space, optionally exchange 1 grain for 4 food.
    AfterWorkerOptionalExchange {
        space: Space,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
    },
    /// B002 小牧場 (Mini Pasture): on play, fence `spaces` empty farmyard
    /// cell(s) into a pasture at no wood cost. The engine picks the cell
    /// deterministically (adjacent to an existing pasture when one exists);
    /// the rule itself lives in `engine::build_free_single_cell_pasture`.
    OnPlayBuildPasture {
        spaces: u8,
    },
    /// B003 密造酒 (Moonshine): on play, take one occupation from the owner's
    /// hand and either play it immediately by paying `food_cost` food, or pass
    /// it to the left neighbour. Hand-dependent: resolved by the play
    /// dispatcher's handler (`card_events`), not by the hand-less
    /// `apply_on_play_effects` projection path.
    OnPlayDrawPlayOrPassOccupation {
        food_cost: u32,
    },
    /// B005 経験の蓄積 (Store of Experience): on play, gain 1 of the good
    /// paired with the first band whose threshold covers the number of
    /// occupations still in the owner's hand (bands ascending, e.g.
    /// `[(4, stone), (5, reed), (6, clay), (7, wood)]`). Hand-dependent:
    /// resolved by the play dispatcher's handler.
    OnPlayGainByHandOccupationCount {
        bands: Vec<(u32, Good)>,
    },
    /// C143 石買い付け人 (Stone Buyer): on play, exchange `give_amount` of
    /// `give` for `receive_amount` of `receive`. If the payment resource is
    /// missing, the exchange does not fire (no partial exchange, no play
    /// failure). (B008 露店 used to be modelled this way; as of #2055 it pays
    /// its printed grain cost and gains 1 vegetable via OnPlayGain instead.)
    OnPlayExchangeGain {
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
    },
    /// B009 むち (Beating Rod): on play, gain `gain_amount` of `gain_good`,
    /// or pay `pay_amount` of `pay_good` to gain one `animal`. The engine
    /// deterministically exchanges whenever the payment resource is available;
    /// the animal is placed through the derived AnimalPlan (see the dispatcher
    /// handler for C083's vocabulary).
    OnPlayGainOrExchangeAnimal {
        gain_good: Good,
        gain_amount: u32,
        pay_good: Good,
        pay_amount: u32,
        animal: Animal,
    },
    /// A015 大工の手斧 (Carpenter's Axe): after the owner uses a wood accumulation
    /// space (Forest, Copse, Grove) with at least 7 wood in supply, optionally
    /// build 1 stable for 1 wood (instead of the normal 2 wood).
    AfterWorkerSpaceBuildStable {
        spaces: Vec<Space>,
        min_wood: u32,
        wood_cost: u32,
    },
    /// A018 車輪鋤 (Wheel Plow): once per game, when the owner is the first person
    /// to place a worker in a round and uses Farmland or Cultivation, plow 2 fields.
    AfterWorkerSpacePlowFields {
        spaces: Vec<Space>,
        amount: u32,
    },
    /// A021 家族向け住宅 (Family Friendly Home): after the owner uses Build Rooms
    /// while rooms exceed people, also Family Growth and gain 1 food.
    AfterWorkerSpaceFamilyGrowth {
        space: Space,
        food_amount: u32,
    },
    /// A023 採石事業所 (Stone Company): after the owner uses Western or Eastern
    /// Quarry, grant a Major or Minor Improvement action whose effective cost
    /// must spend at least 1 stone.
    AfterWorkerSpaceImprovementAction {
        spaces: Vec<Space>,
        must_spend_stone: bool,
    },
    /// A024 脱穀板 (Threshing Board): after the owner uses Farmland or Cultivation,
    /// grant an additional Bake Bread action.
    /// The handler gates on the shared `can_bake_bread` / `bake_bread_max`
    /// engine helpers (`src/engine/baking.rs`) — the same predicates and
    /// executor used by the generic grant-action path
    /// (`action_timing_ops.rs::GrantedTimingAction::BakeBread`) and by the
    /// typed `BakeBread` pending resolution — rather than a local
    /// improvement list.
    AfterWorkerSpaceBakeBread {
        spaces: Vec<Space>,
    },
    /// A109 小商人 (Small Trader): when an improvement is played from hand
    /// via a Major or Minor Improvement action, gain `amount` of `good`.
    /// Fired from the play dispatcher's after-play scan for improvements;
    /// the legacy `cards::play` helper does not re-scan earlier cards
    /// and therefore never fires it.
    AfterImprovementPlayedGain {
        good: Good,
        amount: u32,
    },
    /// D065 麦ふるい (Grain Sieve): during each harvest's field phase, if the
    /// grain gained THIS field phase (pre-harvest equal to the number of
    /// grain fields with a growing crop) is at least `threshold`, gain
    /// `amount` of `good`. The engine's field phase harvests exactly one
    /// grain per growing grain field AFTER this dispatch fires, so counting
    /// grain fields with `remaining > 0` here equals the grain this phase
    /// yields (pinned by comment and tests: the count is per FIELD, not per
    /// remaining unit). The condition needs farm state, so the generic
    /// condition scan reports it as triggerable and the handler performs
    /// the threshold check (same pattern as E111 世捨て人).
    HarvestFieldGainIfGrainHarvestedAtLeast {
        threshold: u32,
        good: Good,
        amount: u32,
    },
    /// A090 鋤職人 (Plow Driver): at each round start, if the owner lives in a
    /// stone house, may pay 1 food to plow exactly 1 field. Optional; the
    /// handler checks the house condition and resource availability.
    StartRoundPlowFieldIfHouse {
        house: House,
        food_cost: u32,
        fields: u32,
    },
    /// A151 吟遊楽人 (Minstrel): at each round start in rounds 1-4, if the round
    /// action space for that round is unused (no worker placed), copy its
    /// effect. The copied effect is resolved deterministically without placing
    /// a worker. Handled in the round-start dispatcher.
    StartRoundCopyUnusedRoundSpace {
        max_round: u8,
    },
    /// A152: play one occupation for the printed occupation fee if nobody
    /// returns home from either Lessons space.
    // Saved card definitions are content-hashed, including this wire name.
    #[serde(rename = "StartRoundPlayOccupationIfLessonsUnderused")]
    ReturningHomePlayOccupationIfLessonsEmpty {
        food_cost: u32,
    },
    /// B097 学者 (Scholar): at each round start, if the owner has a stone house,
    /// may either pay 1 food to play an occupation from hand, or pay the
    /// normal cost to play a minor improvement from hand. Optional; two
    /// distinct choices handled in the handler.
    StartRoundPlayCardIfStoneHouse {
        occupation_food_cost: u32,
    },
    /// B106 清廉潔白な人 (Moral Crusader): at each round start, if there are
    /// any goods on revealed round action spaces (accumulations), gain 1 food.
    /// Unconditional gain when condition met; checked in effect_condition_holds.
    StartRoundGainIfGoodsOnRoundSpaces {
        good: Good,
        amount: u32,
    },
    /// B135 栄養士 (Nutrition Expert): at each round start, may exchange 1
    /// animal of any owned type, 1 grain, and 1 vegetable for 5 food and 2
    /// points. Optional; the handler verifies all give resources are available
    /// before exchanging. Points are added immediately to card_points.
    StartRoundExchangeForFoodAndPoints {
        give_animal: bool,
        give_grain: u32,
        give_vegetable: u32,
        receive_food: u32,
        receive_points: i32,
    },
    /// C064 穀物蒸留酒製造所 (Corn Schnapps Distillery): at each round start,
    /// may pay 1 grain to place 1 food on each of the next 4 round action
    /// spaces. The food is added to those spaces' accumulations and will be
    /// available when those rounds are reached. Optional; handler checks grain
    /// availability and updates future round accumulations.
    StartRoundPlaceFoodOnNextRoundSpaces {
        grain_cost: u32,
        food_per_space: u32,
        num_spaces: u8,
    },
    /// B114 子なし (Childless): at each round start, if the owner has exactly
    /// `family` family members and at least `rooms_at_least` rooms, gain
    /// `amount` of `good`. Fired from the round-start After scan; the condition
    /// is judged inside the handler (E111/C111 pattern). The spec JSON's second
    /// step (choose 1 grain or 1 vegetable) has no choice-effect slot at this
    /// trigger and is recorded as needs_resolution in the PR — only the fixed
    /// food gain is implemented here.
    StartRoundGainIfFamilyAndRooms {
        family: u32,
        rooms_at_least: u8,
        good: Good,
        amount: u32,
    },
    /// A157 ボヘミアン (Bohemian): at each round start, if the Lessons space
    /// has at least `min` occupants (i.e. `public.used` contains Lessons),
    /// gain `amount` of `good`. The condition is judged inside the handler
    /// (E111/C111 pattern). NOTE: the engine clears `public.used` at the top
    /// of `start_round` before the round-start dispatch, so the handler only
    /// fires when a dispatch carries a non-empty used-space set — see the PR
    /// body for the recorded engine-timing needs_resolution.
    StartRoundGainIfLessonsOccupants {
        min: u32,
        good: Good,
        amount: u32,
    },
    /// A049 営巣地 (Nest Site): at each round start, if the `space`
    /// accumulation holds at least `min` AND grew this round (the per-round
    /// refill landed on a non-empty accumulation), gain `amount` of `good`.
    /// The condition is judged inside the handler from the public
    /// accumulations map threaded through `DispatchContext`.
    StartRoundGainIfAccumulationGrew {
        space: Space,
        min: u32,
        good: Good,
        amount: u32,
    },
    /// C067 ミネラルフィーダー (Mineral Feeder): at each round start, if the
    /// round does not end with a harvest (`!HARVEST_ROUNDS.contains(round)`)
    /// and the owner has at least `min` `animal` in pastures, gain `amount`
    /// of `good`. The condition is judged inside the handler (E111/C111
    /// pattern).
    StartRoundGainIfNoHarvestAndAnimals {
        animal: Animal,
        min: u32,
        good: Good,
        amount: u32,
    },
    /// B073 贈り物かご (Gift Basket): on play, if the owner has exactly
    /// `rooms` rooms, gain `amount` of `good`. The printed table
    /// (2 -> vegetable, 3 -> food, 4 -> grain, 5 -> vegetable; 1 each) is
    /// expressed as four effects of this variant, and only the one row whose
    /// room count matches the owner exactly resolves. A dedicated variant
    /// (instead of widening `OnPlayGainIfHouse`) keeps the serialized shape
    /// of existing variants byte-identical for saves and content hashes.
    OnPlayGainIfRoomCount {
        rooms: u8,
        good: Good,
        amount: u32,
    },
    /// C161 芋掘り (Potato Digger): on play, count the owner's empty
    /// (unplanted, stone-free) field tiles and grant the single highest
    /// matching `(min_empty_fields, amount)` tier of `good` (non-cumulative).
    /// A dedicated variant keeps the serialized shape of existing variants
    /// byte-identical for saves and content hashes.
    OnPlayGainByEmptyFields {
        good: Good,
        /// `(min_empty_fields, amount)` threshold rows; only the highest
        /// satisfied threshold's `amount` is granted.
        tiers: Vec<(u8, u32)>,
    },
    /// A140 ショベル運搬人 (Shovel Bearer): after the owner uses `space`
    /// (ClayPit or Hollow), gain `good` (food) equal to the clay standing on
    /// the OTHER clay accumulation space (ClayPit use reads Hollow, Hollow
    /// use reads ClayPit). The printed card pays the opposite accumulation's
    /// current clay count, so the amount is dynamic and deliberately not
    /// folded into `AfterWorkerGain`'s fixed `amount`: the handler reads it
    /// from the public accumulations map the after-worker dispatcher threads
    /// read-only through `DispatchContext`. Only available at 3+ players.
    AfterWorkerGainOtherAccumulationFood {
        /// The accumulation space the owner used (clay_pit or hollow).
        space: Space,
        /// The good granted (food on the printed card).
        good: Good,
    },
    /// A137 川辺の羊飼い (Riverside Shepherd): after the owner uses Sheep
    /// Market or Reed Bank, the owner MAY take 1 item from the OTHER space —
    /// 1 reed from Reed Bank when the Sheep Market was used, 1 sheep from the
    /// Sheep Market when the Reed Bank was used
    /// (data/bga-card-specs/A137.json, agricola.cloudfree.jp ?p=3288).
    ///
    /// `optional: true` / `decision_owner: owner` on the printed specification,
    /// so the take is the owner's choice: whenever the other space holds at
    /// least one item the after-worker scan pauses on a `PendingKind::Custom`
    /// decision (context type
    /// `after_worker_optional_take_other_accumulation`) and a decline changes
    /// nothing. Taking consumes 1 from that space's public accumulation — the
    /// goods map for the Reed Bank, the animal-market ledger for the Sheep
    /// Market — and grants it to the owner (reed into supply, sheep placed on
    /// the farm through the standard accommodation rules) on
    /// `apply_pending_resolution`, never twice across replay/resume.
    AfterWorkerOptionalTakeOtherAccumulation {
        /// The paired animal-market space (Sheep Market: 1 sheep to the farm).
        sheep_market: Space,
        /// The paired goods-accumulation space (Reed Bank: 1 reed to supply).
        reed_bank: Space,
    },
    /// C142 てき屋 (Market Crier): each time the OWNER uses `space`
    /// (GrainSeeds), the owner may take `owner_goods` as an all-or-nothing
    /// bundle; if taken, every OTHER player gains `others_amount` of
    /// `others_good`. Part of the bundle or other-players-only gain is
    /// impossible by construction. Resolved as one atomic effect: the owner's
    /// yes/no decision pauses the after-worker chain through
    /// `PendingKind::Custom` (context type `after_worker_optional_bundle_gain`)
    /// and both halves grant together on `apply_pending_resolution`, never
    /// half and never twice across replay/resume.
    AfterWorkerOptionalBundleGain {
        /// The action space the owner must use for this to fire.
        space: Space,
        /// Goods the owner may take as one all-or-nothing bundle.
        owner_goods: Vec<(Good, u32)>,
        /// Good granted to every player except the owner, only when the
        /// bundle is taken.
        others_good: Good,
        /// Amount of `others_good` granted to each other player.
        others_amount: u32,
    },
    /// D012 搾乳所 (Milking Place): +1 food in the feeding phase of each
    /// harvest (automatic, no decision). Resolved plan-free by the engine's
    /// harvest step; the phase scan stays dormant.
    HarvestFeedingGain {
        /// If set, the good granted each feeding phase (D012).
        good: Option<Good>,
        /// Amount of the good granted.
        amount: u32,
    },
    /// Feeding-phase owner-chosen exchanges (A062, C055, C059, C063, D062,
    /// D084): the owner chooses one printed option (or declines). Executed
    /// plan-driven via `FeedingPlan` by the engine's harvest step; the phase
    /// scan stays dormant.
    HarvestFeedingOptionalExchange {
        options: Vec<FeedingExchangeOption>,
    },
    /// A002 移動耕作 (Shifting Cultivation) / B068 マメ畑 (Beanfield) /
    /// C017 新しい畑 (Newly-Plowed Field): on play, plow `fields` field(s)
    /// on the owner's farm. `adjacent=false` allows a field that does not
    /// touch an existing one (C017 prints "it need not be adjacent to
    /// another field"); `vegetable_only=true` marks the field as
    /// vegetable-only (B068: "this card becomes 1 field where only
    /// vegetables can be planted"). Like `OnPlayGainAnimal`, the play
    /// executor cannot represent a play-time pause, so the placement is
    /// derived deterministically from the board — see
    /// [`crate::engine::auto_plow_fields`].
    OnPlayPlowField {
        fields: u32,
        adjacent: bool,
        vegetable_only: bool,
    },
    /// A001 雨除け (Shelter) / C002 厩 (Stable) / E001 簡易納屋 (Pole Barns):
    /// on play, build up to `amount` stables, paying `wood_cost` wood per
    /// stable when non-zero (all three cards print wood_cost 0 — the stable
    /// itself is free while the card cost is still paid). Each stable must
    /// stand on a legal site within `scope` (A001 restricts placement to the
    /// cell of a fenced one-cell pasture). The printed effect leaves placement
    /// to the player; the play executor cannot represent a play-time pause
    /// (Issue #268 R2-P0-2), so sites are picked deterministically (first
    /// legal cell in farm order) and the build stops when no legal site
    /// remains — the play itself always succeeds. The rule itself lives in
    /// `engine::free_stable_site_candidates` / `engine::build_free_stable`.
    OnPlayBuildStable {
        amount: u32,
        wood_cost: u32,
        scope: StablePlacementScope,
    },
    /// A139: immediately choose a Fireplace using the normal major-improvement
    /// market and payment (post-play decision, not another worker placement).
    OnPlayBuildFireplace,
    /// D003: optionally sow one field before handing this card to the left.
    OnPlayFurrows,
    /// Card-triggered `operation: renovate` on play (e.g., A013 Renovation
    /// Company, B088 Established Person, E002 Renovation Materials, E094
    /// Prophet). Mandatory (`optional: false`) renovations execute immediately
    /// in `TriggerPhase::Before`; optional (`optional: true`) renovations pause
    /// right after the card play (`ChainStep::AfterCardPlay`) with
    /// `PendingKind::Renovate` before `AfterClayConstruction` so the owner can
    /// choose whether to renovate (and confirming triggers all
    /// `AfterRenovation*` cards).
    OnPlayRenovate {
        cost: RenovateCost,
        optional: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target_house: Option<House>,
    },
    /// A066 餌皿 (Feeding Dish): after the owner uses a sheep/pig/cattle
    /// market, if the owner already keeps that animal type
    /// (`player.animal_count(kind) > 0` after the event resolves — animals
    /// taken at that same market count), gain `amount` of `good` (printed:
    /// 1 grain). One variant per market fixes the space→animal mapping; no
    /// new persistent field or PendingDecision is introduced.
    AfterWorkerGainIfOwnsAnimal {
        space: Space,
        animal: Animal,
        good: Good,
        amount: u32,
    },
    /// B143 粘土守 (Clay Warden): on any player's use of `space` (Hollow),
    /// each non-actor owner gains `base_good` x `base_amount`; additionally,
    /// each non-actor owner gains `extra_3p_good` x `extra_3p_amount` in a 3p
    /// game, or `extra_4p_good` x `extra_4p_amount` in a 4p game. The actor
    /// never gains from this effect. 2p ineligibility is expressed by a
    /// separate `Prerequisite { MinimumPlayers(3) }` effect, not by this
    /// variant, so the variant itself is player-count agnostic and reads the
    /// count from `players.len()` at dispatch time.
    AfterAnyWorkerGainByCountIfNotActor {
        space: Space,
        base_good: Good,
        base_amount: u32,
        extra_3p_good: Good,
        extra_3p_amount: u32,
        extra_4p_good: Good,
        extra_4p_amount: u32,
    },
    /// A068 アスパラガスの贈り物 (Asparagus Gift): each time the owner builds a
    /// number of fences equal to or greater than the current round number,
    /// gain `amount` of `good` (printed: 1 vegetable). "A number of fences"
    /// is the number built by THAT fence-building action (official card text),
    /// not the standing fence total, and it is not limited to the Fencing
    /// action space: worker actions that build fences (Fencing,
    /// FarmRedevelopment) fire it. `built == 0` or `built < round` does not
    /// fire. The `space` field records the original space binding for
    /// serialization compatibility and is no longer used as the gate; the
    /// gate is the pre-action fence snapshot carried by the dispatcher. The
    /// owner-side play-time precondition ("at least one empty field") is a
    /// separate `Prerequisite { MinimumEmptyFields(1) }` effect, so this
    /// variant needs no new persistent field or PendingDecision.
    AfterWorkerGainIfFencesAtLeastRound {
        space: Space,
        good: Good,
        amount: u32,
    },
    /// On-play per-good threshold gain: for each good in `goods`, if the
    /// owner already holds at least `threshold` of it, gain `amount` of
    /// that good. Judged per good against the owner's own supply (not
    /// resource totals); goods below threshold grant nothing. No new
    /// persistent field or PendingDecision. Used by B105
    /// (food/grain/vegetable/reed/wood, threshold 2, amount 1) and E006
    /// (wood/clay/reed/stone, threshold 4, amount 1).
    OnPlayGainEachWithAtLeast {
        goods: Vec<Good>,
        threshold: u32,
        amount: u32,
    },
    /// A006 納屋 (Storage Barn): on play, gain 1 of the good paired with
    /// each paired major improvement the owner already owns — the printed
    /// 「大きい進歩の井戸、家具製作所、製陶所、カゴ製作所のいずれかがあれば、
    /// すぐに石材、木材、レンガ、葦の対応する1つをそれぞれ得る」 is the
    /// spec's `gain_matching_improvement` pair list (Well→stone,
    /// Joinery→wood, Pottery→clay, Basketmaker's Workshop→reed). Judged
    /// against the owner's built majors (`Player::improvements`) at play
    /// time: every owned pair grants exactly 1 of its good, unowned pairs
    /// and other improvements (fireplaces, ovens) grant nothing. Mandatory
    /// (spec `optional: false`), so no choice/decline branch exists.
    /// Mirrored by `apply_on_play_effects` and the play dispatcher's
    /// Before scan. Spec: data/bga-card-specs/A006.json.
    OnPlayGainPerMatchingImprovement {
        pairs: Vec<(Improvement, Good)>,
    },
    /// D054 マスの池 (Trout Pool): at each round start, if the `space`
    /// accumulation holds at least `min`, gain `amount` of `good` from the
    /// general supply. Unlike A049 営巣地 (`StartRoundGainIfAccumulationGrew`)
    /// there is no "grew this round" requirement: the printed card pays on the
    /// standing accumulation alone. The condition is judged inside the handler
    /// from the public accumulations map the round-start dispatcher threads
    /// read-only through `DispatchContext` (runtime-only, never serialized);
    /// the map is never mutated, and any dispatch path without the map grants
    /// nothing.
    StartRoundGainIfAccumulationAtLeast {
        space: Space,
        min: u32,
        good: Good,
        amount: u32,
    },
    /// A052 手投げ斧 (Throwing Axe): after the owner uses a wood accumulation
    /// space (`space` = Forest / Copse / Grove) while the boar accumulation on
    /// the `accumulation` animal market (PigMarket) holds at least `min`, gain
    /// `amount` of `good` (printed: 2 food). The space gate is judged by the
    /// generic condition scan; the handler reads the animal-market ledger the
    /// after-worker dispatcher threads read-only through `DispatchContext` —
    /// a missing entry or a count below `min` grants nothing, and the gain
    /// lands on the card owner only (this handler is reached solely for the
    /// owner's own played cards). The count is read after the worker action
    /// resolved (after_event snapshot); the triggering action itself never
    /// touches the pig market, so the standing count is the current one.
    AfterWorkerGainIfAnimalAccumulationAtLeast {
        /// The wood accumulation space the owner used (forest, copse, grove).
        space: Space,
        /// The animal market whose accumulation is read (pig_market).
        accumulation: Space,
        /// Minimum standing animals required (1 on the printed card).
        min: u32,
        good: Good,
        amount: u32,
    },
    /// On-play resource exchange: deduct `give` resources and grant `receive` resources.
    /// Used for A036 ファサード彫刻 (food -> points, capped), D009 獲物の交換
    /// (sheep -> boar + cattle).
    /// If `give_is_cost` is true, the `give` resources are assumed to have been paid as the card's play cost
    /// and are not deducted again. If false, `give` is deducted now.
    /// `cap` limits the exchange amount for optional variable exchanges (A036: completed harvests).
    OnPlayExchange {
        give: Vec<ExchangeResource>,
        receive: Vec<ExchangeResource>,
        give_is_cost: bool,
        optional: bool,
        cap: Option<u32>,
    },
    /// D081 屋根梯子 (Roof Ladder): at the end of each renovation (the clay
    /// construction trigger whose pre-action house differs in material from
    /// the house after it), gain `amount` of `good` (printed card: 1 stone).
    /// Fires from the existing `EventKind::ClayConstruction` After scan; the
    /// renovation identification reuses the same trigger data as the legacy
    /// `AfterClayConstructionGain` arm (site plus the pre-action player
    /// snapshot) without adding an event kind or an event field.
    AfterRenovationGain {
        good: Good,
        amount: u32,
    },
    /// B016 解体ハンマー (Mining Hammer): after each renovation the owner MAY
    /// build up to `free_stables` stables without paying wood (printed card:
    /// 1 stable at wood cost 0). The construction is optional, so the handler
    /// pauses on a `PendingKind::AfterRenovationBuildStable` decision when the
    /// dispatch can represent a pause (main's chosen-order pause contract),
    /// and declines when it cannot (one-shot `apply`: the headless default in
    /// `PendingKind::default_resolution`).
    AfterRenovationBuildStable {
        free_stables: u32,
    },
    /// B049 天秤 (Scales): each time the owner places an occupation or a
    /// minor improvement AFTER this card, if the counts of improvements in
    /// front (base improvements + played minor-improvement cards) and
    /// occupations are equal, gain `amount` of `good`. Fired from the play
    /// dispatcher's two dedicated after-play scans (the occupation scan and
    /// the improvement scan); the legacy `cards::play` helper does not
    /// re-scan earlier cards and therefore never fires it. The comparison
    /// reads the state AFTER the new card's zone move, so both counts
    /// include the newly placed card (snapshot=after_event).
    AfterPlacementGainIfImprovementsEqualOccupations {
        good: Good,
        amount: u32,
    },
    /// B071 収穫小屋 (Harvest House): on play, when the number of completed
    /// harvests equals the number of occupations the owner has played, gain
    /// `amount` of `good`. The printed card grants 1 food + 1 grain + 1
    /// vegetable, so the definition carries three effects of this variant
    /// (one per good). The condition is judged inside the handler (E111/C111
    /// pattern): the completed-harvest count needs `HARVEST_ROUNDS` and the
    /// current round, and the occupation count needs a card-definition lookup
    /// (`occupation_count`, which never counts this minor improvement itself).
    OnPlayGainIfHarvestsEqualOccupations {
        good: Good,
        amount: u32,
    },
    /// A153 豚持ち (Pig Owner) / B154 羊持ち (Sheep Keeper): after any animal
    /// acquisition applied through `place_animals`, if the card owner has at
    /// least `threshold` of `animal`, award `points` bonus points (and `food`
    /// food when non-zero) to the owner. Re-evaluated on every acquisition
    /// scan; awarded once per game per card (tracked on
    /// `Player::animal_acquisition_bonus_fired`).
    ///
    /// Fire routes: market/accumulation spaces (`engine::execute_work`),
    /// card-granted placement (`engine::place_animals` via on-play and the
    /// pending-resolution path), and breeding births (`harvest::harvest`).
    /// Each calls `card_events::award_animal_acquisition_bonuses` directly
    /// after placement — no new event site, no serialization change.
    ///
    /// Serialization compatibility: appended as the final variant so that
    /// existing variants' serialized representation is unaffected.
    AfterAnimalAcquisitionBonusPoints {
        animal: Animal,
        threshold: u32,
        points: i32,
        food: u32,
    },
    /// A065 ペレット種子: before an unconditional sow action, gain `amount` of `good`.
    /// Fired from the after-worker scan when the action space is a sow space and
    /// the action detail confirms a sow occurred (not bake-only).
    /// `trigger: before_bake_bread`: immediately before the owner executes a
    /// Bake Bread action, grant `amount` of `good` for each of the owner's
    /// family members currently occupying an accumulation space (e.g. B067 手押し台車).
    BeforeBakeGainPerAccumulationWorker {
        good: Good,
        amount: u32,
    },
    /// `trigger: before_bake_bread`: immediately before the owner executes a
    /// Bake Bread action, optionally exchange `pay_amount` of `pay_good` for
    /// `gain_amount` of `gain_good` (e.g. D066 陶磁器).
    BeforeBakeOptionalExchange {
        pay_good: Good,
        pay_amount: u32,
        gain_good: Good,
        gain_amount: u32,
    },
    AfterSowGain {
        good: Good,
        amount: u32,
    },
    /// Historical E050: only the worker-space scan paid for a sow.
    /// Keep this variant intact for embedded card sets in v5 saves.
    AfterSowGainPerDistinctCrop {
        amount: u32,
    },
    /// A040 陶工の中庭 (Potter's Yard): place 1 clay on every unused farm
    /// space. The clay is taken (into the owner's supply) when the space is
    /// used; see `engine::take_clay_from_cells`.
    PlaceClayOnUnusedFarmyard,
    /// E096 長老 (Elder): this occupation may be played at the start of round
    /// 1's labour phase without placing a person. It has no other effect, so
    /// the handler is a marker only (the free-play timing itself is not yet
    /// expressible in the engine's action vocabulary).
    FreePlayRoundOneLaborStart,
    /// E033 ビーバーの巣 (Beaver Colony), second half: +1 bonus point each
    /// time the owner gains reeds from an action space.
    AfterWorkerBonusPoints {
        space: Option<Space>,
        amount: u32,
    },
    /// B149 屋外飼育人 (Open Air Farmer): remove 3 stables from the farm, pay
    /// 2 wood, and build one pasture covering exactly 2 farm spaces.
    OpenAirFarmer,
    /// D007 三つ又の矛 (Trident): on play, gain `amount` of `good` when the
    /// current round is exactly `round`. Four effects express the printed
    /// round/food table (3/6/9/12 -> 3/4/5/6); the play-time condition scan
    /// resolves only the current round's row. The legacy `cards::play`
    /// projection has no round context and therefore never fires it.
    ///
    /// Serialization compatibility: appended as the final variant so existing
    /// variants' serialized representation is unaffected.
    OnPlayGainIfRound {
        round: u8,
        good: Good,
        amount: u32,
    },
    /// A135 家畜官 (Animal Reeve): on play, if the number of remaining
    /// rounds (including the current round) exactly equals `remaining_rounds`,
    /// gain `amount` of `good`. The printed table (1->1, 3->2, 6->3, 9->4 wood)
    /// is expressed as four effects of this variant, and only the one row whose
    /// remaining-rounds count matches the owner exactly resolves. A dedicated
    /// variant (instead of widening `OnPlayGainIfHouse`) keeps the serialized
    /// shape of existing variants byte-identical for saves and content hashes.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    OnPlayGainIfRemainingRounds {
        remaining_rounds: u8,
        good: Good,
        amount: u32,
    },
    /// B054 肥料運搬車 (Tumbrel): after each unconditional Sow resolved through
    /// the engine's sow sites (`engine::sow`), the owner gains `amount` of
    /// `good` per stable standing on their farm (printed: 1 food per stable).
    /// Zero stables grant nothing. Fired from the after-sow dispatcher
    /// (`EventKind::AfterSow`) for the player who performed the Sow.
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay byte-identical.
    AfterSowGainPerStable {
        good: Good,
        amount: u32,
    },
    /// B117 情報屋 (Informant): at the end of each work phase, if the owner
    /// holds strictly more `good` than `than` in supply (printed: more stone
    /// than clay), gain `amount` of `gain` (printed: 1 wood). Fired from the
    /// end-of-work-phase dispatcher (`EventKind::WorkPhaseEnd`) for every
    /// player. Equal counts do not fire (the printed condition is strict).
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay byte-identical.
    AfterWorkPhaseGainIfResourceGreaterThan {
        good: Good,
        than: Good,
        gain: Good,
        amount: u32,
    },
    /// B160 飲み屋の亭主 (Pub Owner): at the end of each work phase, if every
    /// space in `spaces` is occupied (printed: Forest / Clay Pit / Reed Field
    /// all used), gain `amount` of `good` (printed: 1 grain). Fired from the
    /// end-of-work-phase dispatcher (`EventKind::WorkPhaseEnd`) for every
    /// player. Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay byte-identical.
    /// A107 待ち構え (Catcher) / A163 熟練建築家 (Building Expert): after the
    /// owner places their Nth worker of the round (1-indexed; `tiers[N-1]` is
    /// that ordinal's reward) on an accumulation space accepted by `matcher`,
    /// grant that ordinal's goods to the card owner. Fired by the after-worker
    /// phase scan (`EventKind::WorkerPlaced`); the ordinal is threaded through
    /// `DispatchContext::worker_ordinal`. Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// byte-identical.
    AfterWorkerOrdinalAccumulationGain {
        matcher: AccumulationMatcher,
        /// `tiers[ordinal - 1]` holds `(required pre-placement count of the
        /// used accumulation space, goods granted)`. `None` as the count
        /// accepts any amount (A163/E116); `Some(n)` requires exactly `n`
        /// standing before the action took it (A107). A missing row grants
        /// nothing.
        tiers: Vec<OrdinalTier>,
    },
    /// A146 倉庫管理係 (Storehouse Steward) / B162 伐採人 (Forest Clearer) /
    /// D140 大口たたき (Loudmouth) / D143 木材裁断師 (Tree Cutter) /
    /// D146 荷物運搬人 (Porter) / E055 石の堰 (Stone Weir): after the owner
    /// uses an accumulation space accepted by `matcher`, compare the space's
    /// PRE-placement count (accumulation spaces pay out everything, so the
    /// pre-count equals the amount taken by the action) against `tiers` and
    /// grant the first matching row. `Exact` matches the count exactly (A146
    /// 2/3/4/5 food, B162 2/3/4 wood, E055 0/1/2/3 food); `AtLeast` uses the
    /// single row as a minimum (D140 4+, D143 3+, D146 4+). `bonus_same_good`
    /// grants that many extra of the used space's own good (D146: the same
    /// building material). The pre-count snapshot travels in
    /// `DispatchContext::previous_accumulations` / `previous_animal_accumulations`.
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay byte-identical.
    AfterWorkerAccumulationCountGain {
        matcher: AccumulationMatcher,
        mode: AccumulationCountMode,
        tiers: Vec<(u32, Vec<(Good, u32)>)>,
        bonus_same_good: u32,
    },
    /// B161 軟弱者 (Weakling): on each of the owner's own worker placements, if
    /// some accumulation space holding at least `min` goods was NOT the space
    /// the owner just used, grant `gains`. The check uses the pre-placement
    /// snapshot, so a player who did use that space gains nothing. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterWorkerUnusedAccumulationAtLeastGain {
        min: u32,
        gains: Vec<(Good, u32)>,
    },
    /// D164 ペット育成人 (Pet Grower): after the owner uses `space` (an animal
    /// market), if the owner keeps no animals at home afterwards (animals
    /// taken at that same market resolve before the after-worker scan, so they
    /// count), grant `amount` of `animal`. Appended at the enum tail so
    /// existing serde variants, saved-game bytes and `CardSet::content_hash`
    /// stay byte-identical.
    /// D165 猪追い (Pig Stalker): after the owner uses an animal accumulation
    /// space (`SheepMarket`/`PigMarket`/`CattleMarket`), if the owner occupies
    /// an immediately above or below action space on the 2016 Revised board,
    /// gain `amount` of `animal` (1 boar; at most once even if both are occupied).
    AfterWorkerAnimalMarketAdjacentGain {
        animal: Animal,
        amount: u32,
    },
    AfterWorkerGainAnimalIfHomeEmpty {
        space: Space,
        animal: Animal,
        amount: u32,
    },
    /// C058 木彫 (Woodcraft): after the owner uses an accumulation space
    /// accepted by `matcher` (printed: a wood accumulation space), if the
    /// owner's own stock of `good` (printed: wood) is at most `max` AFTER the
    /// action resolved, grant `gains` (printed: 1 food). Appended at the enum
    /// tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterWorkerGainIfStockAtMost {
        matcher: AccumulationMatcher,
        good: Good,
        max: u32,
        gains: Vec<(Good, u32)>,
    },
    /// E059 刃付き櫛 (Comb and Cutter): after the owner uses `space` (printed:
    /// Day Laborer), grant `amount` of `good` per animal standing on `market`
    /// (printed: the sheep market), capped at `cap`. Appended at the enum tail
    /// so existing serde variants, saved-game bytes and `CardSet::content_hash`
    /// stay byte-identical.
    AfterWorkerGainPerMarketAnimal {
        space: Space,
        market: Space,
        good: Good,
        amount: u32,
        cap: u32,
    },
    /// E067 穀物袋 (Grain Bag): after the owner uses `space` (printed: the
    /// Grain Seeds space), grant `amount` of `good` per baking improvement the
    /// owner already owns (fireplace / cooking hearth / clay oven / stone
    /// oven family). Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay byte-identical.
    AfterWorkerGainPerBakingImprovement {
        space: Space,
        good: Good,
        amount: u32,
    },
    EndOfWorkPhaseGainIfSpacesOccupied {
        spaces: Vec<Space>,
        good: Good,
        amount: u32,
    },
    /// Mandatory gain during the pre-harvest returning-home stages.
    ReturningHomeGainIf {
        condition: crate::returning_home::ReturningHomeGainCondition,
        good: Good,
        amount: u32,
    },
    /// A151 吟遊楽人 (Minstrel): during returning-home phase, may copy an effect
    /// from an unused round action space. Resolved voluntarily without placing a
    /// worker. Handled in the returning-home dispatcher.
    ReturningHomeCopyEffect {
        max_round: u8,
    },
    /// A019 手押し鋤 / A044 池の小屋 / A047 格子垣 / B020 鎖状農具 / B045 イチゴ花壇 / D043 ウサギ小屋
    /// (spec `place_on_round_spaces`): on play, place `payloads` on upcoming
    /// round spaces and record them on the owner
    /// ([`crate::model::Player::round_space_deliveries`]). `targets` is always
    /// a set of round OFFSETS from the round in which the card is played
    /// (offset 1 = the next round), never "the rounds that remain".
    ///
    /// `payloads.len()` is either 1 (every target round receives the same
    /// payload — A019's field tile, A044/A047/B045's food) or equals the
    /// number of target rounds (D043 ウサギ小屋 places 0, 1, 2, 3 food). A
    /// target round past the last one (14) is dropped by the schedule helper,
    /// as is a zero-amount payload: nothing is stored for a round that never
    /// starts or grants nothing.
    ///
    /// Round-start collection is the sibling variant
    /// [`CardEffect::StartRoundCollectOwnRoundSpace`]. Appended at the enum
    /// tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    OnPlayPlaceOnRoundSpaces {
        /// Round offsets from the play round (each >= 1).
        targets: RoundSpaceTargets,
        /// One payload per target round; a single entry is repeated.
        payloads: Vec<RoundSpacePayload>,
        /// An optional future action; absent for legacy automatic deliveries.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        action: Option<crate::model::RoundSpaceAction>,
        /// Goods are taken from the owner's stock when true.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        from_supply: bool,
    },
    /// Round-start half of [`CardEffect::OnPlayPlaceOnRoundSpaces`]: at each
    /// round start, collect everything THIS card placed on the current
    /// round's space. Goods go to the owner's supply, animals use the
    /// deterministic animal-placement policy, and a field tile is plowed with
    /// the engine's deterministic placement policy
    /// (`Player::plow_field`, the same first-legal-cell rule
    /// `engine::auto_plow_fields` documents) and a farm with no legal cell
    /// keeps the printed "may" by simply plowing nothing.
    ///
    /// The printed texts are permissive (A019: 自分の農場に置ける / B020:
    /// 耕せる), the spec JSON records `optional: false`; the engine never
    /// fails here, so no PendingDecision is needed at the round-start
    /// dispatcher, which cannot represent a pause.
    ///
    /// Food delivery cards include A044/A047/B045/D043; field-tile cards are
    /// A019/B020. Only this card's own deliveries are taken, so two overlapping
    /// cards never consume each other's markers. Appended at the enum tail so
    /// existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    StartRoundCollectOwnRoundSpace,
    /// B041 ハウベルグ (Hauberg): on play, the owner chooses which payload
    /// starts a four-round alternating sequence. The engine converts this
    /// choice metadata into `OnPlayPlaceOnRoundSpaces` before dispatch. The
    /// corresponding action detail is `PlayMinorRoundSpaceOrder`; the card
    /// remains a single definition. Appended to keep existing serialized
    /// effect variants stable.
    OnPlayPlaceAlternatingPayloads {
        rounds: u8,
        first: RoundSpacePayload,
        second: RoundSpacePayload,
    },
    /// A161 菜園の世話人: after the owner uses an accumulation space, gain
    /// `amount` of `good` if an earlier-used accumulation space in this work
    /// phase carries the same kind of goods. The generic relation is evaluated
    /// against `Space::accumulation()` rather than enumerating board spaces.
    /// Appended at the enum tail so existing serde variants, saved-game bytes,
    /// and `CardSet::content_hash` remain stable.
    AfterWorkerGainIfSameGoodAccumulationUsed {
        good: Good,
        amount: u32,
    },
    /// C052 猟師の帽子 (Huntsman's Hat): after using an action space in `spaces`,
    /// gain `amount` of `good` for each newly gained `animal` compared to `previous_player`.
    AfterWorkerGainPerNewAnimal {
        spaces: Vec<Space>,
        animal: Animal,
        good: Good,
        amount: u32,
    },
    /// D110 養魚家 (Fish Farmer): after using `space`, if `inspected_space` has
    /// accumulated goods within `[min_accumulated, max_accumulated]`, gain `amount` of `good`.
    AfterWorkerSpaceIfOtherSpaceAccumulationGain {
        space: Space,
        inspected_space: Space,
        min_accumulated: Option<u32>,
        max_accumulated: Option<u32>,
        good: Good,
        amount: u32,
    },
    /// Reusable `after_renovation` + `predicate: round_in` (+ optional
    /// `house_is` and `once_per_game`) effect (e.g., B134 名家録の編纂者 /
    /// Housebook Master). Fires when the owner completes a renovation in a
    /// round matching `rounds` (and into `house` if specified), granting
    /// `goods` and/or `points` (`Player::bonus_points`).
    AfterRenovationInRounds {
        rounds: RoundFilter,
        house: Option<House>,
        goods: Vec<(Good, u32)>,
        points: u32,
        once_per_game: bool,
    },
    /// Reusable `on_play` + `predicate: round_in` effect: when played in a
    /// round matching `rounds`, immediately grants `goods` and/or `points`.
    OnPlayGainInRounds {
        rounds: RoundFilter,
        goods: Vec<(Good, u32)>,
        points: u32,
    },
    /// Reusable `round_start` + `predicate: round_in` effect: at the start of
    /// each round matching `rounds`, grants `goods` and/or `points`.
    StartRoundGainInRounds {
        rounds: RoundFilter,
        goods: Vec<(Good, u32)>,
        points: u32,
    },
    /// Reusable `after_worker_space` + `predicate: round_in` effect: after
    /// using one of `spaces` (or any space if `spaces` is empty) in a round
    /// matching `rounds`, grants `goods` and/or `points`.
    AfterWorkerGainInRounds {
        spaces: Vec<Space>,
        rounds: RoundFilter,
        goods: Vec<(Good, u32)>,
        points: u32,
    },
    /// A149 House Artist: after the owner uses `space`, grant a Build Rooms
    /// action that reduces the reed cost by `reed_discount_per_room` per room.
    /// Appended to preserve the serialized order of existing effects.
    AfterWorkerSpaceBuildRooms {
        space: Space,
        reed_discount_per_room: u32,
    },
    /// 効果は「アクションスペースカード」の使用を対象とするものだけを対象とし、
    /// 「ラウンドスペースそのもの」の判定は持たない。
    ///
    /// A124 石材研磨師 / A126 熟練職人 / A124-style "before" triggers: the
    /// owner's action targets one of the round cards revealed in `rounds`
    /// (the 2016 stage structure fixes which rounds reveal which stage, so
    /// "round 5-7 card" is exactly the set of spaces the stage-2 stack can
    /// place). The gain lands BEFORE the action is executed, so it may pay
    /// for the action itself.
    BeforeWorkerGainIfRevealedInRounds {
        rounds: Vec<u8>,
        good: Good,
        amount: u32,
    },
    /// B112 サイロ番 (Silokeeper): the used space is the round card that was
    /// revealed immediately before the most recent completed harvest. Harvests
    /// end rounds 4/7/9/11/13/14, so the trigger card is the one revealed in
    /// rounds 4/7/9/11/13 (never round 14, whose harvest is the last one and
    /// completes no earlier harvest). No completed harvest means no trigger.
    AfterWorkerGainIfPreHarvestRevealedCard {
        good: Good,
        amount: u32,
    },
    /// C160 先行騎手 / B120 掃除屋: the used space is the most recently
    /// revealed round card (the one on the newest occupied round space).
    /// The gain lands BEFORE the action is executed.
    BeforeWorkerGainIfMostRecentRoundCard {
        good: Good,
        amount: u32,
    },
    /// E105 開拓者 (Pioneer): before using the most recently revealed round
    /// card, gain 1 building material of choice (wood/clay/reed/stone) and
    /// `bonus_amount` of `bonus_good`. The choice is the owner's decision:
    /// it pauses as a `PendingKind::ChooseGain` decision before the work
    /// action is executed; the fixed bonus is granted together with the
    /// pause so a declined/omitted resolution still owes the food.
    BeforeWorkerChoiceAndGainIfMostRecentRoundCard {
        options: Vec<ChoiceGainOption>,
        bonus_good: Good,
        bonus_amount: u32,
    },
    /// After-worker variant of the round-set trigger (D055 新しい市場:
    /// rounds 8-11; B056 小川's round-1 component; D144 水辺の労働者:
    /// round 4).
    AfterWorkerGainIfRevealedInRounds {
        rounds: Vec<u8>,
        good: Good,
        amount: u32,
    },
    /// B156 倉庫番 (Storehouse Keeper): after using `space`, the owner gains
    /// one of `options` (brick 1 or grain 1). Mandatory choice: paused as a
    /// `PendingKind::ChooseGain` decision the acting player resolves.
    AfterWorkerChoiceGain {
        space: Space,
        options: Vec<ChoiceGainOption>,
    },
    /// B070 新規購入 (New Purchase): before each round that ends with a
    /// harvest starts, the owner may buy crops with food, at most 1 unit per
    /// kind (printed: 2 food -> 1 grain, 4 food -> 1 vegetable). The offers
    /// are carried as a list so the printed table stays a definition fact;
    /// the round-start dispatch already knows the (new) round number, so the
    /// "round has a harvest" gate is judged inside the handler. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    StartRoundBuyCropsIfHarvestRound {
        offers: Vec<StartRoundPurchaseOffer>,
    },
    /// B110 路面舗装工 (Pavior): each preparation-phase end (the engine's
    /// round-start dispatch runs right after the accumulation refill, which
    /// is the end of the preparation phase), if the owner holds at least 1
    /// stone in stock, gain `amount` of `good` (printed: 1 food). In round
    /// 14 the printed card grants `round14_amount` of `round14_good`
    /// (1 vegetable) instead. Appended at the enum tail.
    StartRoundGainIfStoneStock {
        good: Good,
        amount: u32,
        round14_good: Good,
        round14_amount: u32,
    },
    /// A096 受注生産職人 (Task Artisan): on play gain `amount` of `good`
    /// (printed: 1 wood) plus one Minor Improvement action, and again each
    /// time a NEW stone accumulation space (Western/Eastern Quarry round
    /// card) is revealed in a preparation phase. The preparation half is
    /// handled at the round-start dispatch: the space appears with the round
    /// card revealed this round, so the handler reads
    /// `PhaseTriggerData::revealed_round_cards`. Appended at the enum tail.
    StartRoundGainIfStoneSpaceRevealed {
        good: Good,
        amount: u32,
    },
    /// B116 岸辺の林業者 (Shoreforester): on play gain `amount` of `good`
    /// (printed: 1 wood), and again each time the empty Reed Bank
    /// accumulation space receives reeds in the preparation phase. The
    /// engine refills every accumulation space once per round at `start_round`
    /// before the dispatch, so "the standing count equals the per-round
    /// refill" is exactly "the space was empty and received its goods this
    /// round" (same reading as A049 営巣地's grew-this-round condition).
    StartRoundGainIfReedBedReceivedReed {
        good: Good,
        amount: u32,
    },
    /// B089 馬手 (Groom): once the owner lives in a stone house, at the
    /// start of each round they may build exactly 1 stable for `wood_cost`
    /// wood. The round-start dispatch has no player-decision channel
    /// (`Game::start_round` discards the dispatch Transition and rejects a
    /// carried decision), so — like B009 むち / A001 雨除け — the engine
    /// applies the printed build deterministically when the owner can pay
    /// and a legal site exists, and does nothing otherwise. Appended at the
    /// enum tail.
    StartRoundBuildStableIfStoneHouse {
        wood_cost: u32,
    },
    /// C103 青果商 (Green Grocer): at the start of each round the owner may
    /// carry out exactly ONE of the printed exchanges (cattle/vegetable 1:1,
    /// 2 sheep/1 vegetable, 2 food/1 grain — all in both directions). An
    /// option is only available while the owner holds the goods it gives.
    /// The round-start point has no player-decision channel, so the engine
    /// resolves the first affordable option in printed order (a fixed engine
    /// policy, same family as B009 むち); declining is represented by "no
    /// option is affordable". Appended at the enum tail.
    StartRoundChooseExchange {
        options: Vec<StartRoundExchangeOption>,
    },
    /// E102 獲得者 (Acquirer): at the start of each round the owner may pay
    /// food equal to their family size to buy 1 good of their choice from
    /// the general supply (options in printed order; food is NOT on the
    /// card's list). The purchase only happens while the supply holds that
    /// much food, and a chosen animal must still fit on the farm. PR #490's
    /// E102 fix is honored: an unaffordable payment spends nothing. The
    /// round-start point has no player-decision channel, so the engine buys
    /// the first printed option that is affordable and placeable (a fixed
    /// engine policy, same family as B009 むち). Appended at the enum tail.
    StartRoundBuyGoodForFamilyFood {
        options: Vec<Good>,
    },
    /// A076 わら粘土 (Cob): at the start of each WORK phase (a distinct
    /// later point than the round-start dispatch: the work phase begins once
    /// the preparation phase is over and before the first worker is placed),
    /// while the owner holds at least `require_amount` of `require_good`
    /// (printed: 1 clay), they may exchange `give_amount` of `give` (1
    /// grain) for the printed `receive` goods (2 clay + 1 food). Optional,
    /// and the new work-phase-start dispatch has no player-decision channel
    /// either, so the engine exchanges deterministically when the exchange
    /// is possible (fixed engine policy, B009 むち family). Appended at the
    /// enum tail.
    WorkPhaseStartOptionalExchange {
        give: Good,
        give_amount: u32,
        receive: Vec<(Good, u32)>,
        require_good: Good,
        require_amount: u32,
    },
    /// A120 レンガ大工 (Clay Hut Builder): once per game, at the end of a
    /// renovation that leaves the house no longer wooden (the spec's
    /// `after_renovation` trigger with the negated `house_is: wood`
    /// condition), place `amount` of `good` on each of the next `rounds`
    /// round spaces and collect it when each of those rounds starts.
    ///
    /// This is the renovation-triggered placement half of the same
    /// `place_on_round_spaces` mechanism `OnPlayPlaceOnRoundSpaces` drives
    /// from a card play: both write the owner's public schedule
    /// ([`crate::model::Player::round_space_deliveries`]) and both are paid
    /// out by [`CardEffect::StartRoundCollectOwnRoundSpace`], so the two
    /// cards never consume each other's markers. The engine drops rounds
    /// past the last one (14), so a late renovation simply schedules fewer
    /// rounds. Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay byte-identical.
    AfterRenovationPlaceOnRoundSpaces {
        good: Good,
        amount: u32,
        rounds: u8,
    },
    /// C084 ライ麦飼料 (Perennial Rye) family (A084 穀物飼料 / D167 family):
    /// at the end of each round WITHOUT a harvest, the owner may pay `grain`
    /// grain to breed exactly one eligible species (1 offspring). This is
    /// NOT a breeding phase: nothing here reads or triggers breeding-phase
    /// logic, and each call breeds at most one species. Eligibility mirrors
    /// the normal breeding conditions (>=2 animals of the species plus room
    /// for one more). With `allow_field_grain` (A084 only) the grain may be
    /// taken from grain standing in the fields; C084 pays from the supply
    /// only. D167 pays no grain at all (`grain` = 0).
    ///
    /// Fired by the round-end dispatcher (`EventKind::RoundEnd`) with the
    /// `round_has_no_harvest` gate inside the condition scan. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    SpecialBreed {
        grain: u32,
        allow_field_grain: bool,
    },
    /// A041 キッチンスライサー (Vegetable Slicer): each time the owner
    /// upgrades a かまど (Fireplace2/Fireplace3) into a 調理場
    /// (Hearth4/Hearth5), immediately gain `wood` wood and `vegetable`
    /// vegetables (printed card: 2 wood + 1 vegetable). Not retroactive:
    /// the gain fires only on the upgrade event, never for a hearth
    /// already owned when this card is played. Fired from the existing
    /// clay-construction After scan (`EventKind::ClayConstruction`); the
    /// handler detects the upgrade by comparing the pre-action player
    /// snapshot's improvements with the post-action set (a fireplace
    /// present before and gone now, a hearth present now and absent
    /// before), so no new event kind or event field is added. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterFireplaceUpgradeGain {
        wood: u32,
        vegetable: u32,
    },
    /// B134 名家録の編纂者 (Housebook Master): after the owner's renovation
    /// ends at the stone house (the wood -> clay -> stone ladder makes that
    /// at most once per game), gain `food` food and `points` bonus points
    /// when the current round is within `min_round..=max_round`. The printed
    /// table (rounds 1-11 -> 3 food + 3 points, round 12 -> 2/2, round 13 ->
    /// 1/1, later rounds nothing) is expressed as three effects of this
    /// variant whose round ranges partition the round axis, so exactly one
    /// row resolves per renovation. Fired from the same ClayConstruction
    /// After scan as [`CardEffect::AfterRenovationGain`]; the stone-house
    /// gate and the round range are judged in the condition scan and
    /// re-checked in the handler. Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// byte-identical.
    AfterRenovationGainFoodAndPointsIfRoundInRange {
        min_round: u8,
        max_round: u8,
        food: u32,
        points: u32,
    },
    /// A card that is itself an animal-holding space (the common card-holding
    /// infrastructure in `crate::card_animal_hold`): livestock kept on the
    /// played card counts as accommodated on the farm. The slot kind and the
    /// capacity source are data, so all holding cards (A011, A086, A148,
    /// B011, B012, B086, B148, C011, C012, C086, D086, D148, E011, E084, E086
    /// and the pasture/stable modifiers B115, D011, E012 as passives) share one
    /// implementation. Registered when the card is played; the capacity is
    /// recomputed from live state and a shrinking space returns its surplus
    /// animals to the general supply.
    AnimalHolding {
        kind: crate::card_animal_hold::SlotKind,
        capacity: crate::card_animal_hold::SlotCapacity,
        /// B011 Feedyard: 1 food per unused spot after each breeding phase.
        #[serde(default)]
        unused_food_yield: bool,
    },
    /// On-play choice of one good from a list of options (A086: 1 wood or
    /// 1 grain). Deterministic default: the first option.
    OnPlayGainChoice {
        options: Vec<(Good, u32)>,
    },
    /// Place a single-type counter (food, wood, clay, reed, stone) on this card
    /// when the card is played. Uses `card_accumulations` ledger.
    OnPlayPlaceOnCard {
        good: Good,
        amount: u32,
    },
    /// Place a counter on this card each time a specific worker space is used.
    /// The counter comes from the general supply (not the player's supply).
    AfterWorkerPlaceOnCard {
        space: Space,
        good: Good,
        amount: u32,
    },
    /// Gain a counter from this card each time a specific worker space is used.
    /// The counter is moved from the card to the player's supply.
    AfterWorkerGainFromCard {
        space: Space,
        good: Good,
        amount: u32,
    },
    /// Restock a counter on this card to a target amount when a renovation occurs.
    AfterRenovationRestockCard {
        good: Good,
        refill_to: u32,
    },
    /// Trigger an effect when a specific counter on this card reaches zero.
    /// The nested effect is executed once per game when the counter becomes empty.
    CardEmptyTrigger {
        good: Good,
        effect: Box<CardEffect>,
    },
    /// Trigger an effect when a specific counter on this card reaches a threshold.
    /// The nested effect is executed each time the threshold is reached.
    CardThresholdTrigger {
        good: Good,
        threshold: u32,
        effect: Box<CardEffect>,
    },
    /// Score points at end of game based on a counter on this card.
    /// Excludes specific counts (e.g., 1st, 4th, 7th, 10th wood for E038).
    EndGameScoreFromCard {
        good: Good,
        exclude_counts: Vec<u32>,
        points_per: u32,
    },
    /// Before playing an occupation, gain all of a specific counter from this card.
    OnPlayOccupationGainAllFromCard {
        good: Good,
    },
    /// Gain a counter from this card at the start of each round (with conditions).
    StartRoundGainFromCard {
        good: Good,
        amount: u32,
        condition: RoundStartCardCondition,
    },
    /// Gain a counter from this card at each feeding phase.
    FeedingPhaseGainFromCard {
        good: Good,
    },
    /// E110 歯医者 (Dentist): at each feeding phase, gain 1 of `to` per 1 of
    /// `from` on this card (the `from` counter itself stays on the card).
    FeedingPhaseGainPerCardCounter {
        from: Good,
        to: Good,
    },
    /// Place a counter on this card at the start of each harvest (optional).
    AfterHarvestPlaceOnCard {
        good: Good,
        amount: u32,
        optional: bool,
    },
    /// Place field tiles on this card when played.
    OnPlayPlaceFieldTilesOnCard {
        amount: u32,
    },
    /// Plow additional fields from field tiles on this card when using a space.
    AfterWorkerPlowExtraFromCard {
        space: Space,
        max: u32,
    },
    /// Place fence materials on this card when played (from player's supply).
    OnPlayPlaceFencesOnCard {
        amount: u32,
    },
    /// When building fences, consume fence materials from this card for free.
    BuildFenceFreeFromCard {
        max: u32,
    },
    /// Complex choice at round start: move food to card or discard from card,
    /// then gain a building resource type not currently held.
    StartRoundCardChoice {
        food_move_amount: u32,
        food_discard_amount: u32,
    },
    /// D118 唐変木 (Bonehead): each time the owner plays a card from hand
    /// (this card included, per the printed effect), gain `amount` of `good`
    /// from this card.
    AfterCardPlayGainFromCard {
        good: Good,
        amount: u32,
    },
    /// C115 種まき人 (Sower): each time the owner builds a major improvement,
    /// place `amount` of `good` on this card from the general supply.
    AfterMajorImprovementPlaceOnCard {
        good: Good,
        amount: u32,
    },
    /// D158 マメな会計士 (Bean Counter): each time the owner uses an action
    /// space, place `amount` of `good` on this card.
    AfterAnyWorkerPlaceOnCard {
        good: Good,
        amount: u32,
        until_round: Option<u8>,
    },
    /// E027 貯金箱 (Piggy Bank): when the owner builds a major improvement,
    /// discard `food_amount` food from this card to build it for free.
    MajorImprovementFreeFromCard {
        food_amount: u32,
    },
    /// E052 小部屋 (Cubbyhole): each time the owner builds rooms, place
    /// `amount` of `good` on this card per room built.
    AfterRoomBuildPlaceOnCard {
        good: Good,
        amount: u32,
    },
    /// C075 薪 (Firewood): before the owner builds a cooking improvement
    /// (fireplace, cooking hearth or kiln), move up to `max` wood from this
    /// card to the owner's supply.
    BeforeCookingImprovementMoveFromCard {
        max: u32,
    },
    /// E031 室内装飾品 (Upholstery): each time the owner plays or builds an
    /// improvement, place `amount` of `good` on this card.
    AfterAnyImprovementPlaceOnCard {
        good: Good,
        amount: u32,
        points_per: u32,
    },
    /// Nested effect of `CardEmptyTrigger`: grow the family by one member
    /// without needing a free room (B021 干し草小屋).
    GrowFamilyNoRoom,
    /// Nested effect of `CardThresholdTrigger`: move the whole counter of
    /// `good` from this card to the owner's supply (D158 マメな会計士).
    MoveAllCardCounterToSupply {
        good: Good,
    },
    /// Nested effect of `CardThresholdTrigger`: exchange the whole counter of
    /// `good` on this card for one boar kept on this card (C148 泥だらけの入居者).
    ExchangeCardCounterForBoarOnCard {
        good: Good,
    },
    /// Reusable `trigger: work_phase_start` resource gain (e.g. C123 フリーメイソン):
    /// at the start of each work phase (after preparation and accumulation
    /// refill, before the first worker placement), gain `amount` of `good` when
    /// the optional `house` type and exact `rooms` count conditions hold.
    /// Appended at the enum tail so existing serde variants and content hashes
    /// remain byte-identical.
    WorkPhaseStartGain {
        good: Good,
        amount: u32,
        house: Option<House>,
        rooms: Option<u8>,
    },
    /// Reusable `trigger: work_phase_start` bonus-point gain gated by supply
    /// thresholds (e.g. E100 博物館の館長): at the start of each work phase, if
    /// the owner's supply holds at least `min` of every `(good, min)` pair in
    /// `required_goods`, gain `points` bonus points (`Player::bonus_points`).
    /// Appended at the enum tail so existing serde variants and content hashes
    /// remain byte-identical.
    WorkPhaseStartGainPointsIfResources {
        required_goods: Vec<(Good, u32)>,
        points: u32,
    },
    /// Reusable `operation: plow_field` foundation: plow `amount` farmyard
    /// field(s) when `trigger` fires, using the typed `PendingKind::PlowFields`
    /// decision (or deterministic auto-plow for play-time `OnPlay`).
    /// Optional `cost` is charged only if accepted; `once_per_game` records
    /// usage in `card_uses_game` so the effect cannot refire once used.
    PlowField {
        trigger: PlowFieldTrigger,
        amount: u32,
        #[serde(default)]
        optional: bool,
        #[serde(default)]
        once_per_game: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<(Good, u32)>,
    },
    /// A055 物置 (Junk Room): each time the owner plays or builds any
    /// improvement (minor or major; including this card itself when
    /// `include_self == true`), gain `amount` of `good`.
    AfterImprovementGain {
        good: Good,
        amount: u32,
        include_self: bool,
    },
    /// E122 小作農 (Cottar): each time the owner plays or builds any
    /// improvement (minor or major), after paying its cost, choose one of
    /// `options` to gain (e.g., 1 wood or 1 clay).
    AfterImprovementChooseGain {
        options: Vec<(Good, u32)>,
    },
    /// After building 1 or more fences in a single action (`trigger: after_fence_build`),
    /// the owner may optionally build `amount` stable(s) paying `wood_cost` wood each
    /// (D089 厩番 / Stablehand: `amount: 1, wood_cost: 0`).
    AfterFenceBuildStable {
        amount: u32,
        wood_cost: u32,
    },
    /// A083 羊飼いの杖: each newly-fenced own pasture covering at least `min_spaces`
    /// farmyard spaces immediately receives `amount` sheep.
    AfterFencePlaceSheepOnLargePasture {
        min_spaces: u32,
        amount: u32,
    },
    /// B124 整地人: after enclosing >=1 new farmyard space into a pasture,
    /// gain `amount` of `good`.
    AfterFenceNewPastureGain {
        good: Good,
        amount: u32,
    },
    /// C056 給餌柵: after building a stable, gain `amount` food (or
    /// `last_stable_amount` for the 4th/last stable).
    AfterStableBuiltGainFood {
        amount: u32,
        last_stable_amount: u32,
    },
    /// D166 厩の乳搾り: whenever you build >= `min_stables` stables in the same
    /// turn, gain `amount` of `animal` (once per turn).
    AfterTurnMultipleStablesGainAnimal {
        min_stables: u32,
        animal: crate::model::Animal,
        amount: u32,
    },
    /// D168 / E114: after building your Nth stable (non-retroactive), gain goods
    /// or animals keyed by stable ordinal (1..=4).
    AfterStableOrdinalGain {
        good_rewards: Vec<(u32, Good, u32)>,
        animal_rewards: Vec<(u32, crate::model::Animal, u32)>,
    },
    /// Instant on-play reward scaled by the number of complete rounds not yet
    /// started (`14u8.saturating_sub(round)`): immediately gain `amount` of
    /// `good` and `bonus_points` bonus points per remaining round (e.g.,
    /// A033 新しい土地 / Big Country: 2 food and 1 bonus point per remaining round).
    OnPlayGainPerRemainingRound {
        good: Good,
        amount: u32,
        bonus_points: u32,
    },
    /// Other-player action-space reaction cards (`other_player_reactions`, Issue #1642).
    OtherPlayerReactionCard {
        kind: crate::other_player_reactions::OtherPlayerReactionCardKind,
    },
    /// Tier-3 optional other-player action interrupts, trades, and reactions
    /// (Kanban `t_bcf3ae94` / `other_player_interrupt_t3_ops`).
    OtherPlayerInterruptCard {
        kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind,
    },
    /// D066 陶磁器 (Potter Ceramics): immediately before a Bake Bread
    /// action, the owner may exchange `give_amount` of `give` for
    /// `receive_amount` of `receive` and `bonus_points` bonus points.
    /// The exchange is skipped when the payment is unavailable.
    /// Appended at the enum tail so existing serde variants are unchanged.
    BeforeBakeBreadOptionalExchange {
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// C061 ビールジョッキ (Beer Stein): immediately after a Bake Bread
    /// action, the owner may exchange `give_amount` of `give` for
    /// `receive_amount` of `receive` and `bonus_points` bonus points.
    /// The exchange is skipped when the payment is unavailable. Appended
    /// at the enum tail for serde stability.
    AfterBakeBreadOptionalExchange {
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// D042 教育手当 (Education Bonus): each time the owner plays an occupation
    /// after this card is in play (non-retroactive), look up the owner's total
    /// played occupation count `n` (1-indexed, including the occupation just
    /// played) in `rewards` (`rewards[n - 1]`) and immediately grant that
    /// reward. Occupations beyond `rewards.len()` grant nothing.
    AfterOccupationPlayOrderReward {
        rewards: Vec<OccupationOrderReward>,
    },
    /// On-play optional return of up to `max_stables` stables from the owner's
    /// farmyard board to the supply, gaining `amount_per_stable` of `good` for
    /// each returned stable (E076 材木の山 / Lumber Pile).
    /// The returned stable count (`0..=max_stables.min(occupied_stables)`) is
    /// passed as `option` in `Detail::PlayMinorChoice` so the choice is
    /// explicit action data rather than auto-resolved.
    OnPlayReturnStablesForGood {
        max_stables: u32,
        good: Good,
        amount_per_stable: u32,
    },
    /// V10 anytime free action declared on a played card. Invoked explicitly
    /// via `FreeAction::CardAnytime`, never by passive event dispatch.
    Anytime(AnytimeSpec),
    /// B059 食料箱 (Food Chest): on play, gain `on_space_amount` of `good` when
    /// played via `space` (e.g., `Space::MajorImprovement` -> 4 food), or
    /// `other_amount` of `good` when played via any other route (e.g., Meeting
    /// Place or Family Growth with Minor Improvement -> 2 food).
    ///
    /// Appended at the enum tail so existing serde variants, saved-game bytes,
    /// and `CardSet::content_hash` stay byte-identical.
    OnPlayGainBySpace {
        space: Space,
        good: Good,
        on_space_amount: u32,
        other_amount: u32,
    },
    /// A166 草干し (Haydryer): at the start of each harvest, the owner may buy
    /// 1 `animal` (Cattle) for `base_food` (4 food) minus `discount_per_pasture`
    /// (1 food) per pasture owned (minimum 0 food).
    HarvestStartBuyAnimalPerPasture {
        animal: Animal,
        base_food: u32,
        discount_per_pasture: u32,
    },
    /// C105 かご運び (Basket Carrier): at the start of each harvest, the owner
    /// may optionally pay `food_cost` food to receive a bundle of `receive_goods`
    /// (1 wood, 1 reed, 1 grain). Once per harvest (`once_per_harvest` is
    /// implicit in the trigger's `frequency: once_per_harvest` specification).
    /// This is a `harvest_start` effect executed by the engine's harvest step;
    /// the phase scan stays dormant. Spec: data/bga-card-specs/C105.json.
    HarvestStartBasketCarrierPurchase {
        food_cost: u32,
        receive_goods: Vec<(Good, u32)>,
    },
    /// A167 種畜買い付け人 (Breeder Buyer): after a worker turn in which the
    /// owner builds at least `min_rooms` (1) room and at least `min_stables` (1)
    /// stable, gain 1 Sheep / Boar / Cattle according to their current house
    /// material (Wood / Clay / Stone).
    AfterWorkerBuildRoomAndStableGainAnimalByHouse {
        min_rooms: usize,
        min_stables: usize,
    },
    /// E140 荷馬車の運転手 (Carter): during the round immediately after the
    /// owner played this card, each use of a building-resource accumulation
    /// space also grants `amount_per_resource` food for each building resource
    /// taken from that space by the use. The owner's play round is recorded in
    /// the shared [`Player::played_card_rounds`] ledger, so the window needs
    /// no extra state.
    /// Appended at the enum tail so existing serde variants are unchanged.
    AfterWorkerGainPerBuildingResourceTaken {
        amount_per_resource: u32,
    },
    /// E083 牧人の笛 (Shepherd's Whistle): at the start of the breeding
    /// phase of each harvest, if the owner has at least one unfenced stable
    /// without an animal, gain `amount` of `animal` (printed: 1 sheep). Like
    /// the harvest-feeding effects (D012 and the feeding exchanges), this
    /// variant is `continue` in the registry event index — the generic phase
    /// scan never fires it. Instead the engine's harvest step calls
    /// [`crate::card_events::breeding_phase_start_grants`] at breeding-phase
    /// start (after feeding, before births) to judge the unfenced-empty-stable
    /// condition from the live farm state, and
    /// [`crate::card_events::apply_breeding_phase_start_grants`] after the
    /// breeding plan applies to place the gained animal (sheep) following
    /// normal birth-priority placement. The split is deliberate: the breeding
    /// plan is pre-computed from the post-feeding state, so placing the gained
    /// animal before births could exceed a pasture/stable capacity the plan
    /// already targets; placing after births avoids disrupting the plan while
    /// preserving the breeding-phase-start timing for the condition itself.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
        animal: Animal,
        amount: u32,
    },
    /// Pay once to add crops to selected planted fields before the field
    /// phase. The owner's harvest plan supplies the targets (empty declines).
    HarvestFieldOptionalAddCrop {
        rule: crate::field_crop_batch3_ops::PaidCropAddition,
    },
    /// Owner's single resource gain after using the rule's action space.
    /// A recorded choice can replace the first legal (default) option.
    AfterWorkerRoundGatedGain {
        rule: crate::vocab_ext_ops::RoundGatedGainRule,
    },
    /// D019 粉砕鋤 (Crusher Plow): after using a clay accumulation space,
    /// optionally pay 1 clay (placed onto that space) to plow 1 field.
    AfterClaySpacePlaceClayToPlow,
    /// D068 小さなかご (Small Basket): after using ReedBank, optionally pay
    /// 1 reed for 1 vegetable; in 4+ player games, place the paid reed onto ReedBank.
    AfterReedBankExchangeReedForVegetable,
    /// D098 交渉使節 (Negotiating Envoy): immediately before the final harvest
    /// (round 14), collect all building resources still on the game board.
    BeforeFinalHarvestCollectAllBoardGoods,
    /// D101 菓子職人 (Confectioner): after using GrainUtilization, optionally
    /// pay 1 food (placed onto GrainUtilization) to gain 1 bonus point.
    AfterGrainUtilizationPlaceFoodForBonusPoint,
    /// C108 居候 (Layabout): on play, arm a one-shot skip of the player's next
    /// harvest (field, feeding, and breeding phases).
    SkipNextHarvest,
    /// D071 植え替え (Replanting): after harvest field phase, on a field with 1
    /// crop remaining, discard that 1 crop and sow a crop from supply.
    /// Executed plan-driven via `FeedingPlan::d071_replants`.
    ReplantLastCropAfterHarvest,
    /// D072 厩舎肥料 (Stable Fertilizer): during harvest field phase, harvest up
    /// to the number of unfenced stables additional crops from distinct fields.
    /// Executed plan-driven via `FeedingPlan::d072_extra_harvest_fields`.
    StableFertilizerExtraHarvest,
    /// E017 地ならし鋤 (Skimmer Plow): on play, adjust `Player::sow_yield_delta`
    /// by `delta` (e.g. `-1` so each sown field receives 1 fewer good).
    SowYieldDelta {
        delta: i32,
    },
    /// Gain a printed amount for each new room of the specified material.
    /// Renovating existing rooms does not count as building them.
    AfterRoomBuildGain {
        house: House,
        good: Good,
        amount: u32,
    },
    /// The first occupation awards one bonus point per improvement already owned.
    OnPlayFirstOccupationImprovementBonus,
    /// One bonus point per stage not yet started when this occupation is played.
    OnPlayUnstartedStageBonus,
    /// Pay `amount` of `animal` from anywhere on the player's farm on play (e.g., E021).
    OnPlayPayAnimal {
        animal: Animal,
        amount: u32,
    },
    OnPlayGainPerCompletedRoundDiv {
        good: Good,
        divisor: u32,
        amount: u32,
    },
    OnPlayDoubleChosenSupplyIfRoundAtMost {
        max_round: u8,
        goods: Vec<Good>,
    },
    OnPlayGainPerOtherOccupationIfFirstOwn {
        good: Good,
        cap: u32,
    },
    /// B053 彫刻学科 (Sculpture Course): at the end of each round without a
    /// harvest, the owner may perform at most one exchange from `options`
    /// (`(give, give_amount, receive, receive_amount)`).
    NonHarvestRoundEndChooseExchange {
        options: Vec<(Good, u32, Good, u32)>,
    },
    /// D064 焼き菓子教室 (Baking Course): at the end of each round without a
    /// harvest, the owner may take one Bake Bread action.
    NonHarvestRoundEndBakeBread,
    /// Offer one optional exchange after field effects and before feeding.
    HarvestFieldBonusExchange {
        rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule,
    },
    /// E138 家畜の専門家 (Livestock Expert): when played in round `max_round`
    /// or earlier, choose 1 livestock species and immediately gain animals
    /// of that species equal to the number already kept on the owner's farm.
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay byte-identical.
    OnPlayChooseAnimalDoubleIfRoundAtMost {
        max_round: u8,
    },
    /// E089 厩大工 (Stallwright): after playing an occupation (including this
    /// card itself), if the owner's total played occupation count is in
    /// `counts` (printed: 2, 3, 5, 7), build 1 stable at `wood_cost` wood
    /// (printed: 0). Fired from `dispatch_play`'s occupation-play scan using
    /// the existing `engine::free_stable_site_candidates` /
    /// `engine::build_free_stable` foundation. Appended at the enum tail so
    /// existing serde variants, saved-game bytes and `CardSet::content_hash` stay byte-identical.
    AfterOccupationBuildStableAtCounts {
        counts: Vec<u8>,
        wood_cost: u32,
    },
    /// E139 ウサギ飼い (Bunny Breeder): on play, choose a single future round
    /// space (`current_round < target_round <= 14`) and place
    /// `(target_round - current_round)` food on it; gain that food at the
    /// start of that round. The amount depends on the chosen round, so the
    /// action layer converts this metadata into
    /// [`CardEffect::OnPlayPlaceOnRoundSpaces`] (payload amount = chosen
    /// offset) before dispatch via `Detail::PlayOccupationWithRoundSpaces`,
    /// mirroring `OnPlayPlaceAlternatingPayloads`. Round-start collection is
    /// the sibling `StartRoundCollectOwnRoundSpace`.
    /// Appended at the enum tail so existing serde variants, saved-game bytes,
    /// and `CardSet::content_hash` stay byte-identical.
    OnPlayPlaceFoodOnChosenFutureRound,
    /// A111 Wall Builder: after building at least one room, place `amount` of
    /// `good` on each of the next `rounds` round spaces (stacking across events).
    AfterRoomBuildPlaceOnRoundSpaces {
        good: Good,
        amount: u32,
        rounds: u8,
    },
    /// C043 Farm Building: after building a major improvement, place `amount` of
    /// `good` on each of the next `rounds` round spaces.
    AfterMajorImprovementPlaceOnRoundSpaces {
        good: Good,
        amount: u32,
        rounds: u8,
    },
    /// C045 Stew / A046 Claw Knife: after using a matching worker action space,
    /// place `payloads` on `targets` upcoming round spaces.
    AfterWorkerSpacePlaceOnRoundSpaces {
        spaces: Vec<Space>,
        targets: RoundSpaceTargets,
        payloads: Vec<RoundSpacePayload>,
    },
    /// E079 土起こしシャベル (Field Spade): after a sow in at least
    /// `min_fields` fields, gain `amount` of `good` (printed: 1 stone when
    /// at least 1 field was sown). Fired from the after-sow dispatcher
    /// (`EventKind::AfterSow`) with the rich `SowPayload`; unlike
    /// `AfterSowGain` it does not require an unconditional sow, matching
    /// the printed "1つ以上の畑に種をまくたび" trigger. Appended at the
    /// enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterSowGainIfSownAtLeast {
        good: Good,
        amount: u32,
        min_fields: u32,
    },
    /// E071 牛糞 (Cow Patty): after sowing, place `amount` additional crops
    /// of the planted type on each sown field orthogonally adjacent to a
    /// pasture (printed: 1 per pasture-adjacent sown field). Fired from the
    /// after-sow dispatcher (`EventKind::AfterSow`); the per-field records
    /// in the rich `SowPayload` (`SownFieldRecord::adjacent_to_pasture`)
    /// carry the adjacency and planted type. The printed text is permissive
    /// (置ける), but the extra token comes from the general supply at no
    /// cost and can only increase the field's harvest yield, so there is
    /// no downside to decline and the (pause-less) after-sow dispatcher
    /// applies it directly, like the other unconditional after-sow gains.
    /// Appended at the enum tail so existing serde variants, saved-game
    /// bytes and `CardSet::content_hash` stay byte-identical.
    AfterSowExtraCropOnPastureAdjacent {
        amount: u32,
    },
    /// A079 園芸用くわ (Garden Hoe): after each unconditional Sow action in
    /// which at least one field was planted with a vegetable, gain `gains`
    /// (printed: 1 clay + 1 stone; `predicate: vegetables_planted min=1`).
    /// Fired once per Sow action from the after-sow dispatcher
    /// (`EventKind::AfterSow`), gated on the rich `SowPayload`
    /// (`is_unconditional && sown_vegetable_fields >= 1`). A restricted
    /// (card-granted, field-limited) sow payload never qualifies. Appended
    /// at the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterSowGainIfVegetableSown {
        gains: Vec<(Good, u32)>,
    },
    /// C073 海藻肥料 (Seaweed Fertilizer): after each unconditional Sow
    /// action, gain `primary_amount` of `primary_good` (printed: 1 grain);
    /// from round `alternate_from_round` onward the printed text allows
    /// taking `alternate_amount` of `alternate_good` instead (printed:
    /// 1 vegetable from round 11). The after-sow dispatcher cannot pause
    /// for a choice, so the engine resolves the round switch
    /// deterministically: primary before `alternate_from_round`, the
    /// alternate from that round on. Fired from
    /// `EventKind::AfterSow` like `AfterSowGainPerStable`. Appended at the
    /// enum tail for serde/hash stability (see above).
    AfterSowGainWithRoundAlternative {
        primary_good: Good,
        primary_amount: u32,
        alternate_good: Good,
        alternate_amount: u32,
        alternate_from_round: u8,
    },
    /// Additional printed play cost, applied only in the specified rounds.
    AdditionalPlayCostInRounds {
        rounds: RoundFilter,
        goods: Vec<(Good, u32)>,
    },
    /// Maximum permitted fields. Only a transient action projection has sites.
    OnPlayPlowUpTo {
        maximum: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sites: Option<Vec<usize>>,
    },
    /// C003 馬車旅行 (Carriage Trip): when played during the work phase with at least 1 unplaced
    /// person, immediately place another unplaced person before passing this card to the left.
    OnPlayCarriageTrip,
    /// D095: mandatory immediate major purchase when payable, with each
    /// building material replaceable by one food once for this purchase.
    OnPlaySiteManagerPurchase,
    /// B133 村の農婦 (Village Peasant Woman): at end scoring, gain 1 vegetable
    /// per complete set of (1 major improvement, 1 minor improvement, 1 occupation).
    EndScoringGainVegetablesByCardSets,
    /// D111 内装業者 (Interior Decorator): every time the owner renovates,
    /// place `amount` `good` on each of the next `rounds` round spaces (rounds
    /// past 14 are dropped). Paired with `StartRoundCollectOwnRoundSpace`.
    /// The variant sits mid-enum, not appended: serde is externally tagged by
    /// variant name, so the position leaves existing variants' serialized
    /// representation and saved-game bytes unchanged.
    AfterRenovationPlaceOnRoundSpacesRepeating {
        good: Good,
        amount: u32,
        rounds: u8,
    },
    /// Records the real play round; the final harvest stage offers the exchange.
    HarvestFinalBonusExchange {
        rule: crate::bonus_scoring_ops::HarvestBonusExchangeRule,
    },
    /// Non-cumulative on-play animal-count tiers for a single species.
    OnPlayGainByAnimalTiers {
        animal: Animal,
        good: Good,
        tiers: Vec<(u8, u32)>,
    },
    /// A077: resolve the owner’s immediate Pig Market gain before actor choices can pause.
    AfterAnyWorkerPigMarketGain {
        good: Good,
        amount: u32,
    },
    /// E050 野草: one payment per crop kind, including a sow without a
    /// worker space. A distinct effect keeps old saves' outcomes reproducible.
    AfterSowGainPerDistinctCropIncludingGrants {
        amount: u32,
    },
    /// E147 家畜追い立て人 (Livestock Driver): at the start of each harvest,
    /// gain 1 sheep / 1 wild boar / 1 cattle for 1 / 2 / 3+ fenced stables
    /// respectively (non-cumulative).
    HarvestStartGainAnimalByFencedStables,
    /// B067 手押し台車 (Handcart): before each Bake Bread action, gain `amount`
    /// of `good` per own family member currently on an accumulation space.
    BeforeBakeBreadGainPerAccumulationWorker {
        good: Good,
        amount: u32,
    },
    /// B052 成育農場 (Growing Farm): on play, gain good equal to the current round.
    OnPlayGainAmountEqualRound {
        good: Good,
    },
    /// C038 キリスト教 (Christianity): on play, each other player gains amount of good.
    OnPlayGainEachOtherPlayer {
        good: Good,
        amount: u32,
    },
    /// After building 1 or more fences in a single action (`trigger: after_fence_build`),
    /// the owner may optionally pay `wood_amount` wood and `fence_amount` fence(s)
    /// from their 15-fence supply to gain `food_amount` food and `points` bonus points.
    AfterFenceBuildExchange {
        wood_amount: u32,
        fence_amount: u32,
        food_amount: u32,
        points: i32,
    },
    /// E066 穀物小屋 (Barn Shed): each time ANOTHER player (or the owner in
    /// solo 1-player mode) uses `space`, the card owner gains `amount` of `good`.
    AfterOtherPlayerWorkerGain {
        space: Space,
        good: Good,
        amount: u32,
    },
    /// Award the first matching tier using the board before worker placement.
    /// The inspected accumulation may be on a different space.
    AfterWorkerGainByOtherAccumulation {
        tiers: Vec<crate::vocab_ext_ops::AccumulationThresholdRule>,
    },
    /// Any seat newly occupies Grove or Forest while the other of the
    /// two woodland accumulation spaces is already occupied.
    AfterAnyWorkerWoodlandPairGain {
        good: Good,
        amount: u32,
    },
    /// At the end of work, only the card owner's completed placements
    /// in the given spaces qualify. A space used by a different seat does not.
    EndOfWorkPhaseGainIfOwnerUsedSpaces {
        spaces: Vec<Space>,
        good: Good,
        amount: u32,
    },
    /// Each actual Family Growth action by this card's owner.
    AfterOwnFamilyGrowthGain {
        good: Good,
        amount: u32,
    },
    /// The next time another seat gains a fifth person, once per game.
    AfterOtherPlayerFifthPersonGain {
        good: Good,
        amount: u32,
    },
    /// C082 General Store: after using `space`, optionally pay `give_amount`
    /// of `give` to gain every `(good, amount)` in `gains`.
    AfterWorkerOptionalMultiExchange {
        space: Space,
        give: Good,
        give_amount: u32,
        gains: Vec<(Good, u32)>,
    },
    /// A138 Harpooner: after using `space`, optionally pay `give_amount` of
    /// `give` to gain `food_per_person` food per family member plus
    /// `bonus_amount` of `bonus_good`.
    AfterWorkerOptionalPayForFoodPerPersonAndGood {
        space: Space,
        give: Good,
        give_amount: u32,
        food_per_person: u32,
        bonus_good: Good,
        bonus_amount: u32,
    },
    /// B109 Paper Maker: whenever you play another occupation, optionally pay
    /// `give_amount` of `give` to gain `food_per_occupation` food per
    /// occupation already in play.
    AfterOccupationPlayOptionalPayForFoodPerOccupation {
        give: Good,
        give_amount: u32,
        food_per_occupation: u32,
    },
    /// A095 釣り師 (Angler): after the owner uses `space` (printed: the Fishing
    /// accumulation space), if that space held AT MOST `max_food` food in its
    /// PRE-placement snapshot (printed: 食料2以下しかない — the accumulation is
    /// judged before the action collects it, spec `snapshot: before_event`),
    /// grant one "Major or Minor Improvement" action: either buy a market
    /// major improvement or play a minor improvement from hand. A missing
    /// pre-placement snapshot fails closed (grants nothing) rather than
    /// guessing a zero. See `docs/bga-card-effect-vocabulary.md`'s
    /// `accumulation_at_most` row and `grant_action` row
    /// (`major_or_minor_improvement`). Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// byte-identical.
    AfterWorkerAccumulationAtMostGrantImprovementAction {
        space: Space,
        max_food: u32,
    },
    OnPlayGainIfPlayerCount {
        players: u8,
        good: Good,
        amount: u32,
    },
    AfterOtherPlayerRenovationGain {
        good: Good,
        amount: u32,
    },
    /// C158: receive food before placement if enough timber is on the action board.
    BeforeWorkerGainIfAccumulatedWood {
        minimum: u32,
        food: u32,
    },
    /// A164 柴刈り (Wood Worker): after the owner uses `space` (printed: one
    /// of the wood accumulation spaces Forest / Copse / Grove), they MAY pay
    /// `give_amount` of `give` (1 wood) to gain `animal_amount` `animal`
    /// (1 sheep). The paid wood stays on the used accumulation space (spec
    /// `return_to: accumulation_space`), so the next worker to use that space
    /// takes it. The printed trigger is the owner's own use of the space (spec
    /// predicate `worker_space_used`), the same reading B017 森林鋤 implements
    /// for the same three spaces; a used space cannot be re-entered in the
    /// same round, so every reachable trigger always takes its pile's wood.
    /// Appended at the enum tail so existing serde variants, saved-game bytes
    /// and `CardSet::content_hash` stay byte-identical.
    AfterWorkerSpendAnimalExchange {
        space: Space,
        give: Good,
        give_amount: u32,
        animal: Animal,
        animal_amount: u32,
    },
    /// Each listed good is charged once per family member, including newborns.
    PlayCostPerFamilyMember {
        goods: Vec<(Good, u32)>,
    },
    /// Schedule deliveries when played by a player already in a non-wood house.
    OnPlayScheduleNonWoodHouse {
        good: Good,
        amount: u32,
        rounds: u8,
    },
    /// Once per construction action that adds one or more wooden rooms, by any seat.
    AfterAnyWoodRoomBuildGain {
        good: Good,
        amount: u32,
    },
    /// A115 森林官 (Chief Forester): after the owner uses one of `spaces`
    /// (printed: a wood accumulation space — Forest / Copse / Grove), grant
    /// ONE additional "Sow" action limited to exactly one field (printed:
    /// 畑1つにだけ「種をまく」アクション, spec `grant_action { sow, fields: 1 }`,
    /// `optional: false`, frequency `every_use`). The granted action is a
    /// normal sow: it needs an empty plowed field and a grain/vegetable in
    /// supply, so the handler offers every payable (field, crop) planting and
    /// resolves without pausing when no candidate exists (A023/A095
    /// precedent). See `docs/bga-card-effect-vocabulary.md`'s `grant_action`
    /// row (`sow`). Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay byte-identical.
    AfterWorkerSpaceSowOneField {
        spaces: Vec<Space>,
    },
    /// After this owner completes a major improvement, including exchanges.
    AfterImprovementGainAnimalIfMajor {
        animal: Animal,
        amount: u32,
    },
    /// E099 無関心な親 (Uncaring Parents): at the end of each harvest, if the
    /// owner lives in a house of `house` material (printed: stone), gain
    /// `points` bonus points (`Player::bonus_points`; printed `card_points`
    /// is deliberately untouched — it must always equal the sum of printed
    /// points of played cards). Fired from the harvest-tail dispatcher
    /// (`EventKind::AfterHarvestComplete`), the same 「各収穫の終わりに」 site
    /// as A145 綱作り / C066 永遠のライ麦畑, and only during actual harvest
    /// rounds (4, 7, 9, 11, 13, 14). Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// byte-identical.
    AfterHarvestGainPointsIfHouse {
        house: House,
        points: u32,
    },

    /// A printed after-work payout containing several goods is one effect.
    AfterWorkerGainBundle {
        spaces: Vec<Space>,
        goods: Vec<(Good, u32)>,
    },
    /// On a completed Bake Bread action, gain food if the owner keeps this animal.
    AfterBakeBreadGainIfAnimal {
        animal: Animal,
        amount: u32,
    },
    /// B147 緑衣の狩人 (Green Huntsman): after the owner uses `space` (a wood
    /// accumulation space — Forest / Copse / Grove), optionally pay `pay_amount`
    /// of `pay_good` (1 grain) to gain `amount` of `animal` (1 boar). The
    /// owner's yes/no decision pauses the after-worker chain through
    /// `PendingKind::Custom` (payload type `after_worker_optional`, action
    /// `optional_pay_good_gain_animal`); the payment and the animal placement
    /// happen at resolution ([`apply_after_worker_optional_decision`]). A
    /// decline changes nothing. A separate variant (instead of widening
    /// `AfterWorkerOptionalExchange`, whose `receive` is a `Good` and can
    /// never be a livestock species) keeps the serialized shape of existing
    /// variants byte-identical for saves and content hashes. Appended at the
    /// enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterWorkerOptionalPayGoodGainAnimal {
        space: Space,
        pay_good: Good,
        pay_amount: u32,
        animal: Animal,
        amount: u32,
    },

    /// Food and points for each room the owner builds in this material.
    AfterRoomBuildPerRoomFoodPoints {
        house: House,
        food: u32,
        points: u32,
    },
    /// Optional purchase of this one livestock species after using this space.
    AfterWorkerOptionalBuySpecificAnimal {
        space: Space,
        animal: Animal,
        food_cost: u32,
    },
    /// B094: wood before the Fencing space, then optionally keep this turn.
    StockProtectorFencing {
        wood: u32,
    },
    /// Generalized play cost (`V08_PLAY_COST`): supports OR alternatives
    /// (`one_of`), conjunctions (`all_of`), round-banded costs (`by_round`),
    /// animal payment (`animal`), and returning a farm stable (`return_stable`).
    /// Evaluated during `can_play` / `play_validate_pay`; no-op in event dispatch.
    PlayCost {
        expr: PlayCostExpr,
    },
    /// B163 Pastor: on play, if the owner is the ONLY player with exactly
    /// `rooms` rooms, gain all `(good, amount)` entries. Appended at the enum
    /// tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    OnPlayGainIfOnlyOwnerWithRooms {
        rooms: u8,
        gains: Vec<(Good, u32)>,
    },
    /// B139 森林科学者 (Forest Scientist): at each round's Return Home phase
    /// (`EventKind::RoundEnd`, harvest rounds included), when no wood stands
    /// on the game board's wood accumulation spaces (Forest / Copse / Grove),
    /// the owner gains `food_rounds_1_4` food in rounds 1-4 and
    /// `food_round_5_plus` food from round 5 on (printed card: 1 food, then
    /// 2 food). The board reading follows the V03 foundation
    /// `board_accumulation_total(public, AccumGoodFilter::Good(Wood))`;
    /// wood scheduled on future round spaces and card-based wood
    /// accumulation spaces stay in the spec's unresolved scope. Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    RoundEndGainIfBoardWoodEmpty {
        food_rounds_1_4: u32,
        food_round_5_plus: u32,
    },
    /// C113 冬場の管理人 (Winter Caretaker): at the end of each harvest, the
    /// owner may pay exactly `cost_amount` of `cost` (printed: 2 food) to buy
    /// `gain_amount` of `gain` (printed: 1 vegetable), once per harvest. The
    /// harvest-tail dispatch (`EventKind::AfterHarvestComplete`) cannot carry
    /// a player decision (`pause_permitted: false`; a pending decision created
    /// there has no resolution window — PR #385 review finding (c)), so — like
    /// C103 青果商 / A076 わら粘土 / E102 獲得者 (the B009 むち
    /// fixed-engine-policy family) — the engine applies the printed purchase
    /// exactly when the owner can pay the full cost, and an unaffordable
    /// purchase spends nothing (never a partial payment). Appended at the
    /// enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    AfterHarvestOptionalExchange {
        cost: Good,
        cost_amount: u32,
        gain: Good,
        gain_amount: u32,
    },
    /// A054 Credit: settle one food at the end of a non-harvest round.
    /// With no food in stock, take one begging marker instead.
    NonHarvestRoundEndFoodDebt,
    /// Immediately before each harvest (`trigger: before_harvest`), the owner
    /// may discard grain from distinct standing grain fields to gain wild boars
    /// (B165 獲物調達人 / Game Provider).
    /// Executed plan-driven via `FeedingPlan::b165_grain_fields` before the
    /// harvest field phase; the event dispatcher scan stays dormant.
    /// Appended at the enum tail so existing serde variants and content hashes
    /// remain byte-identical.
    BeforeHarvestDiscardFieldGrainForBoars {
        /// `(distinct_grain_fields_to_discard, boars_gained)` tiers.
        tiers: Vec<(u32, u32)>,
    },
    /// Card-stacking vocabulary (mechanism t_8ad80548, applied by D126 畑の
    /// 耕作者): on play, load `tokens` as an ordered LIFO stack on this card
    /// (bottom-to-top order, so the LAST listed token is the top). The stack
    /// lives in `PublicState::card_stacks` keyed by (player, card_id) and is
    /// created by the engine's play executor once the card is in the played
    /// zone (`Game::load_played_card_stacks`); this projection path has no
    /// access to the game state, so it no-ops here. Consumption is card
    /// specific: D126 takes the top good on every field-tile harvest
    /// (`harvest.rs`). Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `content_hash` stay byte-identical.
    CardStackLoad {
        tokens: Vec<CardStackToken>,
    },
    /// D145 屋根点検者 (Roof Examiner): on play, gain `good` at the highest
    /// `(min_major_improvements, amount)` tier reached by the owner's major
    /// improvements in play (printed: reed 2/3/4/5 for 1/2/3/4+ majors; 0
    /// majors grants nothing and 5+ stays at the 4+ tier). Appended at the
    /// enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical.
    OnPlayGainByMajorImprovementsThresholds {
        good: Good,
        tiers: Vec<(u32, u32)>,
    },
    /// Reusable `operation: spend_resource` foundation: at `trigger`, the owner
    /// may (when `optional == true`) choose one affordable option from `options`
    /// to spend its `costs` and receive its `gain_goods`, `gain_animal`, and/or
    /// `gain_points`.
    ///
    /// - Work-phase triggers (`AfterWorkerSpaces`, `AfterBakeBread`) pause with
    ///   [`crate::pending::PendingKind::SpendResource`] when at least one option
    ///   is affordable.
    /// - Harvest triggers (`HarvestStart`, `HarvestFieldPhase`, `HarvestFeeding`)
    ///   are executed plan-driven via `FeedingPlan::spend_choices`.
    ///
    /// Appended at the enum tail so existing serde variants and content hashes
    /// remain byte-identical.
    SpendResource {
        trigger: SpendResourceTrigger,
        options: Vec<SpendResourceOption>,
        optional: bool,
    },
    /// E048 町役場 (Town Hall): during each harvest feeding phase, if the
    /// owner lives in a clay house, gain `clay_amount` of `good`; if in a
    /// stone house, gain `stone_amount` of `good`. Wood houses grant nothing
    /// (implicit 0). Appended at the enum tail for serde compatibility.
    HarvestFeedingGainIfHouse {
        good: Good,
        clay_amount: u32,
        stone_amount: u32,
    },
    /// E136 畜産労働者 (Animal Husbandry Worker): on play, the unstarted-rounds
    /// table grants wood AND free "Build Fences" actions. `unstarted_rounds =
    /// 14 - current_round`; the highest tier whose `min_unstarted_rounds` is
    /// at or below it fires (non-cumulative, same table shape as the sibling
    /// A135/E135 cards; below all thresholds nothing is granted). The
    /// triggered tier grants `amount` of `good` and `fence_spaces` free
    /// pasture fences using the B002 小牧場 mechanism (empty farmyard cells
    /// become pastures at no wood cost; cell choice is deterministic).
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes stay unchanged.
    OnPlayUnstartedRoundsWoodAndFence {
        good: Good,
        thresholds: Vec<(u8, u32)>,
        fence_spaces: u8,
    },
    /// All-player end-game bonus: when ANY player has this card in play, the
    /// comparative rule is evaluated for every player and each player's
    /// bonus is added to `card_bonus` in `standings_with_cards` (owner and
    /// opponents alike; each in-play card awards independently).
    /// Appended at the enum tail so existing serde variants stay unchanged.
    AllPlayerEndGameBonus {
        rule: AllPlayerScoreBonusRule,
    },
    /// Priority 4 cluster 2 cards (A039/A100/B085/B093/B096/B119/E028/E090): explicitly
    /// isolated in `cluster_two_cards()`; not in the default pool. Implementation
    /// incomplete: some effects are no-op placeholders pending future wiring.
    HardCluster2Card {
        kind: crate::hard_cluster_2_ops::HardCluster2CardKind,
    },
    /// C095 カゴ編み (Basket Weaver): on play, build one listed Major
    /// Improvement from the public market for the card-specified fixed cost.
    /// The market item and full cost are checked before any mutation; if the
    /// item is unavailable or unaffordable, the play succeeds without a build.
    /// Appended to preserve existing serialized CardEffect variant indices.
    OnPlayBuildMajorImprovement {
        options: Vec<Improvement>,
        cost: Vec<(Good, u32)>,
    },
    /// A043 堆肥 (Farmyard Manure): whenever the owner builds at least one
    /// stable during their own turn, place `amount` food on each of the next
    /// `rounds` round spaces. Multiple stables in one action are one trigger.
    /// Paired with `StartRoundCollectOwnRoundSpace`.
    AfterStableBuildPlaceFoodOnRoundSpaces {
        amount: u32,
        rounds: u8,
    },
    /// E094 預言者 (Prophet): after the mandatory renovation half, the owner
    /// may immediately take one Build Fences action at the normal cost
    /// (printed: 「その後、『柵の建設』アクションを行うことができる」, spec
    /// `optional: true`, `decision_owner: owner`). The cell is a player
    /// decision the play executor cannot pause for (Issue #268 R2-P0-2), so
    /// it is picked deterministically: the first legal single-cell region
    /// in farm order that the standing fence budget can pay for
    /// (`engine::single_cell_pasture`, the default detail policy's
    /// candidate, which already checks the empty cell, the future-site
    /// lock, pasture adjacency, the 15-segment cap and
    /// `fence_material_budget`). The build runs on a trial clone through
    /// the ordinary `build_pastures_with_plan` path and commits only on
    /// success, so engine legality, the wood/discount payment rules and
    /// every failure mode (unaffordable, no new segment) degrade to a
    /// no-op — the play itself never fails. Appended at the enum tail so
    /// existing serde variants and saved-game bytes stay unchanged.
    OnPlayBuildFences,
    /// A136 監督官 (Drudgery Reeve): on play, gain `good` × the amount for the
    /// highest `(min_remaining, amount)` row with `min_remaining <=` the
    /// unstarted-rounds count (`14 - round`; printed 3/6/9 -> 2/3/4 wood).
    /// Printed tiers are cumulative ("at least"), non-stacking, and grant `0`
    /// when below every threshold (e.g. round 14 -> 0 remaining). Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical for unaffected cards.
    OnPlayGainByRemainingRounds {
        good: Good,
        rows: Vec<(u8, u32)>,
    },
    /// B082 資産価値 (Asset Value): at the end of each harvest, the owner may
    /// buy exactly one building resource (1 food -> 1 wood, 1 food -> 1 clay,
    /// 2 food -> 1 reed, 2 food -> 1 stone), at most one purchase per harvest.
    /// The printed purchase table is the 収穫後任意購入トリガー vocabulary
    /// ([`crate::harvest_and_trigger_ops::AssetValuePurchase`], main since
    /// PR #2296); this unit variant keeps the definition declarative without
    /// duplicating the printed costs in a second encoding. The harvest-tail
    /// dispatch cannot carry a player decision (`pause_permitted: false`; a
    /// pending decision created there has no resolution window — PR #385
    /// review finding (c)), so the handler applies the fixed engine policy
    /// (C113 冬場の管理人 / C103 青果商 / E102 獲得者 / B009 むち family): buy
    /// the first printed option the owner can afford, and "no option is
    /// affordable" is the printed decline. The explicit owner decision stays
    /// available outside the dispatch through
    /// [`crate::harvest_and_trigger_ops::PostHarvestPurchaseTrigger`]
    /// (data/bga-card-tests/B082.json contract). Appended at the enum tail so
    /// existing serde variants, saved-game bytes and `CardSet::content_hash`
    /// stay byte-identical for unaffected cards.
    AfterHarvestOptionalPurchase,
    /// Common vocabulary (Issue #2165): each time ANOTHER player renovates
    /// their house TO `house`, the owner gains `amount` of `good` once for
    /// that renovation. A direct wood -> stone renovation also counts (the
    /// gate is the post-action house, mirroring the C149 資材再生業者
    /// Compendium reading); the owner's own renovation and a renovation to
    /// any other house never fire. Fired from the other-player
    /// clay-construction scan in `dispatch_other_player_renovation`, the
    /// same site as [`CardEffect::AfterOtherPlayerRenovationGain`], so the
    /// ordinary path and the paused-chain resume path share one award.
    /// First application: D163 旅する壁職人's stone half (the card itself is
    /// defined separately; this variant is not D163-specific). Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical for unaffected cards.
    AfterOtherPlayerRenovationToHouseGain {
        house: House,
        good: Good,
        amount: u32,
    },
    /// Common vocabulary (Issue #2165): for each room of material `house`
    /// ANOTHER player builds in one construction action, the owner gains
    /// `amount` of `good` per room. The per-room unit follows the Revised
    /// edition printed wording "builds a stone room" (Compendium v4.1;
    /// docs/rule-decisions.md 2026-12-14 D162-D166 batch, plan A) — the same
    /// granularity [`CardEffect::AfterRoomBuildGain`] uses owner-side.
    /// Rooms are only attributed when the pre-action snapshot and the
    /// post-action player both live in `house` (the
    /// `rooms_built_of_material` gate), so a same-action renovation never
    /// double-counts as room builds. Fired from
    /// `dispatch_other_player_renovation` alongside
    /// [`CardEffect::AfterOtherPlayerRenovationToHouseGain`] and, for
    /// pending granted Build Rooms actions, from
    /// `dispatch_other_player_room_build_gains`. First application: D163
    /// 旅する壁職人's stone-room half. Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// byte-identical for unaffected cards.
    AfterOtherPlayerRoomBuildGain {
        house: House,
        good: Good,
        amount: u32,
    },
    /// B063 味見: immediately before paying an occupation's food cost, the
    /// owner may exchange `give_amount` of `give` for `receive_amount` of
    /// `receive`. The pre-payment work window ensures the gained food can fund
    /// the occupation itself. Appended to preserve serialized variant indices.
    BeforePayOccupationCostOptionalExchange {
        space: Space,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
    },
    /// E115 種の下僕 (Seed Servant): after the owner uses one of `spaces`,
    /// grant an additional `action` (Bake Bread after Grain Seeds, Sow
    /// after Vegetable Seeds; spec `grant_action`, `optional: true`,
    /// frequency `every_use`, in `data/bga-card-specs/E115.json`). The
    /// owner answers through `PendingKind::GrantedAction`, which pauses
    /// only when the granted action is currently performable and declines
    /// on the one-shot headless path when `optional`. This is the E115-only
    /// subset of PR #2153's V05 `GrantActionAfterSpace`; unifying the
    /// granted-action pendings with `AfterWorkerSpaceBakeBread` /
    /// `AfterWorkerSpaceSowOneField` stays open (Issue #714). Appended at
    /// the enum tail so existing serde variants, saved-game bytes and
    /// `CardSet::content_hash` stay byte-identical for unaffected cards.
    GrantActionAfterSpace {
        spaces: Vec<Space>,
        action: crate::turn_flow_ops::GrantedActionKind,
        optional: bool,
    },
    /// E026 日時計 (Sundial), end-of-work-phase offer (PR #919 split port,
    /// its end-of-work-phase trigger chapter): at the end of the work phase
    /// the owner MAY perform a sow action without placing a worker (printed:
    /// 「ラウンド7と9の労働フェイズの終わりに、人物を配置せずに「種をまく」
    /// アクションを行うことができる」). The offered sow is a FULL sow action
    /// (`max_plantings: 2`, `allow_bake: true` — up to two plantings with
    /// baking); the round window is `allowed_rounds: Some(vec![7, 9])`: the
    /// printed rounds 7 and 9 ONLY, never the closed range 7..=9.
    /// `round_min`/`round_max` express open ranges and stay `None` here
    /// (kept from the PR #919 vocabulary shape so its narrower E023 single-
    /// planting offer can share the same variant later).
    ///
    /// The effect is dispatched from `EventKind::WorkPhaseEnd` (before
    /// workers return home and before the harvest). The optional accept/
    /// decline needs the work-phase-end pending-decision mechanism
    /// (Issue #2168 / #2171; E026 wiring: Issue #2700); until that lands the
    /// effect resolves as the printed decline (「～ことができる」 permits
    /// doing nothing). Appended at the enum tail so existing serde variants,
    /// saved-game bytes and `CardSet::content_hash` stay byte-identical for
    /// unaffected cards.
    WorkPhaseEndOfferSow {
        /// Full sow action for E026 is up to two plantings.
        max_plantings: u32,
        /// Full sow action for E026 includes the optional Bake Bread.
        allow_bake: bool,
        /// Open round range floor (inclusive). `None` = no lower bound.
        round_min: Option<u8>,
        /// Open round range ceiling (inclusive). `None` = no upper bound.
        round_max: Option<u8>,
        /// Explicit round set (E026: `Some(vec![7, 9])`); takes precedence
        /// over `round_min`/`round_max` when present.
        allowed_rounds: Option<Vec<u8>>,
    },
    /// C072 収穫祭計画 (Harvest Festival Planning): on play, immediately run
    /// the field phase of a harvest for the owner's farm only, then gain a
    /// "Major or Minor Improvement" action (spec steps `run_field_phase`
    /// then `grant_action { major_or_minor_improvement }`, both
    /// `optional: false`). The field phase runs the harvest-field card
    /// effects, crop yields, field-stone collection and card-field harvest
    /// of that phase (never feeding/breeding or the harvest plan steps) —
    /// see `harvest::yield_field_phase_for_player` for the scope contract.
    /// The granted action pauses through
    /// `PendingKind::MajorOrMinorImprovementAction` (the A095 decision,
    /// `declinable: false`) with candidates computed after the field
    /// phase; with no legal candidate the effect resolves without pausing.
    /// Owned by `dispatch_play`'s dedicated scan in `card_events::dispatch`
    /// (the play executor cannot pause its Before phase), so the generic
    /// dispatcher scan stays dormant for this variant. The legacy
    /// single-player projections run the field-phase rewards and yields
    /// only: they have no market or hand, so no action can be granted.
    /// Appended at the enum tail so existing serde variants, saved-game
    /// bytes and `CardSet::content_hash` stay byte-identical for
    /// unaffected cards.
    OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement,
}

impl CardEffect {
    /// Stable public name for this implemented effect category. Used to build
    /// the neutral draft-AI catalog (#104). It describes only effects the
    /// engine actually implements, never a guessed printed effect.
    /// Stable tag for this variant (UI / serialized summaries).
    ///
    /// Issue #2117 (C1): the table lives in [`crate::card_effect_meta::meta`]
    /// so this and the dispatch phase are read from one place.
    pub fn public_tag(&self) -> &'static str {
        crate::card_effect_meta::meta(self).tag
    }
}

/// Apply static on-play (Before phase) effects without a game round.
/// Round-dependent effects must use the round-aware play path instead.
pub fn apply_on_play_effects(set: &CardSet, player: &mut Player, id: &str) -> Result<(), String> {
    apply_on_play_effects_at_round(set, player, id, None)
}

/// E094 預言者 (Prophet): the granted Build Fences action at the normal
/// cost (printed: 「その後、『柵の建設』アクションを行うことができる」). The cell
/// is a player decision the play executor cannot pause for (Issue #268
/// R2-P0-2), so it is picked deterministically: the first legal single-cell
/// region in farm order that the standing fence budget can pay for
/// (`engine::single_cell_pasture` — the default detail policy's candidate,
/// which already checks the empty cell, the future-site lock, pasture
/// adjacency, the 15-segment cap and `fence_material_budget`). The build
/// runs through the ordinary `build_pastures_with_plan` path on a trial
/// clone and commits only on success, so engine legality and the
/// wood/discount payment rules are unchanged and every failure mode
/// (unaffordable site, no new segment) degrades to a no-op — the play
/// itself always succeeds. Shared by the dispatcher handler
/// (`card_events::on_play::handle_on_play_build_fences`) and this play
/// projection.
pub(crate) fn grant_on_play_build_fences(player: &mut Player) {
    let Some(cell) = crate::engine::single_cell_pasture(player) else {
        return;
    };
    let mut trial = player.clone();
    if crate::engine::build_pastures_with_plan(&mut trial, &[vec![cell]], None, None).is_ok() {
        *player = trial;
    }
}

pub(crate) fn apply_on_play_effects_at_round(
    set: &CardSet,
    player: &mut Player,
    id: &str,
    round: Option<u8>,
) -> Result<(), String> {
    let card = set.definition(id).ok_or("unknown card")?;
    if round.is_none()
        && card.effects.iter().any(|effect| {
            matches!(
                effect,
                CardEffect::OnPlayUnstartedStageBonus
                    | CardEffect::OnPlayGainAmountEqualRound { .. }
                    | CardEffect::HarvestFinalBonusExchange { .. }
                    | CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
            )
        })
    {
        return Err("on-play effect requires the current round".into());
    }
    for effect in &card.effects {
        match effect {
            CardEffect::HarvestFinalBonusExchange { .. } => {
                let round = round
                    .filter(|round| (1..=14).contains(round))
                    .ok_or("final bonus exchange requires a real play round")?;
                crate::bonus_scoring_ops::record_card_play_round(player, id, round);
            }
            CardEffect::OnPlayGain { good, amount } => {
                safe_gain(player, *good, *amount)?;
            }
            CardEffect::OnPlayGainAmountEqualRound { good } => {
                let round = round.ok_or("on-play effect requires the current round")?;
                safe_gain(player, *good, u32::from(round))?;
            }
            CardEffect::OnPlayGainAnimal { animal, .. } => {
                accommodate_one_animal(player, id, *animal, set);
            }
            CardEffect::OnPlayGainChoice { options } => {
                // Deterministic default: grant the first option.
                if let Some((good, amount)) = options.first() {
                    safe_gain(player, *good, *amount)?;
                }
            }
            CardEffect::OnPlayGainPerStored {
                stored,
                divisor,
                good,
                amount,
            } => {
                let bonus = (player.supply.get(*stored) / *divisor)
                    .checked_mul(*amount)
                    .ok_or("on-play card bonus overflow")?;
                safe_gain(player, *good, bonus)?;
            }
            CardEffect::OnPlayGainIfHouse {
                house,
                rooms,
                good,
                amount,
            } if player.house == *house && player.rooms() == usize::from(*rooms) => {
                safe_gain(player, *good, *amount)?;
            }
            // B073 贈り物かご: only the table row whose room count matches the
            // owner exactly resolves; a non-matching row falls through to the
            // catch-all below and grants nothing.
            CardEffect::OnPlayGainIfRoomCount {
                rooms,
                good,
                amount,
            } if player.rooms() == usize::from(*rooms) => {
                safe_gain(player, *good, *amount)?;
            }
            CardEffect::OnPlayGainByEmptyFields { good, tiers } => {
                let amount = resolve_threshold_tier(empty_field_count(player), tiers);
                if amount > 0 {
                    safe_gain(player, *good, amount)?;
                }
            }
            CardEffect::OnPlayGainByAnimalTiers {
                animal,
                good,
                tiers,
            } => {
                let amount = animal_threshold_gain(player, *animal, tiers);
                safe_gain(player, *good, amount)?;
            }
            // A001/C002/E001: free (or card-priced) stable builds; sites are
            // picked deterministically from the legal candidates (A001: the
            // cell of a fenced one-cell pasture only).
            CardEffect::OnPlayBuildStable {
                amount,
                wood_cost,
                scope,
            } => {
                for _ in 0..*amount {
                    let Some(cell) = crate::engine::free_stable_site_candidates(player, *scope)
                        .into_iter()
                        .next()
                    else {
                        break;
                    };
                    crate::engine::build_free_stable(player, cell, *wood_cost)?;
                }
            }
            // The legacy single-player projection has no shared improvement
            // market; the game-context CardPlayed dispatcher executes this.
            CardEffect::OnPlayBuildMajorImprovement { .. } => {}
            CardEffect::OnPlayRenovate {
                cost,
                optional,
                target_house,
            } => {
                if *optional {
                    if crate::engine::can_renovate_with_cost(player, *cost, *target_house) {
                        crate::engine::renovate_with_cost(player, *cost, *target_house)?;
                    }
                } else {
                    crate::engine::renovate_with_cost(player, *cost, *target_house)?;
                }
            }
            // E094 預言者 (Prophet): the granted normal-cost fence action —
            // deterministic first legal cell, trial-clone commit, no-op
            // otherwise (shared with the dispatcher handler).
            CardEffect::OnPlayBuildFences => grant_on_play_build_fences(player),
            // C072 収穫祭計画: the legacy projection has no market or hand,
            // so it runs the field phase (harvest-field rewards first, then
            // the crop yields) but cannot grant the improvement action —
            // the production `dispatch_play` scan owns the grant. No card
            // stacks are threaded here, so the D126 take is skipped.
            CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => {
                harvest_field_rewards(set, player)?;
                crate::harvest::yield_field_phase_for_player(player, 0, set, None)?;
            }
            CardEffect::OnPlayGainEachWithAtLeast {
                goods,
                threshold,
                amount,
            } => {
                for good in goods {
                    if player.supply.get(*good) >= *threshold {
                        safe_gain(player, *good, *amount)?;
                    }
                }
            }
            CardEffect::OnPlayFirstOccupationImprovementBonus => {
                award_first_occupation_improvement_bonus(set, player, id)?;
            }
            CardEffect::OnPlayUnstartedStageBonus => {
                award_unstarted_stage_bonus(player, round.ok_or("missing current round")?)?;
            }
            CardEffect::OnPlayPayAnimal { animal, amount } => {
                crate::field_sow_occ_ops::remove_animals_from_any_location(
                    player, *animal, *amount,
                )?;
            }
            CardEffect::OnPlayGainPerCompletedRoundDiv {
                good,
                divisor,
                amount,
            } => {
                let r = round.ok_or("missing current round")?;
                let amt = u32::from(r.saturating_sub(1))
                    .checked_div(*divisor)
                    .unwrap_or(0)
                    * *amount;
                safe_gain(player, *good, amt)?;
            }
            CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
            | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => {}
            // Issue #2165 vocabulary: other-player renovation/room-build
            // rewards resolve in the clay-construction dispatch scan, never
            // as on-play effects; listed explicitly so the legacy projection
            // drops them deliberately rather than by catch-all.
            CardEffect::AfterOtherPlayerRenovationToHouseGain { .. }
            | CardEffect::AfterOtherPlayerRoomBuildGain { .. } => {}
            CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
                let bonus = improvement_count_in_front(set, player)
                    .checked_mul(*amount)
                    .ok_or("on-play card bonus overflow")?;
                safe_gain(player, *good, bonus)?;
            }
            CardEffect::OnPlayGainPerCount {
                count_kind,
                good,
                amount,
            } => {
                let count = match count_kind {
                    CountKind::Occupations => occupation_count(set, player) as u32,
                    CountKind::ClayRooms => clay_room_count(player) as u32,
                    CountKind::Improvements => improvement_count_in_front(set, player),
                    CountKind::MajorImprovements => player.improvements.len() as u32,
                    CountKind::FamilyMembers => player.family as u32,
                    CountKind::MajorImprovementsBottomRow => {
                        major_improvements_bottom_row(player) as u32
                    }
                    CountKind::SownFields => sown_field_count(player) as u32,
                    CountKind::GrowingCropFields(crop) => growing_crop_field_count(player, *crop),
                };
                let bonus = count
                    .checked_mul(*amount)
                    .ok_or("on-play card bonus overflow")?;
                safe_gain(player, *good, bonus)?;
            }
            // B002 小牧場 (Mini Pasture): free single-cell pasture, cell picked
            // deterministically from the legal candidates (player state only).
            CardEffect::OnPlayBuildPasture { spaces } => {
                for _ in 0..*spaces {
                    let Some(cell) = crate::engine::free_single_cell_pasture_candidates(player)
                        .into_iter()
                        .next()
                    else {
                        break;
                    };
                    crate::engine::build_free_single_cell_pasture(player, cell)?;
                }
            }
            // E136 畜産労働者 and the AllPlayerEndGameBonus scoring rules are
            // C143 石買い付け人 (Stone Buyer): conditional exchange — no
            // payment resource, no exchange (and never a play failure).
            CardEffect::OnPlayExchangeGain {
                give,
                give_amount,
                receive,
                receive_amount,
            } => {
                if player.supply.get(*give) >= *give_amount {
                    player.supply.pay(*give, *give_amount)?;
                    safe_gain(player, *receive, *receive_amount)?;
                }
            }
            // A036 ファサード彫刻 / D009 獲物の交換: on-play exchange (simplified
            // legacy path). For give_is_cost=true, the cost was already paid;
            // just grant receive. For give_is_cost=false, deduct give and
            // grant receive (A036). This projection mirrors the production
            // handler's unit arithmetic: the give bundle lists one entry per
            // unit of each resource one exchange costs, so duplicate entries
            // multiply the price (D009 pays [Sheep, Sheep] = 2 sheep per
            // unit), and each distinct resource is paid once per unit.
            // Optional exchanges with nothing to pay are skipped. `cap`
            // limits the units when a static cap is printed; A036's completed-
            // harvest cap needs the round, which this hand-less projection
            // cannot see (the production path derives it from
            // DispatchContext.round + HARVEST_ROUNDS), so a dynamic cap is
            // treated as unbounded here — Round 1 P1-4 tail, dispatcher
            // contract tests in tests/ch06_onplay_exchange.rs.
            CardEffect::OnPlayExchange {
                give,
                receive,
                give_is_cost,
                optional,
                cap,
            } => {
                // Units limited by every distinct give resource.
                let mut units: u32 = 1;
                let mut settled: Vec<ExchangeResource> = Vec::new();
                for give_res in give {
                    if settled.contains(give_res) {
                        continue;
                    }
                    settled.push(*give_res);
                    let per_unit = give.iter().filter(|other| *other == give_res).count() as u32;
                    let available = match give_res {
                        ExchangeResource::Good(g) => player.supply.get(*g),
                        ExchangeResource::Animal(a) => player.animal_count(*a),
                        ExchangeResource::Points => u32::MAX, // never held
                    };
                    units = units.min(available / per_unit.max(1));
                }
                if let Some(cap) = cap {
                    units = units.min(*cap);
                }
                if units == 0 {
                    if !optional {
                        return Err("not enough resources to exchange".into());
                    }
                    continue;
                }
                if !give_is_cost {
                    // Deduct give resources (each DISTINCT resource once — the
                    // duplicate [Sheep, Sheep] entries are one 2-sheep price).
                    let mut settled: Vec<ExchangeResource> = Vec::new();
                    for give_res in give {
                        if settled.contains(give_res) {
                            continue;
                        }
                        settled.push(*give_res);
                        let per_unit =
                            give.iter().filter(|other| *other == give_res).count() as u32;
                        let total_give = per_unit.checked_mul(units).ok_or("exchange overflow")?;
                        match give_res {
                            ExchangeResource::Good(g) => {
                                player.supply.pay(*g, total_give)?;
                            }
                            ExchangeResource::Animal(a) => {
                                player.remove_animals(*a, total_give)?;
                            }
                            ExchangeResource::Points => {}
                        }
                    }
                }
                // Grant receive resources
                for receive_res in receive {
                    match receive_res {
                        ExchangeResource::Good(g) => {
                            let next = player
                                .supply
                                .get(*g)
                                .checked_add(units)
                                .ok_or("resource overflow")?;
                            player.supply.set(*g, next);
                        }
                        ExchangeResource::Animal(a) => {
                            let plan = crate::card_events::auto_animal_plan(player, *a, units);
                            crate::engine::place_animals(player, &plan, units, &set.definitions)
                                .map_err(|e| {
                                    format!("on-play exchange animal placement failed: {e}")
                                })?;
                        }
                        ExchangeResource::Points => {
                            player.card_points = player
                                .card_points
                                .checked_add(units as i32)
                                .ok_or("card points overflow")?;
                        }
                    }
                }
            } // B009 むち (Beating Rod): gain, or pay to gain one animal.
            // Deterministic policy: exchange whenever the payment resource is
            // available; the animal is placed through the derived plan (same
            // vocabulary as OnPlayGainAnimal, overflow discarded).
            CardEffect::OnPlayGainOrExchangeAnimal {
                gain_good,
                gain_amount,
                pay_good,
                pay_amount,
                animal,
            } => {
                if player.supply.get(*pay_good) >= *pay_amount {
                    player.supply.pay(*pay_good, *pay_amount)?;
                    let plan = crate::card_events::auto_animal_plan(player, *animal, 1);
                    crate::engine::place_animals(player, &plan, 1, &set.definitions)
                        .map_err(|e| format!("on-play animal placement failed: {e}"))?;
                } else {
                    safe_gain(player, *gain_good, *gain_amount)?;
                }
            }
            // B003 (OnPlayDrawPlayOrPassOccupation) and B005
            // (OnPlayGainByHandOccupationCount) read the owner's HAND, which
            // this hand-less projection path cannot see. They are resolved by
            // the play dispatcher's handlers (card_events.rs) and intentionally
            // no-op here, exactly like the A-deck's hand-dependent A003.
            CardEffect::AnimalHolding {
                kind,
                capacity,
                unused_food_yield,
            } => {
                let mut holding =
                    crate::card_animal_hold::CardAnimalHolding::new(id, *kind, *capacity);
                holding.unused_food_yield = *unused_food_yield;
                crate::card_animal_hold::register(player, holding);
            }
            CardEffect::Passive { rule } => match rule {
                PassiveRule::PastureCapacity(n) => player.pasture_capacity_bonus += n,
                PassiveRule::FenceWoodDiscount(n) => player.free_fence_wood += n,
                PassiveRule::ImprovementWoodDiscount(n) => player.improvement_wood_discount += n,
                PassiveRule::WoodenRoomCost(n) => player.wooden_room_cost = Some(*n),
                PassiveRule::RoomCost(n) => player.room_material_cost = Some(*n),
                PassiveRule::MajorStoneDiscountByRooms => {
                    player.major_stone_discount_by_rooms = true
                }
                PassiveRule::StoneDiscount(n) => player.stone_cost_discount += n,
                PassiveRule::HousingSpace(n) => player.extra_housing += n,
                PassiveRule::FeedingDiscountPerPerson(n) => {
                    player.feeding_discount_per_person =
                        player.feeding_discount_per_person.saturating_add(*n)
                }
                PassiveRule::AllowMajorViaMinor { .. }
                | PassiveRule::AllowMajorViaMinorScoped { .. }
                | PassiveRule::ScopedMajorDiscount { .. }
                | PassiveRule::OtherFieldGain(_)
                | PassiveRule::OwnFieldGain(_)
                | PassiveRule::BeforeOccupationCost(_)
                | PassiveRule::BeforeOccupationCostCopyFoodCounter
                | PassiveRule::BeforeImprovementCostGain { .. }
                | PassiveRule::ForbidOccupationPlay
                | PassiveRule::IgnoreOccupationLessons
                | PassiveRule::IgnoreOccupationNeighborRound13
                | PassiveRule::IgnoreOccupationUrgentWishFirstPerson
                | PassiveRule::IgnoreOccupationWishForChildren
                | PassiveRule::IgnoreOccupationDayLaborerNonAccumulatingR1To9
                | PassiveRule::IgnoreOccupationStoneAndBuildingResource
                | PassiveRule::ConstructionReedForWood
                | PassiveRule::CarpentersHammer
                | PassiveRule::SpecialFoodFirstAccumulationLivestock => {}
                PassiveRule::HardworkingManPersonalSpace => {}
                PassiveRule::StoneRoomDiscount(n) => player.stone_room_cost_discount += n,
                PassiveRule::FirstRenovationStoneDiscount {
                    min_wooden_rooms,
                    discount,
                    direct_to_stone,
                } => {
                    let params = FirstRenovationStoneDiscount {
                        min_wooden_rooms: *min_wooden_rooms,
                        discount: *discount,
                        direct_to_stone: *direct_to_stone,
                    };
                    player.first_renovation_stone = match player.first_renovation_stone {
                        None => Some(params),
                        Some(existing) => Some(FirstRenovationStoneDiscount {
                            min_wooden_rooms: existing
                                .min_wooden_rooms
                                .min(params.min_wooden_rooms),
                            discount: existing.discount.saturating_add(params.discount),
                            direct_to_stone: existing.direct_to_stone || params.direct_to_stone,
                        }),
                    };
                }
                // D081 屋根梯子: each renovation pays `n` less reed. The engine's
                // renovation gate and payment consult the accumulated field.
                PassiveRule::RenovationReedDiscount(n) => player.renovation_reed_discount += n,
                PassiveRule::PastureWithoutStableBonus(n) => {
                    player.pasture_without_stable_bonus += n
                }
                PassiveRule::LawnFertilizerSizeOne => player.lawn_fertilizer_size_one = true,
                PassiveRule::UnfencedStableBonus(n) => player.unfenced_stable_bonus += n,
                PassiveRule::PastureWithStableBonus(n) => player.pasture_with_stable_bonus += n,
                PassiveRule::ExtraSowCropPerField(n) => player.extra_sow_crop_per_field += n,
                PassiveRule::SowFieldGoodsReduction { per_field } => {
                    player.sow_yield_delta -= *per_field as i32
                }
                PassiveRule::BuildStableAlternateCost { .. } | PassiveRule::OrderedPlowPair => {}
                PassiveRule::SheepBreedingRequirement(n) => {
                    player.sheep_breeding_requirement = Some(*n)
                }
                PassiveRule::SubstituteCost {
                    scope,
                    material_from,
                    material_to,
                    max_per_action,
                } => player
                    .cost_substitutions
                    .push(crate::model::CostSubstitutionRule {
                        scope: *scope,
                        material_from: *material_from,
                        material_to: *material_to,
                        max_per_action: *max_per_action,
                    }),
                PassiveRule::FutureBuildingSite => player.future_building_site = true,
                PassiveRule::FrameBuilderRoomAndRenovationSubstitution => {
                    player.frame_builder_substitution = true
                }
                PassiveRule::PalisadePerimeterFences => player.palisade_perimeter_fences = true,
                PassiveRule::FreeOuterEdgeFences => player.free_outer_edge_fences = true,
                PassiveRule::FreeFieldFencesOnce => player.free_field_fences_once = true,
                PassiveRule::TimberShingleMaker => player.timber_shingle_maker = true,
                PassiveRule::DisableOneStablePasture => {
                    player.must_have_empty_stable_pasture = true
                }
                PassiveRule::RequireEmptyPasture => player.must_have_empty_pasture = 1,
                PassiveRule::OrthogonalAdjacentWood => player.orthogonal_adjacent_wood = true,
                PassiveRule::ProhibitHandDiscard => player.prohibit_hand_discard = true,
                PassiveRule::TrackSheepAcquisition => {
                    // D036: tracking is done in engine.rs when sheep are gained/converted
                }
                // B151 小百姓: the space-occupancy rule is continuous state
                // read live by the engine's availability gates
                // (`engine::passive_shared_space_allowed`), so the play-time
                // projection has nothing to accumulate.
                PassiveRule::IgnoreOccupationExceptMeetingPlace => {}
                // C129 Second Spouse: occupancy-sharing gate read live by
                // engine `passive_shared_space_allowed`; nothing to set on
                // play.
                PassiveRule::SecondSpouseUrgentWishForChildren => {}
                PassiveRule::BassinetFirstOccupied => {
                    // A025: ability is checked in legal_spaces; reset flag at round start
                }
                PassiveRule::SleepingCornerWishForChildren => {
                    player.has_sleeping_corner = true;
                }
                PassiveRule::HomekeeperRoomCapacity => {
                    player.has_homekeeper = true;
                }
                PassiveRule::ConservatorWoodToStone => {
                    player.has_conservator = true;
                }
                PassiveRule::ForbidRenovation => {
                    player.renovation_forbidden = true;
                }
                PassiveRule::CardHousingLatch => {
                    player.grant_card_housing(id);
                }
                PassiveRule::StrawThatchedRoof => {
                    crate::persistent_effects::register_cost_waiver(
                        player,
                        crate::persistent_effects::CostWaiverRule::c014_straw_thatched_roof(),
                    );
                }
                PassiveRule::HuntingTrophy => {
                    for rule in
                        crate::field_sow_occ_ops::SpaceScopedDiscountRule::d082_hunting_trophy()
                    {
                        crate::field_sow_occ_ops::register_space_scoped_discount(player, rule);
                    }
                }
                PassiveRule::WoodExpert => {
                    crate::field_sow_occ_ops::register_flexible_cost_substitution(
                        player,
                        crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::d117_wood_expert(),
                    );
                }
                PassiveRule::Millwright => {
                    crate::field_sow_occ_ops::register_millwright_substitutions(player);
                }
                PassiveRule::CarpentersApprentice
                | PassiveRule::Bricklayer
                | PassiveRule::WoodenHutExtender
                | PassiveRule::ClayPlasterer
                | PassiveRule::ClaySupportsClayRoomCostOverride
                | PassiveRule::ChimneySweep => {}
            },
            CardEffect::OnPlayPlowField {
                fields,
                adjacent,
                vegetable_only,
            } => {
                crate::engine::auto_plow_fields(player, *fields, *adjacent, *vegetable_only)?;
            }
            CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences } => {
                crate::pass_left_special_ops::apply_c001_overhaul_auto(
                    player,
                    usize::from(*free_fences),
                )?;
            }
            CardEffect::OnPlayAddGoodToSingleRemainingFields => {
                crate::pass_left_special_ops::apply_c008_plant_fertilizer(player);
            }
            CardEffect::OnPlayPlowZigzagField => {
                crate::pass_left_special_ops::apply_d001_zigzag_plow(player);
            }
            CardEffect::OnPlayDiscardGrainFieldForWood { wood_per_grain } => {
                crate::pass_left_special_ops::apply_e004_lightning_strike(player, *wood_per_grain)?;
            }
            CardEffect::OnPlayReturnWorkerFromSpace { .. }
            | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. } => {}
            CardEffect::OnPlayAddStoneToEmptyFields { good: _, amount } => {
                for cell in &mut player.farm {
                    if matches!(cell.tile, Tile::Field { crop: None, .. }) {
                        cell.field_stones = cell.field_stones.saturating_add(*amount);
                    }
                }
            }
            CardEffect::OnPlayChoiceGain { options } => {
                if let Some(opt) = options.first() {
                    let amount = match opt.per_animal {
                        Some(animal) => opt.amount.saturating_mul(player.animal_count(animal)),
                        None => opt.amount,
                    };
                    safe_gain(player, opt.good, amount)?;
                }
            }
            // A006 納屋 (Storage Barn): gain 1 of the paired good for each
            // paired major improvement already built in front of the owner
            // (spec `gain_matching_improvement` pairs). Owned-pair check only,
            // no hand or market dependency, so the projection path resolves
            // the same gains as the play dispatcher.
            CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                gain_per_matching_improvement(player, pairs, "card resource overflow")?;
            }
            CardEffect::PostPlayPassLeft => {
                // Zone-move metadata: the engine play arm performs the hand
                // pass after the play transaction; nothing to resolve here.
            }
            // E138: the species choice is queued by the engine's post-work
            // AfterCardPlay scan (the play executor cannot pause); this
            // hand-less projection has no round context and no-ops.
            CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => {}
            CardEffect::OnPlayPayAlternativeCost { options } => {
                let chosen = options
                    .iter()
                    .find(|opt| {
                        opt.iter()
                            .all(|(good, amount)| player.supply.get(*good) >= *amount)
                    })
                    .ok_or_else(|| "cannot pay alternative card cost".to_string())?;
                for (good, amount) in chosen {
                    player.supply.pay(*good, *amount)?;
                }
            }
            CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => {
                let rooms = player.rooms() as u32;
                let extra = u32::from(player.rooms() > usize::from(player.family));
                safe_gain(player, Good::Wood, rooms + extra)?;
            }
            CardEffect::OnPlayExchangeAnimal {
                give,
                give_amount,
                receive,
                receive_amount,
            } => {
                remove_animals_any(player, *give, *give_amount)?;
                auto_place_animals_with_capacity(
                    player,
                    *receive,
                    *receive_amount,
                    &set.definitions,
                )?;
            }
            CardEffect::OnPlayBuyAnimalWithFood { options } => {
                for &(animal, food_cost) in options.iter().rev() {
                    if player.supply.food >= food_cost
                        && crate::card_events::auto_animal_plan(player, animal, 1).discard == 0
                    {
                        player.supply.pay(Good::Food, food_cost)?;
                        auto_place_animals_with_capacity(player, animal, 1, &set.definitions)?;
                        break;
                    }
                }
            }
            CardEffect::OnPlayExchangeUpTo {
                give,
                receive,
                max_amount,
            } => {
                let n = player.supply.get(*give).min(*max_amount);
                if n > 0 {
                    player.supply.pay(*give, n)?;
                    safe_gain(player, *receive, n)?;
                }
            }
            CardEffect::OnPlaySowCrop { crop, max_fields } => {
                sow_first_empty_field(player, *crop, *max_fields)?;
            }
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                for _ in 0..*max_exchanges {
                    let mut traded = false;
                    for (animal, cost) in
                        [(Animal::Cattle, 4), (Animal::Boar, 3), (Animal::Sheep, 2)]
                    {
                        let available: u32 = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                            .iter()
                            .map(|g| player.supply.get(*g))
                            .sum();
                        if available >= cost
                            && crate::card_events::auto_animal_plan(player, animal, 1).discard == 0
                        {
                            pay_building_resources(&mut player.supply, cost)?;
                            auto_place_animals_with_capacity(player, animal, 1, &set.definitions)?;
                            traded = true;
                            break;
                        }
                    }
                    if !traded {
                        break;
                    }
                }
            }
            // D126 畑の耕作者: the stack is game state (`PublicState::
            // card_stacks`), which this hand-less projection cannot reach.
            // The engine's play executor creates it once the card is in the
            // played zone; the projection no-ops exactly like the other
            // game-state-dependent arms above.
            CardEffect::CardStackLoad { .. } => {}
            // E140 荷馬車の運転手 (Carter): no food moves at play time — the
            // window opens in the round AFTER the play and the food is paid by
            // the after-worker dispatcher
            // (`card_events::worker::handle_after_worker_gain_per_building_resource_taken`).
            // Remembering the play round in the shared ledger here (and at the
            // zone-layer move) lets that handler recognise the window; a play
            // without a known round stays unrecorded (dormant window) instead
            // of failing the play.
            CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => {
                if let Some(round) = round.filter(|round| (1..=14).contains(round)) {
                    crate::bonus_scoring_ops::record_card_play_round(player, id, round);
                }
            }
            // E115 種の下僕: the granted Bake Bread / Sow action is an
            // after-worker decision (`PendingKind::GrantedAction`), so the
            // on-play projection intentionally does nothing here.
            CardEffect::GrantActionAfterSpace { .. } => {}
            // E026 日時計 (WorkPhaseEndOfferSow): not an on-play effect. The
            // printed end-of-work-phase sow offer is dispatched by the
            // work-phase-end dispatcher (`card_events` `EventKind::WorkPhaseEnd`
            // path; its accept/decline offer is Issue #2700), so the legacy
            // on-play projection intentionally applies nothing here.
            CardEffect::WorkPhaseEndOfferSow { .. } => {}
            _ => {}
        }
    }
    Ok(())
}

/// Update card_points after a card is successfully played.
/// Called after move_card and effect dispatch.
pub fn update_card_points_on_play(player: &mut Player, points: i32) -> Result<(), String> {
    let next_points = player
        .card_points
        .checked_add(points)
        .ok_or("card points overflow")?;
    player.card_points = next_points;
    Ok(())
}

/// Credit a printed payout as a single atomic bundle.
pub(crate) fn gain_worker_goods(player: &mut Player, goods: &[(Good, u32)]) -> Result<(), String> {
    let mut supply = player.supply.clone();
    for &(good, amount) in goods {
        let next = supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        supply.set(good, next);
    }
    player.supply = supply;
    Ok(())
}

/// Deterministic, already-public effects on a recorded worker action.
pub fn after_worker(set: &CardSet, player: &mut Player, space: Space) -> Result<(), String> {
    for id in player.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::AfterWorkerGain {
                space: trigger,
                good,
                amount,
            } = effect
            {
                if *trigger == space {
                    safe_gain(player, *good, *amount)?;
                }
            }
            if let CardEffect::AfterWorkerGainBundle { spaces, goods } = effect {
                if spaces.contains(&space) {
                    gain_worker_goods(player, goods)?;
                }
            }
            if let CardEffect::AfterWorkerGainIfOwnsAnimal {
                space: trigger,
                animal,
                good,
                amount,
            } = effect
            {
                if *trigger == space && player.animal_count(*animal) > 0 {
                    safe_gain(player, *good, *amount)?;
                }
            }
        }
    }
    Ok(())
}

/// Every farmyard space is used: a farm cell counts as used when it carries a
/// non-`Empty` tile or a stable is built on it (a stable on an empty space is
/// occupied by the stable, so it is not unused). Shared by `E034 登記簿`'s
/// end-game bonus and `B132 地主`'s harvest-field bonus.
pub fn farmyard_all_used(player: &Player) -> bool {
    player
        .farm
        .iter()
        .all(|cell| !matches!(cell.tile, Tile::Empty) || cell.stable)
}

/// Deterministic public start-of-round rewards. Evaluates the owner's state
/// when the round begins, not when the card was originally played.
pub fn start_round_rewards(set: &CardSet, player: &mut Player) -> Result<(), String> {
    for id in player.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::StartRoundGain {
                good,
                amount,
                house,
                rooms,
            } = effect
            {
                if house.is_none_or(|h| player.house == h)
                    && rooms.is_none_or(|r| player.rooms() == usize::from(r))
                {
                    safe_gain(player, *good, *amount)?;
                }
            } else if let CardEffect::StartRoundGainIfNoMinorPlayed { good, amount } = effect {
                // E111 世捨て人, round-start half: the condition is checked
                // here because it needs card definitions.
                if no_minor_improvements_played(set, player) {
                    safe_gain(player, *good, *amount)?;
                }
            }
        }
    }
    Ok(())
}

/// Vegetables the field phase is about to yield: one per planted vegetable
/// field whose crop is still growing (each yields exactly one per harvest).
/// Read pre-harvest state, before any crops are removed. Shared by
/// C106 じゃがいも収穫者 and B132 地主 (`vegetable_taken_from_field`).
pub fn vegetable_yield(player: &Player) -> u32 {
    let farm_fields = player
        .farm
        .iter()
        .filter(|cell| {
            matches!(
                cell.tile,
                Tile::Field {
                    crop: Some(Crop::Vegetable),
                    remaining: 1..,
                }
            )
        })
        .count();
    let card_fields = player
        .card_fields
        .iter()
        .flat_map(|field| field.slots.iter().flatten())
        .filter(|planting| {
            planting.crop == crate::card_field::CardFieldCrop::Vegetable && planting.remaining > 0
        })
        .count();
    (farm_fields + card_fields) as u32
}

/// Grain fields that yield this phase, for A112 and A064. A declared
/// card field is a field; supply grain and non-grain plantings are not.
pub(crate) fn grain_fields_growing(player: &Player) -> u32 {
    declared_crop_fields_growing(player, Crop::Grain)
}

/// Count fields actually growing the given crop, bounded by each card's
/// declared field count even when it provides extra sowing slots.
pub(crate) fn declared_crop_fields_growing(player: &Player, crop: Crop) -> u32 {
    let farm_fields = player
        .farm
        .iter()
        .filter(|cell| {
            matches!(cell.tile, Tile::Field { crop: Some(grown), remaining: 1.. } if grown == crop)
        })
        .count();
    let card_fields: usize = player
        .card_fields
        .iter()
        .map(|field| {
            field
                .slots
                .iter()
                .flatten()
                .filter(|planting| planting.crop.as_crop() == Some(crop) && planting.remaining > 0)
                .count()
                .min(field.counts_as_fields())
        })
        .sum();
    (farm_fields + card_fields) as u32
}

/// A104 木材収穫者 (Wood Harvester): counts over the PUBLIC accumulation
/// map — per wood accumulation space (a space whose
/// [`Space::accumulation()`] is [`Good::Wood`]; Forest/Copse/Grove on the
/// current board) returns `(spaces holding exactly 2 wood, spaces holding
/// 3+ wood)`. The map is read read-only; nothing is consumed or mutated.
/// Non-wood accumulation spaces (clay/reed/food/stone) never count.
pub fn wood_accumulation_space_counts(
    accumulations: &std::collections::BTreeMap<Space, u32>,
) -> (u32, u32) {
    let mut exactly_two = 0;
    let mut three_or_more = 0;
    for (space, amount) in accumulations {
        if !matches!(space.accumulation(), Some((Good::Wood, _))) {
            continue;
        }
        match *amount {
            2 => exactly_two += 1,
            3.. => three_or_more += 1,
            _ => {}
        }
    }
    (exactly_two, three_or_more)
}

/// Called before taking crops from fields; livestock and field layouts still
/// represent the state at the start of the field phase.
pub(crate) fn harvest_field_count_reward(
    player: &Player,
    thresholds: &[u32],
    amounts: &[u32],
) -> u32 {
    // Effects that refer to fields, not farmyard tiles, count declared card fields too.
    let fields = player.fields();
    thresholds
        .iter()
        .zip(amounts)
        .filter_map(|(&threshold, &amount)| (fields >= threshold as usize).then_some(amount))
        .next_back()
        .unwrap_or(0)
}

/// B061 refers to fields (not only farmyard field tiles). Only virtual
/// spaces that identify as fields can satisfy its wheat/vegetable/empty trio.
pub(crate) fn has_mixed_fields(player: &Player) -> bool {
    use crate::card_field::CardFieldCrop;
    let mut grain = false;
    let mut vegetable = false;
    let mut empty = false;
    for cell in &player.farm {
        match cell.tile {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1..,
            } => grain = true,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1..,
            } => vegetable = true,
            Tile::Field { crop: None, .. } => empty = true,
            _ => {}
        }
    }
    for field in &player.card_fields {
        let field_count = field.counts_as_fields();
        if field_count == 0 {
            continue;
        }
        let mut occupied = 0;
        for crop in field
            .slots
            .iter()
            .flatten()
            .filter(|crop| crop.remaining > 0)
        {
            occupied += 1;
            grain |= crop.crop == CardFieldCrop::Grain;
            vegetable |= crop.crop == CardFieldCrop::Vegetable;
        }
        empty |= occupied < field_count;
    }
    grain && vegetable && empty
}

pub fn harvest_field_rewards(set: &CardSet, player: &mut Player) -> Result<(), String> {
    for id in player.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::HarvestFieldGain { rule, good, amount } = effect {
                let multiplier = match rule {
                    HarvestFieldRule::Animals {
                        sheep_per,
                        cattle_per,
                    } => (player.animal_count(Animal::Sheep) / *sheep_per)
                        .checked_add(player.animal_count(Animal::Cattle) / *cattle_per)
                        .ok_or("harvest animal bonus overflow")?,
                    HarvestFieldRule::MixedFields => u32::from(has_mixed_fields(player)),
                    HarvestFieldRule::VegetablesHarvested => vegetable_yield(player),
                    HarvestFieldRule::HasWheatField => u32::from(player.has_growing_wheat_field()),
                    HarvestFieldRule::FieldCountThresholds {
                        thresholds,
                        amounts,
                    } => harvest_field_count_reward(player, thresholds, amounts),
                    HarvestFieldRule::LastGrainTaken | HarvestFieldRule::LastVegetableTaken => {
                        let crop = if rule == &HarvestFieldRule::LastGrainTaken {
                            Crop::Grain
                        } else {
                            Crop::Vegetable
                        };
                        player.fields_with_last_crop(crop)
                    }
                    HarvestFieldRule::Fixed => 1,
                    // A112 大鎌使い: one step per growing grain field (the
                    // same pre-harvest count the dispatcher handler uses).
                    HarvestFieldRule::GrainFieldsGrowing => grain_fields_growing(player),
                    HarvestFieldRule::FieldsAdjacentToHouse => player
                        .farm
                        .iter()
                        .enumerate()
                        .filter(|&(cell, farm_cell)| {
                            let is_harvested_field = matches!(
                                farm_cell.tile,
                                Tile::Field {
                                    crop: Some(_),
                                    remaining: 1
                                }
                            );
                            let adjacent_to_house =
                                crate::model::neighbors(cell).iter().any(|&neighbor| {
                                    matches!(
                                        player.farm.get(neighbor).map(|c| &c.tile),
                                        Some(Tile::Room)
                                    )
                                });
                            is_harvested_field && adjacent_to_house
                        })
                        .count()
                        as u32,
                    // A104 木材収穫者: the wood-accumulation counts need the
                    // PUBLIC accumulation map, which only the dispatcher path
                    // threads (`DispatchContext::accumulations`). This legacy
                    // test helper has no accumulation context, so it must not
                    // guess one — it grants nothing here. A104 coverage goes
                    // through `dispatch_harvest_field` (production path).
                    HarvestFieldRule::WoodAccumExactlyTwo
                    | HarvestFieldRule::WoodAccumThreeOrMore => 0,
                    HarvestFieldRule::CattleThresholds => match player.animal_count(Animal::Cattle)
                    {
                        0 => 0,
                        1..=2 => 1,
                        3..=4 => 2,
                        _ => 3,
                    },
                    HarvestFieldRule::SheepThresholds => match player.animal_count(Animal::Sheep) {
                        0 => 0,
                        1..=3 => 1,
                        4..=6 => 2,
                        _ => 3,
                    },
                };
                safe_gain(
                    player,
                    *good,
                    multiplier
                        .checked_mul(*amount)
                        .ok_or("harvest bonus overflow")?,
                )?;
            } else if let CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount } = effect {
                // E111 世捨て人, harvest half: the condition is checked here
                // because it needs card definitions.
                if no_minor_improvements_played(set, player) {
                    safe_gain(player, *good, *amount)?;
                }
            } else if let CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
                threshold,
                good,
                amount,
            } = effect
            {
                // D065 麦ふるい: same pre-harvest equivalence as the dispatcher
                // handler (card_events.rs) — this legacy path also runs before
                // crops are taken, so growing grain fields (remaining >= 1)
                // equal the grain this field phase yields, one per field.
                let grain_fields = player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(
                            cell.tile,
                            Tile::Field {
                                crop: Some(Crop::Grain),
                                remaining: 1..,
                            }
                        )
                    })
                    .count() as u32;
                if grain_fields >= *threshold {
                    safe_gain(player, *good, *amount)?;
                }
            }
        }
    }
    // Harvest field_stones placed by C006 石取り作業 / Stone Clearing:
    // stones on fields are converted to stone goods at the field phase,
    // and the field_stones counter is reset. Single source of truth — also
    // called from the engine's `harvest_fields` (production path).
    harvest_field_stones(set, player)?;
    Ok(())
}

/// Apply one gain option of an `OnPlayChoiceGain` effect (C007 刈り鋏):
/// the option at `chosen` is resolved against the player's current state.
/// `None` (out of range) fails closed. This is the single resolution point
/// shared by the engine's `PlayMinorChoice` arm and tests.
pub fn apply_choice_gain(
    player: &mut Player,
    options: &[ChoiceGainOption],
    chosen: usize,
) -> Result<(), String> {
    let opt = options
        .get(chosen)
        .ok_or("choice index out of range for OnPlayChoiceGain")?;
    let amount = match opt.per_animal {
        Some(animal) => opt.amount.saturating_mul(player.animal_count(animal)),
        None => opt.amount,
    };
    safe_gain(player, opt.good, amount)
}

/// Apply an `OnPlayReturnStablesForGood` effect (E076 材木の山 / Lumber Pile):
/// return `return_count` stables (`0..=max_stables`) from the player's farmyard
/// board back to supply and gain `return_count * amount_per_stable` of `good`.
/// Fails closed if `return_count` exceeds `max_stables` or the number of stables
/// currently built on the farmyard board.
pub fn apply_return_stables_for_good(
    player: &mut Player,
    max_stables: u32,
    good: Good,
    amount_per_stable: u32,
    return_count: usize,
) -> Result<(), String> {
    if return_count > max_stables as usize {
        return Err("return_stables exceeds card maximum".into());
    }
    if return_count > player.occupied_stables() {
        return Err("not enough stables on farm to return".into());
    }
    if return_count == 0 {
        return Ok(());
    }

    let mut remaining = return_count;

    // Pass 1: unfenced stables holding no animal (zero disruption).
    for cell in &mut player.farm {
        if remaining == 0 {
            break;
        }
        if cell.stable && !matches!(cell.tile, Tile::Pasture { .. }) && cell.stable_animal.is_none()
        {
            cell.stable = false;
            cell.stable_extra = 0;
            remaining -= 1;
        }
    }

    // Pass 2: fenced-pasture stables whose removal keeps pasture capacity >= quantity.
    if remaining > 0 {
        for idx in 0..player.farm.len() {
            if remaining == 0 {
                break;
            }
            if !player.farm[idx].stable {
                continue;
            }
            let pasture_id = match player.farm[idx].tile {
                Tile::Pasture { id } => Some(id),
                _ => None,
            };
            if let Some(pid) = pasture_id {
                if let Some(pos) = player.pastures.iter().position(|p| p.id == pid) {
                    let qty = player.pastures[pos].quantity;
                    player.farm[idx].stable = false;
                    let new_cap = player.pasture_capacity(&player.pastures[pos]);
                    if qty <= new_cap {
                        player.farm[idx].stable_animal = None;
                        player.farm[idx].stable_extra = 0;
                        remaining -= 1;
                    } else {
                        player.farm[idx].stable = true;
                    }
                }
            }
        }
    }

    // Pass 3: unfenced stables holding an animal.
    if remaining > 0 {
        for cell in &mut player.farm {
            if remaining == 0 {
                break;
            }
            if cell.stable && !matches!(cell.tile, Tile::Pasture { .. }) {
                cell.stable = false;
                cell.stable_animal = None;
                cell.stable_extra = 0;
                remaining -= 1;
            }
        }
    }

    // Pass 4: any remaining fenced-pasture stables (clamp pasture quantity to new capacity).
    if remaining > 0 {
        for idx in 0..player.farm.len() {
            if remaining == 0 {
                break;
            }
            if !player.farm[idx].stable {
                continue;
            }
            let pasture_id = match player.farm[idx].tile {
                Tile::Pasture { id } => Some(id),
                _ => None,
            };
            player.farm[idx].stable = false;
            player.farm[idx].stable_animal = None;
            player.farm[idx].stable_extra = 0;
            remaining -= 1;
            if let Some(pid) = pasture_id {
                if let Some(pos) = player.pastures.iter().position(|p| p.id == pid) {
                    let new_cap = player.pasture_capacity(&player.pastures[pos]);
                    let pasture = &mut player.pastures[pos];
                    if pasture.quantity > new_cap {
                        pasture.quantity = new_cap;
                        if pasture.quantity == 0 {
                            pasture.animal = None;
                        }
                    }
                }
            }
        }
    }

    let total_gain = (return_count as u32).saturating_mul(amount_per_stable);
    safe_gain(player, good, total_gain)
}

/// Collect stones placed on the player's fields (C006 石取り作業):
/// each stone becomes 1 stone good for the owner and the per-field
/// counter is reset. Shared by the engine field phase and the legacy
/// `harvest_field_rewards` wrapper so both path families agree.
pub fn harvest_field_stones(_set: &CardSet, player: &mut Player) -> Result<(), String> {
    let stones_to_harvest: Vec<u32> = player
        .farm
        .iter()
        .map(|cell| cell.field_stones)
        .filter(|&s| s > 0)
        .collect();
    for cell in &mut player.farm {
        cell.field_stones = 0;
    }
    for stones in stones_to_harvest {
        safe_gain(player, Good::Stone, stones)?;
    }
    Ok(())
}

/// True when the player has played no minor improvements (E111 世捨て人
/// condition). Improvements handed over by other players (cards not played by
/// this player) do not appear in played_cards, so they are naturally excluded.
fn no_minor_improvements_played(set: &CardSet, player: &Player) -> bool {
    player.played_cards.iter().all(|id| {
        set.definition(id)
            .is_none_or(|card| card.kind != CardKind::MinorImprovement)
    })
}

/// Work-phase rewards that depend on a different space already being occupied.
pub fn after_worker_if_used(
    set: &CardSet,
    player: &mut Player,
    space: Space,
    used: &BTreeSet<Space>,
) -> Result<(), String> {
    for id in player.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::AfterWorkerGainIfUsed {
                space: trigger,
                required_space,
                good,
                amount,
            } = effect
            {
                if *trigger == space && used.contains(required_space) {
                    safe_gain(player, *good, *amount)?;
                }
            }
            if let CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { good, amount } = effect {
                // Same canonical classification as the dispatcher: in the card
                // game (A161's only mode) MeetingPlace is not an accumulation
                // space, so it can neither satisfy the trigger nor count as a
                // prior same-good use.
                let same_good_was_used =
                    crate::space_accum::space_accum_kind(space).is_some_and(|kind| {
                        player.work_phase_used_spaces.iter().any(|prior| {
                            *prior != space
                                && crate::space_accum::space_accum_kind(*prior) == Some(kind)
                        })
                    });
                if same_good_was_used {
                    safe_gain(player, *good, *amount)?;
                }
            }
        }
    }
    Ok(())
}

/// One-time reward on the completion of qualifying clay construction.
pub fn after_clay_construction(
    set: &CardSet,
    previous: &Player,
    current: &mut Player,
) -> Result<(), String> {
    let qualifies = (previous.house == House::Clay && current.rooms() > previous.rooms())
        || (previous.house == House::Clay && current.house == House::Stone);
    if !qualifies {
        return Ok(());
    }
    for id in current.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::AfterClayConstructionGain { good, amount } = effect {
                safe_gain(current, *good, *amount)?;
            }
        }
    }
    Ok(())
}

/// Includes ONLY cards whose effects are actually implemented. The official
/// 7+7 hands require 14 cards of each kind at two players.
/// The 14 cards of the tile-token / fence-edge-geometry / history-tracking
/// batch (board card t_5d2f85c5): A040, B030, B038, B100, B149, C016, C035,
/// C117, C132, D036, E016, E033, E036, E096.
/// Costs and printed points come from each card's spec JSON; eligibility is
/// honoured so 2-player-only pools never see a 3/4-player card.
/// Generalized player-count eligibility table (`D-9` in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`).
/// Centralizes 3+p and 4p-only card gates so new mechanism cards (e.g., A167
/// Breeding Stock Buyer) do not need ad-hoc per-call-site closures.
pub fn card_allowed_for_player_count(card_id: &str, players: usize) -> bool {
    match card_id {
        // B149/C132: 2p不可、A145: 3p+可
        // A157/A167: 4p専用
        "A157" | "A167" | "B149" => players >= 4,
        "A145" | "C132" => players >= 3,
        _ => true,
    }
}

pub fn new_mechanism_card_definitions(players: usize) -> Vec<CardDefinition> {
    fn def(
        id: &str,
        kind: CardKind,
        cost: Vec<(Good, u32)>,
        points: i32,
        effects: Vec<CardEffect>,
    ) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            id: id.to_owned(),
            kind,
            cost,
            points,
            effects,
        }
    }
    [
        ("A040", vec![CardEffect::PlaceClayOnUnusedFarmyard]),
        (
            "B030",
            vec![
                CardEffect::Passive {
                    rule: PassiveRule::PalisadePerimeterFences,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::PerimeterFenceSubstitutions,
                },
            ],
        ),
        (
            "B038",
            vec![CardEffect::Passive {
                rule: PassiveRule::FutureBuildingSite,
            }],
        ),
        (
            "B100",
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::CumulativeSpaceCards,
            }],
        ),
        ("B149", vec![CardEffect::OpenAirFarmer]),
        (
            "C016",
            vec![CardEffect::Passive {
                rule: PassiveRule::FreeFieldFencesOnce,
            }],
        ),
        (
            "C035",
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::MinusPerHandCard,
            }],
        ),
        (
            "C117",
            vec![CardEffect::Passive {
                rule: PassiveRule::OrthogonalAdjacentWood,
            }],
        ),
        (
            "C132",
            vec![
                CardEffect::Passive {
                    rule: PassiveRule::TimberShingleMaker,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::StoneHouseRoomsWithWood,
                },
            ],
        ),
        (
            "D036",
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::SheepLimitAndNeverCooked,
            }],
        ),
        (
            "E016",
            vec![CardEffect::Passive {
                rule: PassiveRule::FreeOuterEdgeFences,
            }],
        ),
        (
            "E033",
            vec![
                CardEffect::Passive {
                    rule: PassiveRule::DisableOneStablePasture,
                },
                CardEffect::AfterWorkerBonusPoints {
                    space: Some(Space::ReedBank),
                    amount: 1,
                },
            ],
        ),
        (
            "E036",
            vec![CardEffect::Passive {
                rule: PassiveRule::RequireEmptyPasture,
            }],
        ),
        ("E096", vec![CardEffect::FreePlayRoundOneLaborStart]),
    ]
    .into_iter()
    .filter(|(id, _)| card_allowed_for_player_count(id, players))
    .map(|(id, effects)| {
        let kind = if matches!(
            id,
            "A040" | "B030" | "B038" | "C016" | "C035" | "C117" | "D036" | "E016" | "E033" | "E036"
        ) {
            CardKind::MinorImprovement
        } else {
            CardKind::Occupation
        };
        let (cost, points): (Vec<(Good, u32)>, i32) = match id {
            "A040" => (vec![(Good::Wood, 1), (Good::Reed, 1)], 0),
            "B030" => (vec![(Good::Food, 1)], 0),
            "B038" => (vec![], 3),
            "C016" => (vec![(Good::Food, 2)], 0),
            "C035" => (vec![(Good::Wood, 1)], 7),
            "C117" => (vec![], 0),
            "E033" => (vec![], 1),
            "E036" => (vec![(Good::Wood, 1)], 2),
            _ => (vec![], 0),
        };
        def(id, kind, cost, points, effects)
    })
    .collect()
}

pub fn verified_basic_card_set(players: usize) -> Result<CardSet, String> {
    if players != 2 {
        return Err("built-in A/B card pool currently supports two players only".into());
    }
    let mut definitions = Vec::new();
    definitions.extend(verified_scoring_cards(players));
    definitions.extend(verified_minor_worker_cards(players));
    // Exclude expansion (E-prefixed) and D-deck cards from the A/B verified pool.
    definitions.extend(
        verified_immediate_resource_cards()
            .into_iter()
            .filter(|c| !c.id.starts_with('E') && !c.id.starts_with('D')),
    );
    definitions.extend(verified_worker_bonus_cards(players));
    // A145 綱作り is printed for 3+ players (spec eligibility "2": "no"), so
    // keep it out of the built-in two-player pool. PR #385 review finding (e).
    // A157 ボヘミアン is printed for 4 players only (spec eligibility "2"/"3":
    // "no", "4": "yes"), so it gets the same treatment.
    // C141 羊の世話人 is likewise printed for 3+ (#2161). The shared
    // registry already excludes it at 2p using the canonical ledger.
    definitions.extend(
        verified_round_and_harvest_cards()
            .into_iter()
            .filter(|c| !matches!(c.id.as_str(), "A145" | "A157" | "C141")),
    );
    definitions.extend(verified_passive_cards());
    definitions.extend(verified_simple_occupations(players));
    definitions.extend(verified_extra_simple_cards());
    // New mechanism cards: only A/B deck cards for the 2-player preset.
    definitions.extend(
        new_mechanism_card_definitions(players)
            .into_iter()
            .filter(|c| c.id.starts_with('A') || c.id.starts_with('B')),
    );
    let set = CardSet { definitions };
    set.validate(players)?;
    Ok(set)
}

/// Improvements in front of a player: base improvements plus played
/// minor-improvement cards (A117 木材調達人 condition).
pub fn improvement_count_in_front(set: &CardSet, player: &Player) -> u32 {
    let minor = player
        .played_cards
        .iter()
        .filter(|id| {
            set.definition(id)
                .is_some_and(|card| card.kind == CardKind::MinorImprovement)
        })
        .count() as u32;
    minor + player.improvements.len() as u32
}

/// Apply only player-count-dependent play gains on the static play paths
/// (policy projection and B003). Normal play resolves these through dispatch.
pub(crate) fn apply_player_count_play_gains(
    set: &CardSet,
    player: &mut Player,
    card_id: &str,
    player_count: usize,
) -> Result<(), String> {
    let card = set.definition(card_id).ok_or("unknown card")?;
    for effect in &card.effects {
        if let CardEffect::OnPlayGainIfPlayerCount {
            players,
            good,
            amount,
        } = *effect
        {
            if usize::from(players) == player_count {
                safe_gain(player, good, amount)?;
            }
        }
    }
    Ok(())
}

/// E098: normal dispatch and B003 have moved the occupation into play;
/// policy projection has not. Exclude the new occupation in either case.
pub(crate) fn first_occupation_improvement_bonus(
    set: &CardSet,
    player: &Player,
    source: &str,
) -> usize {
    let mut count = player.improvements.len();
    for id in &player.played_cards {
        let Some(card) = set.definition(id) else {
            continue;
        };
        match card.kind {
            CardKind::Occupation if id != source => return 0,
            // A traveling improvement is not owned, even during its own
            // resolution while it is provisionally in the played zone (B003).
            CardKind::MinorImprovement
                if crate::post_play_destination::effective_post_play_target(card)
                    == crate::post_play_destination::PostPlayTarget::PlayedArea =>
            {
                count += 1;
            }
            _ => {}
        }
    }
    count
}

pub(crate) fn award_first_occupation_improvement_bonus(
    set: &CardSet,
    player: &mut Player,
    source: &str,
) -> Result<(), String> {
    let amount = first_occupation_improvement_bonus(set, player, source);
    award_play_bonus(player, amount)
}

pub(crate) fn unstarted_stage_bonus(round: u8) -> usize {
    // Every stage ends at a harvest, including the current, already-started stage.
    crate::model::HARVEST_ROUNDS
        .len()
        .saturating_sub(completed_harvest_count(round) as usize + 1)
}

pub(crate) fn award_unstarted_stage_bonus(player: &mut Player, round: u8) -> Result<(), String> {
    award_play_bonus(player, unstarted_stage_bonus(round))
}

fn award_play_bonus(player: &mut Player, amount: usize) -> Result<(), String> {
    let bonus = i32::try_from(amount).map_err(|_| "bonus points overflow")?;
    player.bonus_points = player
        .bonus_points
        .checked_add(bonus)
        .ok_or("bonus points overflow")?;
    Ok(())
}

/// Extra food when a player takes Bake Bread in a round directly following a
/// harvest round. The work action is already validated and applied.
pub fn after_harvest_baking(
    set: &CardSet,
    player: &mut Player,
    round: u8,
    baked: bool,
) -> Result<(), String> {
    if !baked || round < 2 || !crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
        return Ok(());
    }
    for id in player.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::AfterHarvestBakeGain { amount } = effect {
                safe_gain(player, Good::Food, *amount)?;
            }
        }
    }
    Ok(())
}

/// Get the default immutable card registry (built once, shared via Arc).
///
/// This is the primary entry point for new code. The registry contains all
/// implemented cards with stable CardId assignments and validated definitions.
pub fn default_registry() -> Arc<CardRegistry> {
    build_default_registry().expect("default registry must build")
}

/// The shared dealing pool for a given player count.
pub fn card_pool(players: usize) -> CardPool {
    CardPool::new(&default_registry(), players)
}

/// Select the shared dealing pool, or opt out of cards entirely.
pub fn card_set_for_game(players: usize, cards_enabled: bool) -> CardSet {
    if !cards_enabled {
        return CardSet::default();
    }
    let registry = default_registry();
    card_set_from_pool(&registry, &CardPool::new(&registry, players))
}

/// Get a legacy CardSet with ALL implemented cards (for full-catalog observations).
pub fn card_set_full_catalog() -> CardSet {
    card_set_from_registry(&default_registry())
}

/// Look up a card definition by external ID from the default registry.
pub fn card_definition(external_id: &str) -> Option<CardDefinition> {
    default_registry()
        .get_by_external(external_id)
        .map(|c| c.to_card_definition())
}

/// Look up a card definition by CardId from the default registry.
pub fn card_definition_by_id(card_id: CardId) -> Option<CardDefinition> {
    default_registry()
        .get(card_id)
        .map(|c| c.to_card_definition())
}

/// Convert external ID to CardId using the default registry.
pub fn external_to_card_id(external_id: &str) -> Option<CardId> {
    default_registry().card_id(external_id)
}

/// Convert CardId to external ID using the default registry.
pub fn card_id_to_external(card_id: CardId) -> Option<String> {
    default_registry()
        .external_id(card_id)
        .map(|s| s.to_string())
}
