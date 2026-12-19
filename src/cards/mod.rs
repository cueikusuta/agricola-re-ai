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
mod counter_cards;
#[cfg(test)]
mod place_on_round_spaces_tests;
mod presets;

pub use after_worker_space::*;
pub use animal_holding::*;
pub use band_a::*;
pub use band_b::*;
pub use band_c::*;
pub use band_d::*;
pub use band_e::*;
pub use counter_cards::*;
pub use presets::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Occupation,
    MinorImprovement,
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
    /// A023 採石事業所 (Stone Company): after the owner uses Western Quarry or
    /// Eastern Quarry, grant an Improvement action that must spend at least 1 stone.
    AfterWorkerSpaceImprovementAction {
        spaces: Vec<Space>,
        must_spend_stone: bool,
    },
    /// A024 脱穀板 (Threshing Board): after the owner uses Farmland or Cultivation,
    /// grant an additional Bake Bread action.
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
    /// A152 夜学生 (Night-School Student): at each round start, if the Lessons
    /// space was used by fewer players than any other action space this round,
    /// may pay 1 food to play an occupation from hand. The condition requires
    /// checking all players' used spaces; handled in the handler.
    StartRoundPlayOccupationIfLessonsUnderused {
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
    /// A065 ペレット種子: after an unconditional sow action, gain `amount` of `good`.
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
    /// C053 三つ足やかん (Gypsy's Crock): each time the owner converts
    /// `goods` goods into food AT THE SAME TIME with a cooking improvement
    /// (`Improvement::is_cooking()`, the same bowl-icon family the C052
    /// prerequisite `HasCookingImprovement` reads), gain `amount` food per
    /// full `goods`-item group of that simultaneous batch (printed: 2 goods
    /// -> 1 food). Fired directly from the engine's cooking-conversion sites
    /// (harvest feeding, baking on a cooking improvement, market-time animal
    /// cooking, and the CookAnimal free action); the dispatcher scan stays
    /// dormant (`AfterBakeBreadGainIfAnimal` pattern) and the rule lives in
    /// `crate::c053_gypsys_crock_ops`. Appended at the enum tail so existing
    /// serde variants, saved-game bytes and `CardSet::content_hash` stay
    /// byte-identical.
    AfterCookingConversionBatchGain {
        /// Goods that must be converted simultaneously per batch (品物2つ).
        goods: u32,
        /// Food granted per qualifying batch (食料1).
        amount: u32,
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
    /// may discard 1 grain from each of `grain_count` **distinct** standing
    /// grain fields to gain `boar_count` wild boars (B165 獲物調達人 / Game
    /// Provider: 1/3/4 grain from separate fields -> 1/2/3 wild boars).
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
}
/// Atomic play-cost item in [`PlayCostExpr`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayCostAtom {
    Good { good: Good, amount: u32 },
    Animal { animal: Animal, amount: u32 },
    ReturnStable { amount: u32 },
}

/// Inclusive round band for [`PlayCostExpr::ByRound`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundCostBand {
    pub min_round: u8,
    pub max_round: u8,
    pub cost: Box<PlayCostExpr>,
}

/// Algebraic play-cost expression matching `play.cost_expr` in BGA card specs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlayCostExpr {
    Item { item: PlayCostAtom },
    AllOf { items: Vec<PlayCostExpr> },
    OneOf { options: Vec<PlayCostExpr> },
    ByRound { bands: Vec<RoundCostBand> },
}

/// Concrete flattened cost option produced by expanding [`PlayCostExpr`] for a round.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResolvedPlayCostOption {
    pub goods: std::collections::BTreeMap<Good, u32>,
    pub animals: std::collections::BTreeMap<Animal, u32>,
    pub return_stables: u32,
}

/// End-game scoring rules evaluated for ALL players (owner and opponents)
/// whenever any player has a card carrying
/// `CardEffect::AllPlayerEndGameBonus { rule }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllPlayerScoreBonusRule {
    /// E136 畜産労働者 (Animal Husbandry Worker): each player tied for the
    /// most pastures (pasture count, not capacity or area) gets `points`
    /// bonus points (E136 = 2). An all-zero tie awards `points` to all
    /// players, matching the sibling E135/D135/D136 "most" rules.
    MostPastures(i32),
}

/// The action spaces that both accumulate a building resource and hand out
/// that building resource: Forest / Copse / Grove (wood), Clay Pit / Hollow
/// (clay), Reed Bank (reed) and Western / Eastern Quarry (stone). E140
/// 荷馬車の運転手 counts the building resources a player takes from these
/// spaces, so the list is the single definition of "building resource
/// accumulation space" in the code base. The Resource Market also pays a
/// building material, but it is not an accumulation space (its payout is a
/// fixed transaction, not an accumulating pile), so it is deliberately absent.
pub fn building_resource_accumulation_spaces() -> Vec<Space> {
    vec![
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
}

/// Reward granted by [`CardEffect::AfterOccupationPlayOrderReward`] when the
/// owner plays their Nth occupation of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OccupationOrderReward {
    /// Gain `amount` of `good` into the owner's supply.
    Gain { good: Good, amount: u32 },
    /// Plow up to `amount` adjacent field(s) deterministically on the owner's
    /// farm (no-op if no legal empty cell exists, so playing the occupation
    /// is never blocked by a full farm).
    PlowField { amount: u32 },
}

/// Allowed timing window for a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeWindowKind {
    OwnTurnBeforeWork,
    OwnTurnAfterWork,
    HarvestFeeding,
    HarvestBeforeBreeding,
    RoundStartAfterSetup,
}

/// Frequency limit for a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeFrequency {
    #[default]
    Unlimited,
    OncePerTurn,
    OncePerRound,
    OncePerGame,
}

/// Undo/commit boundary classification for a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommitBoundary {
    /// Local supply/rearrangement conversion that may be rolled back before a
    /// hard commit barrier (e.g., `C139`, `D122`, `D162`).
    #[default]
    ReversibleUntilBarrier,
    /// Irreversible / shared-state mutation that immediately fixes the turn
    /// checkpoint (e.g., `B069` round-space placement, `D013` renovation,
    /// `E027` deposit/major improvement acquisition).
    HardCommitImmediate,
}

/// One exchange rate inside [`AnytimeActionKind::Exchange`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnytimeExchangeRate {
    pub cost: Vec<(Good, u32)>,
    pub gain: Vec<(Good, u32)>,
}

/// Concrete mutation kind performed by a V10 [`AnytimeSpec`] effect.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnytimeActionKind {
    /// Single- or multi-rate resource exchange (e.g., `C139`, `D122`, `D162`).
    Exchange {
        rates: Vec<AnytimeExchangeRate>,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// Irreversibly deposit a good from the player's supply onto this card's
    /// counter (`public.card_accumulations`) (e.g., `E027`).
    DepositToCard {
        good: Good,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// Spend `cost` units from this card's counter to acquire a free major
    /// improvement from the shared market (e.g., `E027`).
    SpendCardCounterForMajorImprovement { cost: u32 },
    /// Pay `cost` and place `payload` onto future round spaces selected by
    /// `targets` (e.g., `B069`).
    PlaceOnFutureRoundSpaces {
        cost: Vec<(Good, u32)>,
        payload: RoundSpacePayload,
        targets: RoundSpaceTargets,
        #[serde(default)]
        allow_batch_quantity: bool,
    },
    /// Renovate the player's house directly to Stone at any time (e.g., `D013`).
    /// Standard renovation cost is `1 Reed + 1 Stone per room` plus any
    /// `extra_cost`.
    RenovateToStone {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        extra_cost: Vec<(Good, u32)>,
    },
    /// Trade an animal kept on the farm, with explicit housing for any replacement.
    ExchangeFarmAnimal(crate::action_timing_ops::FarmAnimalExchangeRule),
    /// C018 回転鋤 (Roll-Over Plow): with at least `requires_cultivated_fields`
    /// planted fields, discard the whole crop stack of one field and plow
    /// `plow_amount` field(s). Appended at the enum tail so existing serde
    /// variants, saved-game bytes and `CardSet::content_hash` stay identical.
    ClearFieldAndPlow {
        requires_cultivated_fields: u8,
        fields_to_clear: u8,
        plow_amount: u8,
    },
}

/// V10 anytime free-action specification attached to a card via
/// [`CardEffect::Anytime`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnytimeSpec {
    pub allowed_windows: Vec<AnytimeWindowKind>,
    #[serde(default)]
    pub frequency: AnytimeFrequency,
    #[serde(default)]
    pub commit_boundary: CommitBoundary,
    #[serde(default)]
    pub triggers_downstream: bool,
    pub action: AnytimeActionKind,
}

/// When a [`CardEffect::PlowField`] effect triggers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlowFieldTrigger {
    /// Immediately when this card is played (`trigger: on_play`).
    OnPlay,
    /// After the owner uses one of `spaces` (`trigger: after_worker_space`).
    AfterWorkerSpaces { spaces: Vec<Space> },
    /// Before the owner takes an unconditional Sow action (`trigger: before_sow`,
    /// `predicate: sow_unconditional`; e.g., D017 Drill Harrow).
    BeforeUnconditionalSow,
    /// After the owner takes animals from an animal accumulation space and
    /// accommodates all of them on their farm (`trigger: after_animal_accommodation`,
    /// `predicate: all_accumulated_animals_accommodated`; e.g., A017 Reclamation Plow).
    AfterAccumulatedAnimalsAccommodated,
    /// A subsequent minor improvement from this owner's hand, including a
    /// traveling card that has already left the player's tableau.
    AfterMinorFromHand,
    /// After the owner uses one of `spaces` while `required_space` has
    /// already been used this round (B090 Cooperative Plower: Farmland
    /// while Grain Seeds is occupied). Appended at the enum tail so
    /// existing serialized variants keep their exact bytes.
    AfterWorkerSpacesIfUsed {
        spaces: Vec<Space>,
        required_space: Space,
    },
}

/// Reusable predicate for `predicate: round_in` — checks whether the current
/// round (`1..=14`) belongs to an explicit allowlist of rounds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundFilter {
    pub rounds: Vec<u8>,
}

/// Count the owner's empty (unplanted, stone-free) field tiles.
/// Fields carrying C006 stones (`field_stones > 0`) count as cultivated, not empty.
pub fn empty_field_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| {
            matches!(cell.tile, Tile::Field { crop: None, .. }) && cell.field_stones == 0
        })
        .count()
}

/// Resolve a non-cumulative `(min_threshold, amount)` table, returning the
/// `amount` of the highest threshold satisfied by `count` (or 0 if none).
pub fn resolve_threshold_tier(count: usize, tiers: &[(u8, u32)]) -> u32 {
    tiers
        .iter()
        .filter(|(min, _)| count >= usize::from(*min))
        .max_by_key(|(min, _)| *min)
        .map(|(_, amount)| *amount)
        .unwrap_or(0)
}

pub(crate) fn animal_threshold_gain(player: &Player, animal: Animal, tiers: &[(u8, u32)]) -> u32 {
    resolve_threshold_tier(player.animal_count(animal) as usize, tiers)
}

impl RoundFilter {
    pub fn new(rounds: Vec<u8>) -> Self {
        Self { rounds }
    }

    pub fn range(from: u8, to: u8) -> Self {
        Self {
            rounds: (from..=to).collect(),
        }
    }

    pub fn matches(&self, round: u8) -> bool {
        self.rounds.contains(&round)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.rounds.is_empty() {
            return Err("round_in filter must not be empty".to_owned());
        }
        for &r in &self.rounds {
            if !(1..=14).contains(&r) {
                return Err(format!("round_in value {r} out of valid range 1..=14"));
            }
        }
        Ok(())
    }
}

/// Which upcoming round spaces an [`CardEffect::OnPlayPlaceOnRoundSpaces`]
/// targets, as offsets from the round the card is played in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundSpaceTargets {
    /// Explicit offsets (A019 手押し鋤: current round + 5; B020 鎖状農具:
    /// +7/+8/+9; A044 池の小屋 / B045 イチゴ花壇 / D043 ウサギ小屋: +1..+N).
    Offsets(Vec<u8>),
    /// A047 格子垣: one offset per fence the owner has already built at play
    /// time (1..=fence count) — the printed count is read from
    /// `Player::fences` when the card is played, not per round.
    PerFenceBuilt,
    /// One or more explicitly numbered future rounds.
    Absolute(Vec<u8>),
    /// The current round plus the owner's wood, clay, reed and stone in stock.
    ConstructionMaterialsInStock,
    /// The player may choose a subset of these positive offsets.
    ChooseOffsets { offsets: Vec<u8>, min: u8, max: u8 },
    /// The player chooses a consecutive prefix of future rounds.
    ChooseConsecutive { min: u8, max: u8 },
    /// The player chooses future odd-numbered rounds.
    ChooseFutureOdd { min: u8, max: u8 },
    /// The first `count` odd-numbered rounds after the current round.
    NextOdd { count: u8 },
    /// All remaining unplayed future rounds (`current + 1..=14`), e.g.
    /// D047 教会墓地 / D057 卸売市場.
    Remaining,
    /// All remaining unplayed even rounds (`r > current && r <= 14 && r % 2 == 0`),
    /// e.g. E041 泥水 / E045 折りたたみはしご.
    RemainingEven,
    /// All remaining unplayed odd rounds (`r > current && r <= 14 && r % 2 == 1`),
    /// e.g. E044 飼料ビート.
    RemainingOdd,
    /// Up to `multiplier` next round spaces per currently planted (sown or
    /// stone-planted) field on the owner's farm, e.g. C047 園芸用熊手 (`multiplier = 3`).
    PerPlantedField { multiplier: u8 },
    /// Next `rounds` round spaces selected from `(min_stables, rounds)`
    /// thresholds based on the owner's built stables at play time, e.g.
    /// E043 納屋の猫 (`[(1, 2), (2, 3), (3, 4), (4, 5)]`).
    ByStableCountThresholds { thresholds: Vec<(u8, u8)> },
    /// Explicitly numbered future rounds, placed only when played on or before
    /// `max_play_round` (e.g. E104 スパイス商人: played by round 4 -> round 11;
    /// played in round 5+ -> nothing placed).
    AbsoluteIfPlayedBy { max_play_round: u8, rounds: Vec<u8> },
}

impl RoundSpaceTargets {
    /// Resolve target positions once, at placement time. Invalid positions are
    /// retained as `None` so a parallel payload list cannot shift to a
    /// different round when an earlier target is outside the game.
    pub fn resolve(&self, current: u8, player: &crate::model::Player) -> Vec<Option<u8>> {
        let future =
            |round: u32| (round > u32::from(current) && round <= 14).then_some(round as u8);
        match self {
            Self::Offsets(offsets) => offsets
                .iter()
                .map(|offset| future(u32::from(current) + u32::from(*offset)))
                .collect(),
            Self::PerFenceBuilt => (1..=player.fences.len().min(14))
                .map(|offset| future(u32::from(current) + offset as u32))
                .collect(),
            Self::Absolute(rounds) => rounds
                .iter()
                .map(|round| future(u32::from(*round)))
                .collect(),
            Self::ConstructionMaterialsInStock => {
                let supply = &player.supply;
                let count = u64::from(supply.wood)
                    + u64::from(supply.clay)
                    + u64::from(supply.reed)
                    + u64::from(supply.stone);
                let target = u64::from(current) + count;
                vec![if target > u64::from(current) && target <= 14 {
                    Some(target as u8)
                } else {
                    None
                }]
            }
            Self::NextOdd { count } => ((u16::from(current) + 1)..=14)
                .filter(|round| round % 2 == 1)
                .take(usize::from(*count))
                .map(|round| Some(round as u8))
                .collect(),
            Self::Remaining => ((u16::from(current) + 1)..=14)
                .map(|round| Some(round as u8))
                .collect(),
            Self::RemainingEven => ((u16::from(current) + 1)..=14)
                .filter(|round| round % 2 == 0)
                .map(|round| Some(round as u8))
                .collect(),
            Self::RemainingOdd => ((u16::from(current) + 1)..=14)
                .filter(|round| round % 2 == 1)
                .map(|round| Some(round as u8))
                .collect(),
            Self::PerPlantedField { multiplier } => {
                let planted = player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(cell.tile, Tile::Field { crop: Some(_), .. })
                            || cell.field_stones > 0
                    })
                    .count();
                let count = planted.saturating_mul(usize::from(*multiplier)).min(14);
                (1..=count)
                    .map(|offset| future(u32::from(current) + offset as u32))
                    .collect()
            }
            Self::ByStableCountThresholds { thresholds } => {
                let stables = player.occupied_stables();
                let count = thresholds
                    .iter()
                    .filter(|(min_stables, _)| stables >= usize::from(*min_stables))
                    .map(|(_, rounds)| usize::from(*rounds))
                    .max()
                    .unwrap_or(0)
                    .min(14);
                (1..=count)
                    .map(|offset| future(u32::from(current) + offset as u32))
                    .collect()
            }
            Self::AbsoluteIfPlayedBy {
                max_play_round,
                rounds,
            } => {
                if current <= *max_play_round {
                    rounds
                        .iter()
                        .map(|round| future(u32::from(*round)))
                        .collect()
                } else {
                    vec![]
                }
            }
            // These must first be resolved by the play detail supplied by the
            // owner. The dispatcher rejects unresolved choices.
            Self::ChooseOffsets { .. }
            | Self::ChooseConsecutive { .. }
            | Self::ChooseFutureOdd { .. } => vec![],
        }
    }

    /// Validate a player's explicit play-time selection of absolute rounds.
    pub fn validate_selection(&self, current: u8, rounds: &[u8]) -> Result<(), String> {
        let (min, max) = match self {
            Self::ChooseOffsets { min, max, .. }
            | Self::ChooseConsecutive { min, max }
            | Self::ChooseFutureOdd { min, max } => (*min as usize, *max as usize),
            _ => return Err("card does not ask for round-space selection".into()),
        };
        if min > max
            || rounds.len() < min
            || rounds.len() > max
            || rounds.iter().any(|r| *r <= current || *r > 14)
            || rounds.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err("invalid round-space selection".into());
        }
        let valid = match self {
            Self::ChooseOffsets { offsets, .. } => {
                rounds.iter().all(|r| offsets.contains(&(r - current)))
            }
            Self::ChooseConsecutive { .. } => rounds
                .iter()
                .enumerate()
                .all(|(i, r)| u16::from(*r) == u16::from(current) + i as u16 + 1),
            Self::ChooseFutureOdd { .. } => rounds.iter().all(|r| r % 2 == 1),
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err("rounds are outside the card's permitted selection".into())
        }
    }
}

/// One printed purchase offer of B070 新規購入 (New Purchase): pay
/// `cost_food` food from the owner's stock to gain `gain_amount` of
/// `gain_good`, at most once per harvest round (`max_per_type: 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRoundPurchaseOffer {
    pub cost_food: u32,
    pub gain_good: Good,
    pub gain_amount: u32,
}

/// One printed exchange option of C103 青果商 (Green Grocer).
///
/// The animal half of the printed card is carried here too (cattle<->vegetable
/// 1:1, 2 sheep<->1 vegetable, both directions) so the definition describes
/// the printed card, but the round-start dispatch cannot carry the animal
/// placement plan those exchanges need: the handler only resolves options
/// whose goods are involved and skips an animal option (a recorded
/// limitation rather than a guessed placement).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRoundExchangeOption {
    /// Goods the owner pays from their own supply.
    pub give: Vec<(Good, u32)>,
    /// Animals the owner pays from their own farm.
    pub give_animals: Vec<(Animal, u32)>,
    /// Goods the owner receives.
    pub receive: Vec<(Good, u32)>,
    /// Animals the owner receives (needs a placement plan the round-start
    /// channel cannot carry).
    pub receive_animals: Vec<(Animal, u32)>,
}

/// Resource type for on-play exchange effects. Can represent goods, animals, or points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeResource {
    Good(Good),
    Animal(Animal),
    Points,
}

/// One printed option of a harvest-feeding owner-chosen exchange.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct FeedingExchangeOption {
    /// Goods paid from the owner's supply.
    pub give: Vec<(Good, u32)>,
    /// Take 1 grain from a standing grain field instead of from supply.
    pub take_field_grain: bool,
    /// Food granted.
    pub receive_food: u32,
    /// Bonus points granted.
    pub receive_points: i32,
    /// One animal of a type the owner already owns.
    pub receive_animal: bool,
}

impl CardEffect {
    /// Stable public name for this implemented effect category. Used to build
    /// the neutral draft-AI catalog (#104). It describes only effects the
    /// engine actually implements, never a guessed printed effect.
    pub fn public_tag(&self) -> &'static str {
        match self {
            #[cfg(test)]
            CardEffect::PendingProbe { .. } => "pending_probe",
            CardEffect::OnPlayGain { .. } => "on_play_gain",
            CardEffect::OnPlayGainAmountEqualRound { .. } => "on_play_gain_amount_equal_round",
            CardEffect::OnPlayGainEachOtherPlayer { .. } => "on_play_gain_each_other_player",
            CardEffect::AfterWorkerGain { .. } => "after_worker_gain",
            CardEffect::AfterWorkerGainBundle { .. } => "after_worker_gain_bundle",
            CardEffect::EndGameBonus { .. } => "end_game_bonus",
            CardEffect::Prerequisite { .. } => "prerequisite",
            CardEffect::PlayCost { .. } => "play_cost",
            CardEffect::AdditionalPlayCostInRounds { .. } => "additional_play_cost_in_rounds",
            CardEffect::PlayCostPerFamilyMember { .. } => "play_cost_per_family_member",
            CardEffect::OnPlayPlowUpTo { .. } => "on_play_plow_up_to",
            CardEffect::OnPlayGainPerStored { .. } => "on_play_gain_per_stored",
            CardEffect::OnPlayGainIfHouse { .. } => "on_play_gain_if_house",
            CardEffect::StartRoundGain { .. } => "start_round_gain",
            CardEffect::HarvestFieldGain { .. } => "harvest_field_gain",
            CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
                "harvest_field_points_if_farmyard_full"
            }
            CardEffect::AfterWorkerGainIfUsed { .. } => "after_worker_gain_if_used",
            CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. } => {
                "after_worker_gain_if_same_good_accumulation_used"
            }
            CardEffect::HarvestBreedingOptionalBuy { .. } => "harvest_breeding_optional_buy",
            CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => {
                "after_worker_optional_buy_building_resource"
            }
            CardEffect::AfterWorkerGainPerNewAnimal { .. } => "after_worker_gain_per_new_animal",
            CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. } => {
                "after_worker_space_if_other_space_accumulation_gain"
            }
            CardEffect::Passive { .. } => "passive",
            CardEffect::AfterClayConstructionGain { .. } => "after_clay_construction_gain",
            CardEffect::AfterRoomBuildGain { .. } => "after_room_build_gain",
            CardEffect::StockProtectorFencing { .. } => "stock_protector_fencing",
            CardEffect::AfterRoomBuildPerRoomFoodPoints { .. } => {
                "after_room_build_per_room_food_points"
            }
            CardEffect::AfterRenovationInRounds { .. } => "after_renovation_in_rounds",
            CardEffect::OnPlayGainInRounds { .. } => "on_play_gain_in_rounds",
            CardEffect::StartRoundGainInRounds { .. } => "start_round_gain_in_rounds",
            CardEffect::AfterWorkerGainInRounds { .. } => "after_worker_gain_in_rounds",
            CardEffect::AfterHarvestBakeGain { .. } => "after_harvest_bake_gain",
            CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => {
                "start_round_gain_if_food_at_least_round"
            }
            CardEffect::AfterOccupationGainPerFoodCost { .. } => {
                "after_occupation_gain_per_food_cost"
            }
            CardEffect::AfterOccupationGain { .. } => "after_occupation_gain",
            CardEffect::AfterOccupationBuildStableAtCounts { .. } => {
                "after_occupation_build_stable_at_counts"
            }
            CardEffect::StartRoundGainIfNoMinorPlayed { .. } => {
                "start_round_gain_if_no_minor_played"
            }
            CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => {
                "harvest_field_gain_if_no_minor_played"
            }
            CardEffect::OnPlayGainPerImprovementPlayed { .. } => {
                "on_play_gain_per_improvement_played"
            }
            CardEffect::OnPlayGainPerCount { .. } => "on_play_gain_per_count",
            CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => {
                "on_play_gain_if_harvests_equal_occupations"
            }
            CardEffect::AfterAnyWorkerGain { .. } => "after_any_worker_gain",
            CardEffect::AfterAnyWorkerPigMarketGain { .. } => "after_any_worker_pig_market_gain",
            CardEffect::OnPlayChoiceGain { .. } => "on_play_choice_gain",
            CardEffect::OnPlayRebuildPasturesWithFreeFences { .. } => {
                "on_play_rebuild_pastures_with_free_fences"
            }
            CardEffect::OnPlayAddGoodToSingleRemainingFields => {
                "on_play_add_good_to_single_remaining_fields"
            }
            CardEffect::OnPlayPlowZigzagField => "on_play_plow_zigzag_field",
            CardEffect::OnPlayReturnWorkerFromSpace { .. } => "on_play_return_worker_from_space",
            CardEffect::OnPlayDiscardGrainFieldForWood { .. } => {
                "on_play_discard_grain_field_for_wood"
            }
            CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. } => {
                "on_play_take_distinct_building_resources_from_accumulations"
            }
            CardEffect::OnPlayAddStoneToEmptyFields { .. } => "on_play_add_stone_to_empty_fields",
            CardEffect::PostPlayPassLeft => "post_play_pass_left",
            CardEffect::OnPlayPayAlternativeCost { .. } => "on_play_pay_alternative_cost",
            CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople => {
                "on_play_gain_wood_per_room_plus_extra_if_rooms_exceed_people"
            }
            CardEffect::OnPlayExchangeAnimal { .. } => "on_play_exchange_animal",
            CardEffect::OnPlayGainWoodPerAccumulationSpace => {
                "on_play_gain_wood_per_accumulation_space"
            }
            CardEffect::OnPlayBuyAnimalWithFood { .. } => "on_play_buy_animal_with_food",
            CardEffect::OnPlayExchangeUpTo { .. } => "on_play_exchange_up_to",
            CardEffect::OnPlaySowCrop { .. } => "on_play_sow_crop",
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => {
                "on_play_barter_building_resources_for_animals"
            }
            CardEffect::AfterHarvestGain { .. } => "after_harvest_gain",
            CardEffect::AfterHarvestGainIfAtLeast { .. } => "after_harvest_gain_if_at_least",
            CardEffect::AfterHarvestOptionalExchange { .. } => "after_harvest_optional_exchange",
            CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
                "after_harvest_choose_gain_if_at_least"
            }
            CardEffect::HarvestFieldOptionalExchange { .. } => "harvest_field_optional_exchange",
            CardEffect::HarvestFeedingGain { .. } => "harvest_feeding_gain",
            CardEffect::HarvestFeedingGainIfHouse { .. } => "harvest_feeding_gain_if_house",
            CardEffect::HarvestFeedingOptionalExchange { .. } => {
                "harvest_feeding_optional_exchange"
            }
            CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { .. } => {
                "breeding_phase_start_gain_animal_if_unfenced_empty_stable"
            }

            CardEffect::OnPlayGainAnimal { .. } => "on_play_gain_animal",
            CardEffect::AnimalHolding { .. } => "animal_holding",
            CardEffect::OnPlayGainChoice { .. } => "on_play_gain_choice",
            CardEffect::OnPlayGainEachWithAtLeast { .. } => "on_play_gain_each_with_at_least",
            CardEffect::OnPlayGainPerMatchingImprovement { .. } => {
                "on_play_gain_per_matching_improvement"
            }
            CardEffect::AfterWorkerGainAnimal { .. } => "after_worker_gain_animal",
            CardEffect::AfterWorkerSpendPlowField { .. } => "after_worker_spend_plow_field",
            CardEffect::AfterWorkerSpendAnimalExchange { .. } => {
                "after_worker_spend_animal_exchange"
            }
            CardEffect::AfterWorkerScheduleFood { .. } => "after_worker_schedule_food",
            CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. } => {
                "after_worker_optional_buy_specific_animal"
            }
            CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. } => {
                "after_worker_optional_buy_animal_from_table"
            }
            CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. } => {
                "after_worker_optional_pay_good_gain_animal"
            }
            CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
                "after_animal_market_optional_buy_same_animal"
            }
            CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
                "after_build_room_optional_family_growth"
            }
            CardEffect::AfterWorkerGainPerAnimal { .. } => "after_worker_gain_per_animal",
            CardEffect::AfterWorkerPayToScheduleFood { .. } => "after_worker_pay_to_schedule_food",
            CardEffect::AfterWorkerOptionalExchange { .. } => "after_worker_optional_exchange",
            CardEffect::AfterAnyWorkerOthersGain { .. } => "after_any_worker_others_gain",
            CardEffect::AfterOwnFamilyGrowthGain { .. } => "after_own_family_growth_gain",
            CardEffect::AfterOtherPlayerFifthPersonGain { .. } => {
                "after_other_player_fifth_person_gain"
            }
            CardEffect::AfterOtherPlayerWorkerGain { .. } => "after_other_player_worker_gain",
            CardEffect::AfterAnyWorkerWoodlandPairGain { .. } => {
                "after_any_worker_woodland_pair_gain"
            }
            CardEffect::HarvestStartGainIfFields { .. } => "harvest_start_gain_if_fields",
            CardEffect::HarvestStartGain { .. } => "harvest_start_gain",
            CardEffect::AfterWorkerSpaceBuildStable { .. } => "after_worker_space_build_stable",
            CardEffect::AfterWorkerSpacePlowFields { .. } => "after_worker_space_plow_fields",
            CardEffect::AfterWorkerSpaceFamilyGrowth { .. } => "after_worker_space_family_growth",
            CardEffect::AfterWorkerSpaceImprovementAction { .. } => {
                "after_worker_space_improvement_action"
            }
            CardEffect::AfterWorkerSpaceBakeBread { .. } => "after_worker_space_bake_bread",
            CardEffect::OnPlayBuildPasture { .. } => "on_play_build_pasture",
            CardEffect::OnPlayDrawPlayOrPassOccupation { .. } => {
                "on_play_draw_play_or_pass_occupation"
            }
            CardEffect::OnPlayGainByHandOccupationCount { .. } => {
                "on_play_gain_by_hand_occupation_count"
            }
            CardEffect::OnPlayExchangeGain { .. } => "on_play_exchange_gain",
            CardEffect::OnPlayExchange { .. } => "on_play_exchange",
            CardEffect::OnPlayGainOrExchangeAnimal { .. } => "on_play_gain_or_exchange_animal",
            CardEffect::AfterImprovementPlayedGain { .. } => "after_improvement_played_gain",
            CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => {
                "after_worker_optional_family_growth_for_penalty"
            }
            CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => {
                "on_any_player_building_resource_converter_played"
            }
            CardEffect::AfterPlacementGainIfImprovementsEqualOccupations { .. } => {
                "after_placement_gain_if_improvements_equal_occupations"
            }
            CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
                "harvest_field_gain_if_grain_harvested_at_least"
            }
            CardEffect::StartRoundPlowFieldIfHouse { .. } => "start_round_plow_field_if_house",
            CardEffect::StartRoundCopyUnusedRoundSpace { .. } => {
                "start_round_copy_unused_round_space"
            }
            CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. } => {
                "start_round_play_occupation_if_lessons_underused"
            }
            CardEffect::StartRoundPlayCardIfStoneHouse { .. } => {
                "start_round_play_card_if_stone_house"
            }
            CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => {
                "start_round_gain_if_goods_on_round_spaces"
            }
            CardEffect::StartRoundExchangeForFoodAndPoints { .. } => {
                "start_round_exchange_for_food_and_points"
            }
            CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => {
                "start_round_place_food_on_next_round_spaces"
            }
            CardEffect::StartRoundGainIfFamilyAndRooms { .. } => {
                "start_round_gain_if_family_and_rooms"
            }
            CardEffect::StartRoundGainIfLessonsOccupants { .. } => {
                "start_round_gain_if_lessons_occupants"
            }
            CardEffect::StartRoundGainIfAccumulationGrew { .. } => {
                "start_round_gain_if_accumulation_grew"
            }
            CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
                "start_round_gain_if_no_harvest_and_animals"
            }
            CardEffect::OnPlayGainIfRoomCount { .. } => "on_play_gain_if_room_count",
            CardEffect::OnPlayGainByEmptyFields { .. } => "on_play_gain_by_empty_fields",
            CardEffect::OnPlayGainByAnimalTiers { .. } => "on_play_gain_by_animal_tiers",
            CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => {
                "after_worker_gain_other_accumulation_food"
            }
            CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                "after_worker_optional_take_other_accumulation"
            }
            CardEffect::AfterWorkerOptionalBundleGain { .. } => "after_worker_optional_bundle_gain",
            CardEffect::OnPlayPlowField { .. } => "on_play_plow_field",
            CardEffect::OnPlayBuildStable { .. } => "on_play_build_stable",
            CardEffect::OnPlayBuildFireplace => "on_play_build_fireplace",
            CardEffect::OnPlaySiteManagerPurchase => "on_play_site_manager_purchase",
            CardEffect::OnPlayFurrows => "on_play_furrows",
            CardEffect::OnPlayCarriageTrip => "on_play_carriage_trip",
            CardEffect::OnPlayRenovate { .. } => "on_play_renovate",
            CardEffect::AfterWorkerGainIfOwnsAnimal { .. } => "after_worker_gain_if_owns_animal",
            CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
                "after_any_worker_gain_by_count_if_not_actor"
            }
            CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => {
                "after_worker_gain_if_fences_at_least_round"
            }
            CardEffect::StartRoundGainIfAccumulationAtLeast { .. } => {
                "start_round_gain_if_accumulation_at_least"
            }
            CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => {
                "after_worker_gain_if_animal_accumulation_at_least"
            }
            CardEffect::AfterRenovationGain { .. } => "after_renovation_gain",
            CardEffect::AfterRenovationBuildStable { .. } => "after_renovation_build_stable",
            CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => {
                "after_renovation_gain_food_and_points_if_round_in_range"
            }
            CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => {
                "after_animal_acquisition_bonus_points"
            }
            CardEffect::BeforeBakeGainPerAccumulationWorker { .. } => {
                "before_bake_gain_per_accumulation_worker"
            }
            CardEffect::BeforeBakeOptionalExchange { .. } => "before_bake_optional_exchange",
            CardEffect::AfterSowGain { .. } => "after_sow_gain",
            CardEffect::AfterSowGainPerDistinctCrop { .. } => "after_sow_gain_per_distinct_crop",
            CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => {
                "after_sow_gain_per_distinct_crop_including_grants"
            }
            CardEffect::PlaceClayOnUnusedFarmyard => "place_clay_on_unused_farmyard",
            CardEffect::FreePlayRoundOneLaborStart => "free_play_round_one_labor_start",
            CardEffect::AfterWorkerBonusPoints { .. } => "after_worker_bonus_points",
            CardEffect::OpenAirFarmer => "open_air_farmer",
            CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => {
                "on_play_gain_by_major_improvements_thresholds"
            }
            CardEffect::OnPlayGainIfRound { .. } => "on_play_gain_if_round",
            CardEffect::OnPlayGainIfPlayerCount { .. } => "on_play_gain_if_player_count",
            CardEffect::AfterAnyWoodRoomBuildGain { .. } => "after_any_wood_room_build_gain",
            CardEffect::AfterOtherPlayerRenovationGain { .. } => {
                "after_other_player_renovation_gain"
            }
            CardEffect::AfterHarvestGainPointsIfHouse { .. } => {
                "after_harvest_gain_points_if_house"
            }
            CardEffect::OnPlayGainIfRemainingRounds { .. } => "on_play_gain_if_remaining_rounds",
            // B-band ch01 remaining effects (B054/B117/B160)
            CardEffect::AfterSowGainPerStable { .. } => "after_sow_gain_per_stable",
            CardEffect::AfterSowGainIfSownAtLeast { .. } => "after_sow_gain_if_sown_at_least",
            CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => {
                "after_sow_extra_crop_on_pasture_adjacent"
            }
            CardEffect::AfterSowGainIfVegetableSown { .. } => "after_sow_gain_if_vegetable_sown",
            CardEffect::AfterSowGainWithRoundAlternative { .. } => {
                "after_sow_gain_with_round_alternative"
            }
            CardEffect::AfterWorkerOrdinalAccumulationGain { .. } => {
                "after_worker_ordinal_accumulation_gain"
            }
            CardEffect::AfterWorkerAccumulationCountGain { .. } => {
                "after_worker_accumulation_count_gain"
            }
            CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. } => {
                "after_worker_unused_accumulation_at_least_gain"
            }
            CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. } => {
                "after_worker_animal_market_adjacent_gain"
            }
            CardEffect::AfterWorkerGainByOtherAccumulation { .. } => {
                "after_worker_gain_by_other_accumulation"
            }
            CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. } => {
                "after_worker_gain_animal_if_home_empty"
            }
            CardEffect::AfterWorkerGainIfStockAtMost { .. } => "after_worker_gain_if_stock_at_most",
            CardEffect::AfterWorkerGainPerMarketAnimal { .. } => {
                "after_worker_gain_per_market_animal"
            }
            CardEffect::AfterWorkerGainPerBakingImprovement { .. } => {
                "after_worker_gain_per_baking_improvement"
            }
            CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. } => {
                "after_work_phase_gain_if_resource_greater_than"
            }
            CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. } => {
                "end_of_work_phase_gain_if_owner_used_spaces"
            }
            CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => {
                "end_of_work_phase_gain_if_spaces_occupied"
            }
            CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => "round_end_gain_if_board_wood_empty",
            // Round-space placement chapter (A019/A044/A047/B020/B045/D043)
            CardEffect::OnPlayPlaceOnRoundSpaces { .. } => "on_play_place_on_round_spaces",
            CardEffect::OnPlayScheduleNonWoodHouse { .. } => "on_play_schedule_non_wood_house",
            CardEffect::OnPlayPlaceAlternatingPayloads { .. } => {
                "on_play_place_alternating_payloads"
            }
            CardEffect::StartRoundCollectOwnRoundSpace => "start_round_collect_own_round_space",
            CardEffect::AfterWorkerSpaceBuildRooms { .. } => "after_worker_space_build_rooms",
            CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => {
                "before_worker_gain_if_accumulated_wood"
            }
            CardEffect::BeforeWorkerGainIfRevealedInRounds { .. } => {
                "before_worker_gain_if_revealed_in_rounds"
            }
            CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. } => {
                "after_worker_gain_if_pre_harvest_revealed_card"
            }
            CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. } => {
                "before_worker_gain_if_most_recent_round_card"
            }
            CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. } => {
                "before_worker_choice_and_gain_if_most_recent_round_card"
            }
            CardEffect::AfterWorkerGainIfRevealedInRounds { .. } => {
                "after_worker_gain_if_revealed_in_rounds"
            }
            CardEffect::AfterWorkerRoundGatedGain { .. } => "after_worker_round_gated_gain",
            CardEffect::AfterClaySpacePlaceClayToPlow => "after_clay_space_place_clay_to_plow",
            CardEffect::AfterReedBankExchangeReedForVegetable => {
                "after_reed_bank_exchange_reed_for_vegetable"
            }
            CardEffect::BeforeFinalHarvestCollectAllBoardGoods => {
                "before_final_harvest_collect_all_board_goods"
            }
            CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => {
                "after_grain_utilization_place_food_for_bonus_point"
            }
            CardEffect::OnPlayFirstOccupationImprovementBonus => {
                "on_play_first_occupation_improvement_bonus"
            }
            CardEffect::OnPlayUnstartedStageBonus => "on_play_unstarted_stage_bonus",
            CardEffect::OnPlayPayAnimal { .. } => "on_play_pay_animal",
            CardEffect::OnPlayGainPerCompletedRoundDiv { .. } => {
                "on_play_gain_per_completed_round_div"
            }
            CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. } => {
                "on_play_double_chosen_supply_if_round_at_most"
            }
            CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => {
                "on_play_gain_per_other_occupation_if_first_own"
            }
            CardEffect::AfterWorkerChoiceGain { .. } => "after_worker_choice_gain",
            CardEffect::StartRoundBuyCropsIfHarvestRound { .. } => {
                "start_round_buy_crops_if_harvest_round"
            }
            CardEffect::StartRoundGainIfStoneStock { .. } => "start_round_gain_if_stone_stock",
            CardEffect::StartRoundGainIfStoneSpaceRevealed { .. } => {
                "start_round_gain_if_stone_space_revealed"
            }
            CardEffect::StartRoundGainIfReedBedReceivedReed { .. } => {
                "start_round_gain_if_reed_bed_received_reed"
            }
            CardEffect::StartRoundBuildStableIfStoneHouse { .. } => {
                "start_round_build_stable_if_stone_house"
            }
            CardEffect::StartRoundChooseExchange { .. } => "start_round_choose_exchange",
            CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
                "start_round_buy_good_for_family_food"
            }
            CardEffect::WorkPhaseStartOptionalExchange { .. } => {
                "work_phase_start_optional_exchange"
            }
            CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
                "before_bake_bread_optional_exchange"
            }
            CardEffect::AfterBakeBreadOptionalExchange { .. } => {
                "after_bake_bread_optional_exchange"
            }
            CardEffect::AfterBakeBreadGainIfAnimal { .. } => "after_bake_bread_gain_if_animal",
            CardEffect::WorkPhaseStartGain { .. } => "work_phase_start_gain",
            CardEffect::WorkPhaseStartGainPointsIfResources { .. } => {
                "work_phase_start_gain_points_if_resources"
            }
            CardEffect::AfterRenovationPlaceOnRoundSpaces { .. } => {
                "after_renovation_place_on_round_spaces"
            }
            CardEffect::SpecialBreed { .. } => "special_breed",
            CardEffect::NonHarvestRoundEndChooseExchange { .. } => {
                "non_harvest_round_end_choose_exchange"
            }
            CardEffect::NonHarvestRoundEndBakeBread => "non_harvest_round_end_bake_bread",
            CardEffect::NonHarvestRoundEndFoodDebt => "non_harvest_round_end_food_debt",
            CardEffect::AfterFireplaceUpgradeGain { .. } => "after_fireplace_upgrade_gain",
            CardEffect::OnPlayPlaceOnCard { .. } => "on_play_place_on_card",
            CardEffect::AfterWorkerPlaceOnCard { .. } => "after_worker_place_on_card",
            CardEffect::AfterWorkerGainFromCard { .. } => "after_worker_gain_from_card",
            CardEffect::AfterRenovationRestockCard { .. } => "after_renovation_restock_card",
            CardEffect::CardEmptyTrigger { .. } => "card_empty_trigger",
            CardEffect::CardThresholdTrigger { .. } => "card_threshold_trigger",
            CardEffect::EndGameScoreFromCard { .. } => "end_game_score_from_card",
            CardEffect::OnPlayOccupationGainAllFromCard { .. } => {
                "on_play_occupation_gain_all_from_card"
            }
            CardEffect::StartRoundGainFromCard { .. } => "start_round_gain_from_card",
            CardEffect::FeedingPhaseGainFromCard { .. } => "feeding_phase_gain_from_card",
            CardEffect::FeedingPhaseGainPerCardCounter { .. } => {
                "feeding_phase_gain_per_card_counter"
            }
            CardEffect::AfterHarvestPlaceOnCard { .. } => "after_harvest_place_on_card",
            CardEffect::OnPlayPlaceFieldTilesOnCard { .. } => "on_play_place_field_tiles_on_card",
            CardEffect::AfterWorkerPlowExtraFromCard { .. } => "after_worker_plow_extra_from_card",
            CardEffect::OnPlayPlaceFencesOnCard { .. } => "on_play_place_fences_on_card",
            CardEffect::BuildFenceFreeFromCard { .. } => "build_fence_free_from_card",
            CardEffect::StartRoundCardChoice { .. } => "start_round_card_choice",
            CardEffect::AfterCardPlayGainFromCard { .. } => "after_card_play_gain_from_card",
            CardEffect::AfterMajorImprovementPlaceOnCard { .. } => {
                "after_major_improvement_place_on_card"
            }
            CardEffect::AfterAnyWorkerPlaceOnCard { .. } => "after_any_worker_place_on_card",
            CardEffect::MajorImprovementFreeFromCard { .. } => "major_improvement_free_from_card",
            CardEffect::AfterRoomBuildPlaceOnCard { .. } => "after_room_build_place_on_card",
            CardEffect::BeforeCookingImprovementMoveFromCard { .. } => {
                "before_cooking_improvement_move_from_card"
            }
            CardEffect::AfterImprovementGainAnimalIfMajor { .. } => {
                "after_improvement_gain_animal_if_major"
            }
            CardEffect::AfterCookingConversionBatchGain { .. } => {
                "after_cooking_conversion_batch_gain"
            }
            CardEffect::AfterAnyImprovementPlaceOnCard { .. } => {
                "after_any_improvement_place_on_card"
            }
            CardEffect::GrowFamilyNoRoom => "grow_family_no_room",
            CardEffect::MoveAllCardCounterToSupply { .. } => "move_all_card_counter_to_supply",
            CardEffect::ExchangeCardCounterForBoarOnCard { .. } => {
                "exchange_card_counter_for_boar_on_card"
            }
            CardEffect::PlowField { .. } => "plow_field",
            CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => {
                "before_harvest_discard_field_grain_for_boars"
            }
            CardEffect::HarvestStartBasketCarrierPurchase { .. } => {
                "harvest_start_basket_carrier_purchase"
            }
            CardEffect::CardStackLoad { .. } => "card_stack_load",
            CardEffect::AfterImprovementGain { .. } => "after_improvement_gain",
            CardEffect::AfterImprovementChooseGain { .. } => "after_improvement_choose_gain",
            CardEffect::AfterFenceBuildStable { .. } => "after_fence_build_stable",
            CardEffect::AfterFenceBuildExchange { .. } => "after_fence_build_exchange",
            CardEffect::AfterFencePlaceSheepOnLargePasture { .. } => {
                "after_fence_place_sheep_on_large_pasture"
            }
            CardEffect::AfterFenceNewPastureGain { .. } => "after_fence_new_pasture_gain",
            CardEffect::AfterStableBuiltGainFood { .. } => "after_stable_built_gain_food",
            CardEffect::AfterTurnMultipleStablesGainAnimal { .. } => {
                "after_turn_multiple_stables_gain_animal"
            }
            CardEffect::AfterStableOrdinalGain { .. } => "after_stable_ordinal_gain",
            CardEffect::OnPlayGainPerRemainingRound { .. } => "on_play_gain_per_remaining_round",
            CardEffect::OtherPlayerReactionCard { .. } => "other_player_reaction_card",
            CardEffect::OtherPlayerInterruptCard { .. } => "other_player_interrupt_card",
            CardEffect::AfterOccupationPlayOrderReward { .. } => {
                "after_occupation_play_order_reward"
            }
            CardEffect::OnPlayReturnStablesForGood { .. } => "on_play_return_stables_for_good",
            CardEffect::Anytime(_) => "anytime",
            CardEffect::OnPlayGainBySpace { .. } => "on_play_gain_by_space",
            CardEffect::HarvestStartBuyAnimalPerPasture { .. } => {
                "harvest_start_buy_animal_per_pasture"
            }
            CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. } => {
                "after_worker_build_room_and_stable_gain_animal_by_house"
            }
            CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => {
                "after_worker_gain_per_building_resource_taken"
            }
            CardEffect::HarvestFieldOptionalAddCrop { .. } => "harvest_field_optional_add_crop",
            CardEffect::SkipNextHarvest => "skip_next_harvest",
            CardEffect::ReplantLastCropAfterHarvest => "replant_last_crop_after_harvest",
            CardEffect::StableFertilizerExtraHarvest => "stable_fertilizer_extra_harvest",
            CardEffect::SowYieldDelta { .. } => "sow_yield_delta",
            CardEffect::HarvestFieldBonusExchange { .. } => "harvest_field_bonus_exchange",
            CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => {
                "on_play_choose_animal_double_if_round_at_most"
            }
            CardEffect::EndScoringGainVegetablesByCardSets => {
                "end_scoring_gain_vegetables_by_card_sets"
            }
            CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. } => {
                "after_renovation_place_on_round_spaces_repeating"
            }
            CardEffect::HarvestFinalBonusExchange { .. } => "harvest_final_bonus_exchange",
            CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => {
                "on_play_gain_if_only_owner_with_rooms"
            }
            CardEffect::HarvestStartGainAnimalByFencedStables => {
                "harvest_start_gain_animal_by_fenced_stables"
            }
            CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. } => {
                "before_bake_bread_gain_per_accumulation_worker"
            }
            CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. } => {
                "after_room_build_place_on_round_spaces"
            }
            CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => {
                "after_major_improvement_place_on_round_spaces"
            }
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => {
                "after_worker_space_place_on_round_spaces"
            }
            CardEffect::AfterWorkerOptionalMultiExchange { .. } => {
                "after_worker_optional_multi_exchange"
            }
            CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. } => {
                "after_worker_optional_pay_for_food_per_person_and_good"
            }
            CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation { .. } => {
                "after_occupation_play_optional_pay_for_food_per_occupation"
            }
            // A095 釣り師: a granted "Major or Minor Improvement" action.
            CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction { .. } => {
                "after_worker_accumulation_at_most_grant_improvement_action"
            }
            // A115 森林官: a granted one-field Sow action.
            CardEffect::AfterWorkerSpaceSowOneField { .. } => "after_worker_space_sow_one_field",
            CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
                "on_play_place_food_on_chosen_future_round"
            }
            CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. } => {
                "on_play_unstarted_rounds_wood_and_fence"
            }
            CardEffect::AllPlayerEndGameBonus { .. } => "all_player_end_game_bonus",
        }
    }
}

/// Condition for StartRoundGainFromCard effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundStartCardCondition {
    /// No condition - always trigger.
    None,
    /// Only trigger if the player is last in turn order.
    LastInTurnOrder,
}

/// Where a card-driven free stable build (A001 雨除け / C002 厩 /
/// E001 簡易納屋) may place its stables. Placement detail is a caller
/// decision in the engine; this only records the printed restriction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StablePlacementScope {
    /// Any legal stable site — the ordinary "Build Stables" legality
    /// (`engine::stable_site_available`): an empty farmyard cell or a pasture
    /// cell without a stable, within the 4-stable farm limit. C002 厩 and
    /// E001 簡易納屋 print no placement restriction.
    AnySite,
    /// Only the cell of a fenced pasture spanning exactly `pasture_size`
    /// cells (A001 雨除け: "1農場スペースだけの牧場" — a one-cell pasture only).
    OneCellPasture { pasture_size: u8 },
}

/// Which accumulation spaces an accumulation-reading card effect accepts.
/// Resolved against the space the worker was placed on; `Livestock` reads the
/// animal-market ledger, every other variant the goods ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumulationMatcher {
    /// Forest / Copse / Grove / Clay Pit / Hollow / Reed Bank / Western and
    /// Eastern Quarry — the wood, clay, reed and stone accumulation spaces.
    BuildingMaterials,
    /// Forest / Copse / Grove — the wood accumulation spaces.
    Wood,
    /// Fishing / Traveling Players / Meeting Place — the food accumulation
    /// spaces.
    Food,
    /// Every accumulation space whose good is not wood (clay, reed, stone and
    /// food; animals are livestock, not goods).
    NonWoodGoods,
    /// Sheep / Pig / Cattle Market — the animal-market ledger.
    Livestock,
    /// One named space; an animal market here reads the animal ledger.
    Space(Space),
}

/// One worker-ordinal tier row: the pre-placement count the used space
/// must have held (`None` accepts any amount) and the goods granted.
pub type OrdinalTier = (Option<u32>, Vec<(Good, u32)>);

/// How an accumulation-count tier row is compared: exact equality of the
/// pre-placement count, or a floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccumulationCountMode {
    Exact,
    AtLeast,
}

/// What to count for OnPlayGainPerCount effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountKind {
    /// Number of occupations the player has played.
    Occupations,
    /// Number of clay rooms (clay or stone house rooms).
    ClayRooms,
    /// Number of improvements in front of the player (base + played minor improvements).
    Improvements,
    /// Total family members (workers).
    FamilyMembers,
    /// Number of major improvements in the bottom row (printed major improvements the player owns).
    MajorImprovementsBottomRow,
    /// Number of sown fields (fields with a crop planted).
    SownFields,
    /// Fields with the specified crop still growing, including card fields.
    GrowingCropFields(Crop),
}

/// A single option for an on-play choice gain (e.g. C007 刈り鋏 / Blade Shears:
/// "gain 3 food" or "1 food per sheep"). When `per_animal` is `Some`, the gained
/// amount is `amount * player.animal_count(per_animal)` rather than a fixed
/// `amount`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceGainOption {
    pub good: Good,
    pub amount: u32,
    pub per_animal: Option<Animal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveRule {
    PastureCapacity(u32),
    FenceWoodDiscount(u32),
    ImprovementWoodDiscount(u32),
    WoodenRoomCost(u32),
    RoomCost(u32),
    MajorStoneDiscountByRooms,
    StoneDiscount(u32),
    HousingSpace(u8),
    /// B038 建設予定地 (Future Building Site): unused farm spaces adjacent to
    /// the house are locked until every other farm space is used.
    FutureBuildingSite,
    /// B030 棒杭柵 (Wood Palisades): perimeter fence spots accept 2 wood from
    /// stock per fence (each is worth 1 bonus point).
    PalisadePerimeterFences,
    /// E016 茨の垣根 (Briar Hedge): fences on the farm perimeter cost no wood.
    FreeOuterEdgeFences,
    /// C016 畑の柵 (Field Fences): the next fencing action builds fences
    /// adjacent to field tiles for free (one-shot).
    FreeFieldFencesOnce,
    /// C132 こけら葺き職人 (Timber Shingle Maker): wood may be placed on rooms
    /// when renovating to a stone house.
    TimberShingleMaker,
    /// E033 ビーバーの巣 (Beaver Colony): one pasture with a stable must stay
    /// empty of animals until game end.
    DisableOneStablePasture,
    /// E036 ハーブ園 (Herbal Garden): at least one pasture must stay empty of
    /// animals until game end.
    RequireEmptyPasture,
    /// C117 補助作業員 (Legworker): gain 1 wood when using an action space
    /// orthogonally adjacent to a space where you already have a worker.
    OrthogonalAdjacentWood,
    /// C035 ランタンの家 (Lantern House): cannot discard unplayed cards from hand.
    ProhibitHandDiscard,
    /// D036 品種登録 (Breed Registry): track sheep gained outside breeding
    /// and sheep converted to food.
    TrackSheepAcquisition,
    /// D026 大工の敷地 / E024 野心: allows building major improvements
    /// when taking a Minor Improvement action (MeetingPlace).
    /// If `joinery_and_well_only` is true (D026), only Joinery and Well are allowed.
    /// If false (E024), any major improvement may be built.
    AllowMajorViaMinor {
        joinery_and_well_only: bool,
    },
    /// C013 木製スライドハンマー (Wood Slide Hammer): first renovation from
    /// a wooden house with at least `min_wooden_rooms` rooms may go directly
    /// to stone paying `discount` less stone. Separate from `StoneDiscount`.
    FirstRenovationStoneDiscount {
        min_wooden_rooms: u32,
        discount: u32,
        direct_to_stone: bool,
    },
    /// D081 屋根梯子 (Roof Ladder): each renovation pays `n` less reed.
    RenovationReedDiscount(u32),
    /// A025 乳母車 (Bassinet): once per work phase, the owner may use the
    /// first non-accumulating space that is occupied by exactly one other
    /// player. This is tracked per-round in the game state.
    BassinetFirstOccupied,
    /// A026 寝室 (Sleeping Corner): the owner may use the Wish for Children
    /// space (FamilyGrowthWithRoom, the 2016 "Basic Wish for Children" with a
    /// room required) even when it is occupied by exactly one other player.
    SleepingCornerWishForChildren,
    /// A085 家政婦 (Homekeeper): exactly one clay or stone room orthogonally
    /// adjacent to both a field and a pasture holds one additional person.
    HomekeeperRoomCapacity,
    /// A087 修理屋 (Conservator): the owner may renovate directly from a
    /// wooden house to a stone house at the normal stone renovation cost,
    /// skipping the clay house stage.
    ConservatorWoodToStone,
    /// B151 小百姓 (Little Peasant): while the owner lives in a 2-room wooden
    /// house, every action space EXCEPT the Meeting Place counts as
    /// unoccupied for them, so they may place a worker on a space another
    /// player already used this round. A continuous rule (no gain), so it
    /// carries no player-state field: the engine's availability gates read
    /// it live from the owner's played card definitions
    /// (`engine::passive_shared_space_allowed`). Appended at the enum tail
    /// so existing serde variants and saved-game bytes are unchanged.
    IgnoreOccupationExceptMeetingPlace,
    /// B115: +1 animal per pasture without a stable (flat per pasture).
    PastureWithoutStableBonus(u32),
    /// D011: a 1-space pasture holds 3 animals, 6 with a stable.
    LawnFertilizerSizeOne,
    /// E012: +1 animal per unfenced stable.
    UnfencedStableBonus(u32),
    /// E012: +2 animals per pasture containing a stable.
    PastureWithStableBonus(u32),
    /// B115: extra crops placed on each sown field.
    ExtraSowCropPerField(u32),
    /// E084: sheep breed from this many animals instead of 2.
    SheepBreedingRequirement(u32),
    /// C056 給餌柵: once per build action, may pay `amount` of `good` instead of 2 wood for 1 stable.
    BuildStableAlternateCost {
        good: Good,
        amount: u32,
        once_per_build: bool,
    },
    /// Cost substitution rule (`other.kind: substitute_cost`): allows paying
    /// `material_from` with `material_to` (1-for-1, optionally capped at
    /// `max_per_action` units per action) within `scope`.
    SubstituteCost {
        scope: crate::model::CostSubstitutionScope,
        material_from: Good,
        material_to: Good,
        max_per_action: Option<u32>,
    },
    /// C129 二人目の配偶者 (Second Spouse): the owner may use the Urgent Wish
    /// for Children space (FamilyGrowthNoRoom, rounds 12-13) even when it is
    /// occupied by exactly one other player's FIRST person placed that round,
    /// provided the owner has no person there and no 2nd/3rd+ person occupies
    /// it. Read live from played card definitions by the engine's action gates
    /// (`passive_shared_space_allowed` / `legal_spaces`); no Player state.
    /// Appended at the enum tail for serde stability.
    SecondSpouseUrgentWishForChildren,
    /// D-1 (`docs/vocab-design/housing-and-renovation-exceptions.md`): forbids
    /// all further house renovations (`forbid_renovation`, e.g. A010 Wooden Shed,
    /// B033 Mantlepiece). Does not forbid building new rooms. Appended at the
    /// enum tail to preserve existing serde variants and saved-game bytes.
    ForbidRenovation,
    /// D-4 (`docs/vocab-design/housing-and-renovation-exceptions.md`): latches
    /// this card's ID into `Player::card_housing_latches`, granting +1 person
    /// housing capacity without changing `Player::rooms()` or room scoring.
    CardHousingLatch,
    /// Generalized major-improvement remapping on Minor Improvement actions
    /// (`docs/vocab-design/improvement-action-remapping.md` §4.2 Option B).
    /// Legacy `AllowMajorViaMinor { joinery_and_well_only }` is translated into
    /// this representation by the single resolver function so saved-game serde
    /// compatibility is preserved.
    AllowMajorViaMinorScoped {
        scope: MajorViaMinorScope,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_override: Option<Vec<(Good, u32)>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost_mode: Option<MajorCostOverrideMode>,
    },
    /// Scoped discount applied when buying matching major improvements (e.g.
    /// C027 Blueprint: -1 stone on Joinery / Pottery / Basketry). Derived live
    /// from played card definitions without adding persistent `Player` fields.
    ScopedMajorDiscount {
        scope: MajorViaMinorScope,
        discounts: Vec<(Good, u32)>,
    },
    /// Credited immediately before the owner pays for a later occupation.
    /// Read from the played area, never installed as a second persistent rule.
    BeforeOccupationCost(crate::field_sow_occ_ops::BeforePayOccupationCostRule),
    /// Active in the played area; settle at the actual field placement boundary.
    OtherFieldGain(crate::field_sow_occ_ops::CrossPlayerFieldGainTrigger),
    /// After this card enters the played area, its owner cannot play another occupation.
    ForbidOccupationPlay,
    /// A028 Forest School: ignore occupation on Lessons / ExtraLessons.
    IgnoreOccupationLessons,
    /// B129 Seatmate: ignore occupation on round 13 space if occupied by neighbors only.
    IgnoreOccupationNeighborRound13,
    /// C129 Second Spouse: ignore occupation on Urgent Wish for Children if occupied only
    /// by other players' first person placed this round and owner is not present.
    IgnoreOccupationUrgentWishFirstPerson,
    /// E021 Sheep Rug: ignore occupation on Basic Wish for Children if occupied by others.
    IgnoreOccupationWishForChildren,
    /// E129 Imitator: in rounds 1..=9, if owner has a person on Day Laborer, ignore
    /// occupation by others on any non-accumulating action space.
    IgnoreOccupationDayLaborerNonAccumulatingR1To9,
    /// E150 Rock Beater: ignore occupation by others on spaces providing Stone + another
    /// building resource (`Space::ResourceMarket`).
    IgnoreOccupationStoneAndBuildingResource,
    /// E150 Rock Beater: stone room construction costs `n` fewer stone.
    StoneRoomDiscount(u32),
    /// The owner can explicitly replace the 1–2 reed due per room or renovation with one wood.
    ConstructionReedForWood,
    /// C014 わら葺き屋根: waives reed cost on room building and renovation.
    StrawThatchedRoof,
    /// C088 見習い大工: wooden room -2 wood, 3rd/4th stables -1 wood, 13th-15th fences free.
    CarpentersApprentice,
    /// C122 レンガ貼り: improvements and renovations -1 clay, clay room -2 clay.
    Bricklayer,
    /// C128 木の家増築士: wooden room costs 1 reed + 5/4/3 wood depending on round.
    WoodenHutExtender,
    /// D082 狩りの記念品: -1 building resource on HouseRedevelopment improvements, -3 wood on FarmRedevelopment fences.
    HuntingTrophy,
    /// D088 石臼職人: substitute up to 2 building resources with 1 grain each on construction/fencing/renovation.
    Millwright,
    /// D117: pay one food to replace up to two wood on an improvement.
    WoodExpert,
    /// D121 左官: clay renovation costs 1 clay + 1 reed, clay room costs 3 clay + 2 reed.
    ClayPlasterer,
    /// D154 煙突掃除人: stone renovation -2 stone, +1 VP per other player in stone house.
    ChimneySweep,
    /// A physical field tile gained by the player who already owns this card.
    OwnFieldGain(crate::field_sow_special_ops::AfterFieldGainedRule),
    /// E017 地ならし鋤 (Skimmer Plow): every sow by the owner starts each
    /// sown field's crop stack `per_field` goods lower than normal (printed
    /// drawback: "each field you sow must receive 1 fewer good"). Applied
    /// in `engine::sow` via `Player::sow_yield_delta`.
    SowFieldGoodsReduction {
        per_field: u32,
    },
    /// Mandatory credit for an improvement purchase, only while played.
    BeforeImprovementCostGain {
        good: Good,
        amount: u32,
    },
    /// B034 特別な餌 (Special Food): first time all livestock gained from an accumulation space
    /// are accommodated on the farm, gain bonus points equal to the number of those animals.
    SpecialFoodFirstAccumulationLivestock,
    /// D127 稼ぎ頭 (Hardworking Man): owner-only personal action space usable when every other
    /// player has strictly more rooms; grants Day Laborer (+2 food, no Day Laborer combos),
    /// optional Build Room, and optional Major Improvement.
    HardworkingManPersonalSpace,
    /// Credit the amount of food on the played card without consuming markers.
    BeforeOccupationCostCopyFoodCounter,
    /// Discount the total cost of two or more rooms built in the same action.
    CarpentersHammer,
    /// A123 梁打ち (Frame Builder): when building a clay/stone room (once per room)
    /// or renovating to clay/stone (once per action), replace 2 clay or 2 stone
    /// with 1 wood. Appended at the enum tail for serde stability.
    FrameBuilderRoomAndRenovationSubstitution,
}

/// Single shared constant for the major improvements on the bottom row of the
/// supply board (shared between `MajorViaMinorScope::SupplyBoardBottomRow` and
/// bottom-row counting).
pub const SUPPLY_BOARD_BOTTOM_ROW_MAJORS: [Improvement; 5] = [
    Improvement::ClayOven,
    Improvement::StoneOven,
    Improvement::Joinery,
    Improvement::Pottery,
    Improvement::Basketry,
];

/// Which major improvements a remapping or scoped-discount rule targets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorViaMinorScope {
    Any,
    Only(Vec<Improvement>),
    SupplyBoardBottomRow,
}

impl MajorViaMinorScope {
    pub fn matches(&self, improvement: Improvement) -> bool {
        match self {
            Self::Any => true,
            Self::Only(list) => list.contains(&improvement),
            Self::SupplyBoardBottomRow => SUPPLY_BOARD_BOTTOM_ROW_MAJORS.contains(&improvement),
        }
    }
}

/// How an optional `cost_override` on `AllowMajorViaMinorScoped` interacts
/// with other major-improvement discounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MajorCostOverrideMode {
    /// Replace printed cost, then apply scoped and global discounts.
    Override,
    /// Fixed price: replace printed cost and do not stack further discounts.
    Fixed,
}

/// Normalized permission entry extracted from a played card's passive effects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MajorViaMinorPermission {
    pub scope: MajorViaMinorScope,
    pub cost_override: Option<Vec<(Good, u32)>>,
    pub cost_mode: MajorCostOverrideMode,
}

/// Extract all active `AllowMajorViaMinor*` permissions from `played_cards`.
pub fn major_via_minor_permissions_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
) -> Vec<MajorViaMinorPermission> {
    let mut perms = Vec::new();
    for card_id in played_cards {
        let Some(card) = defs.iter().find(|c| c.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            match effect {
                CardEffect::Passive {
                    rule:
                        PassiveRule::AllowMajorViaMinor {
                            joinery_and_well_only,
                        },
                } => {
                    let scope = if *joinery_and_well_only {
                        MajorViaMinorScope::Only(vec![Improvement::Joinery, Improvement::Well])
                    } else {
                        MajorViaMinorScope::Any
                    };
                    perms.push(MajorViaMinorPermission {
                        scope,
                        cost_override: None,
                        cost_mode: MajorCostOverrideMode::Override,
                    });
                }
                CardEffect::Passive {
                    rule:
                        PassiveRule::AllowMajorViaMinorScoped {
                            scope,
                            cost_override,
                            cost_mode,
                        },
                } => {
                    perms.push(MajorViaMinorPermission {
                        scope: scope.clone(),
                        cost_override: cost_override.clone(),
                        cost_mode: cost_mode.unwrap_or(MajorCostOverrideMode::Override),
                    });
                }
                _ => {}
            }
        }
    }
    perms
}

/// Union of all played `AllowMajorViaMinor*` permissions for `improvement`.
pub fn major_via_minor_allowed_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    major_via_minor_permissions_for_defs(defs, played_cards)
        .iter()
        .any(|perm| perm.scope.matches(improvement))
}

/// Convenience wrapper for `CardSet` callers.
pub fn major_via_minor_allowed(
    card_set: &CardSet,
    played_cards: &[String],
    improvement: Improvement,
) -> bool {
    major_via_minor_allowed_for_defs(&card_set.definitions, played_cards, improvement)
}

/// Resolved cost override entry: `(cost_pairs, mode)`.
pub type ResolvedMajorCostOverride = (Vec<(Good, u32)>, MajorCostOverrideMode);

/// Resolve any cost override granted by played `AllowMajorViaMinorScoped` cards
/// for `improvement`. Fails closed if two played cards specify conflicting
/// overrides for the same improvement (`docs/vocab-design/improvement-action-remapping.md` §4.4 #4).
pub fn major_via_minor_cost_override_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> Result<Option<ResolvedMajorCostOverride>, String> {
    let mut resolved: Option<ResolvedMajorCostOverride> = None;
    for perm in major_via_minor_permissions_for_defs(defs, played_cards) {
        if !perm.scope.matches(improvement) {
            continue;
        }
        let Some(cost) = perm.cost_override else {
            continue;
        };
        let candidate = (cost, perm.cost_mode);
        if let Some(existing) = &resolved {
            if existing != &candidate {
                return Err(format!(
                    "conflicting major-via-minor cost overrides for {improvement:?}"
                ));
            }
        } else {
            resolved = Some(candidate);
        }
    }
    Ok(resolved)
}

/// Collect cumulative scoped major-improvement discounts from `played_cards`
/// matching `improvement`.
pub fn scoped_major_discounts_for_defs(
    defs: &[CardDefinition],
    played_cards: &[String],
    improvement: Improvement,
) -> Vec<(Good, u32)> {
    let mut totals: std::collections::BTreeMap<Good, u32> = std::collections::BTreeMap::new();
    for card_id in played_cards {
        let Some(card) = defs.iter().find(|c| c.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::Passive {
                rule: PassiveRule::ScopedMajorDiscount { scope, discounts },
            } = effect
            {
                if scope.matches(improvement) {
                    for &(good, amount) in discounts {
                        *totals.entry(good).or_insert(0) += amount;
                    }
                }
            }
        }
    }
    totals.into_iter().collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HarvestFieldRule {
    Animals {
        sheep_per: u32,
        cattle_per: u32,
    },
    MixedFields,
    /// C106 じゃがいも収穫者 (Potato Harvester): one multiplier step per
    /// vegetable that the field phase is about to yield. The dispatcher runs
    /// before crops are removed, and each planted vegetable field yields
    /// exactly one good per harvest, so the count of vegetable fields with a
    /// growing crop equals the vegetables gained this field phase.
    VegetablesHarvested,
    /// E117 パイプ喫煙家 (Pipe Smoker): 1 if at least one field is planted
    /// with wheat at the start of the harvest (the field phase is the first
    /// step of the harvest, and no state changes between them), else 0.
    HasWheatField,
    /// E107 土地調査士 (Land Surveyor): at the field phase, the amount paired
    /// with the highest threshold the total number of fields reaches
    /// (2/4/6/7 -> 1/2/3/4 food on the printed card), else 0.
    FieldCountThresholds {
        thresholds: [u32; 4],
        amounts: [u32; 4],
    },
    /// A106 液肥散布人 (Slurry Spreader): at the field phase, one multiplier
    /// step per field whose LAST grain is taken this field phase (a growing
    /// grain field yields exactly one per harvest, so fields with one
    /// remaining crop become empty afterwards).
    LastGrainTaken,
    /// A106 液肥散布人 (Slurry Spreader): same as [`HarvestFieldRule::LastGrainTaken`]
    /// for vegetables (the printed card pays 2 food per last grain and 1 per
    /// last vegetable, hence two rule variants instead of one).
    LastVegetableTaken,
    /// A118 樹木庭師 (Treegardener): fixed amount per harvest field phase,
    /// independent of field count or crop state.
    Fixed,
    /// A112 大鎌使い (Scythe Worker): one multiplier step per grain field
    /// whose crop is still growing. The dispatcher runs before crops are
    /// removed, and each growing grain field yields exactly one grain this
    /// field phase, so counting `remaining >= 1` grain fields here equals
    /// the grain the fields yield — the card pays 1 extra grain per such
    /// field. Grain in the supply and empty fields are not counted.
    GrainFieldsGrowing,
    /// D063 段地 (Lynchet): one multiplier step per harvested field tile
    /// orthogonally adjacent to the house (a room tile). Counted at the
    /// field-phase dispatch, before crops are removed, so exactly the fields
    /// that yield this phase count. A field with no crop (fallow/empty) is
    /// not harvested and never counts, even when it touches a room.
    FieldsAdjacentToHouse,
    /// A104 木材収穫者 (Wood Harvester): one multiplier step per wood
    /// accumulation space — a space whose [`Space::accumulation()`] is
    /// [`Good::Wood`] (Forest/Copse/Grove on the current board) — holding
    /// EXACTLY 2 wood at the field phase. The counts come from the public
    /// accumulation map threaded read-only into the harvest dispatcher
    /// (`DispatchContext::accumulations`); nothing is consumed. Spaces
    /// holding 0/1 wood pay nothing, and non-wood spaces are never counted.
    WoodAccumExactlyTwo,
    /// A104 木材収穫者 (Wood Harvester): same space set as
    /// [`HarvestFieldRule::WoodAccumExactlyTwo`], but one multiplier step
    /// per wood accumulation space holding 3 or more wood (the card pays
    /// food for large piles, hence a second variant instead of a
    /// parameter — the A106 two-variant pattern). Appended as the final
    /// variants so existing variants' serialized representation is
    /// unaffected.
    WoodAccumThreeOrMore,
    /// D038 搾乳台 (Milking Stool): in each harvest's field phase, gain
    /// 1/2/3 food when owning at least 1/3/5 cattle (0 cattle -> 0).
    /// Appended at the enum tail so existing variants' serialized
    /// representation and saved-game bytes are unchanged.
    CattleThresholds,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardRequirement {
    MinimumOccupations(u8),
    MaximumOccupations(u8),
    MinimumAnimals {
        animal: Animal,
        number: u32,
    },
    MinimumCropFields {
        crop: Crop,
        number: u8,
    },
    /// C007 刈り鋏 (Blade Shears): prerequisite is `pasture_count = n` — the
    /// player must have at least `n` pastures.
    PastureCount(u8),
    MinimumPlayers(u8),
    MaximumPlayers(u8),
    MinimumImprovements(u8),
    MinimumRound(u8),
    /// C017 新しい畑 (Newly-Plowed Field): exactly `n` field tiles on the
    /// farm (the printed prerequisite reads "ちょうど畑タイル3" — exactly 3
    /// field tiles, so a minimum would let the card fire one field early or
    /// late). Field tiles only; sown and unsown both count.
    ExactFieldCount(u8),
    /// Owner must have at most `max` units of `good` in stock (e.g. C029 Beer
    /// Table requires 0 grain in stock).
    MaxGood {
        good: Good,
        max: u32,
    },
    /// A068 アスパラガスの贈り物 (Asparagus Gift): the player must have at
    /// least `n` EMPTY fields — plowed `Tile::Field { crop: None }` cells with
    /// no C006 stone planted on them (`field_stones == 0`; a stone field
    /// counts as sown, not empty, per spec `empty_field_count`).
    MinimumEmptyFields(u8),
    /// E001 簡易納屋 (Pole Barns): at least `fences` fence segments built on
    /// the farm (2016 Lookout caps a farm at 15, so the printed card asks for
    /// all 15). Read from the player's fence set.
    /// D001 ジグザグ鍬 (Zigzag Plow): requires at least `n` (3) fields arranged in an L-shape.
    HasLShapedFields(u8),
    /// E003 脱穀棒 (Flail): requires the owner to currently have a worker on `space`.
    WorkerOnSpace(Space),
    /// E004 落雷 (Lightning Strike): requires at least `min` sown grain fields (remaining >= 1).
    MinimumGrainFields(u8),
    MinimumFences(u8),
    /// Strict upper bound on a species count ("fewer than N"), the mirror of
    /// [`CardRequirement::MinimumAnimals`] (B154 羊持ち: playable only with
    /// fewer than 7 sheep — the spec's `animal_count_less` predicate).
    /// Appended as the final variant so existing variants' serialized
    /// representation is unaffected.
    AnimalCountLess {
        animal: Animal,
        number: u32,
    },
    /// At least `number` physical or declared card fields currently contain
    /// `crop` (B045, C014). C006 stones count as sown, but not as crops.
    /// Appended to preserve the serialized names of existing variants.
    MinimumFieldsWithCrop {
        crop: Crop,
        number: u8,
    },
    /// Play window (`predicate: round_in`): playable only when the current
    /// round (`1..=14`) is in `rounds`. Supports arbitrary round sets
    /// (including ranges like `7..=14` or non-contiguous round lists).
    /// Appended as the final variant so existing variants' serialized
    /// representation is unaffected.
    RoundIn(RoundFilter),
    /// C035 ランタンの家 (Lantern House): the player must not have discarded
    /// any unplayed cards from hand.
    NoHandDiscard,
    /// Exactly `n` fenced pastures on the owner's farm (e.g. A046 蹄ナイフ).
    ExactPastureCount(u8),
    /// At least `n` built stables on the owner's farm (e.g. E043 納屋の猫).
    MinimumStables(u8),
    /// Owns a specific major improvement (e.g. E042 水路: 井戸).
    HasImprovement(Improvement),
    /// At least `n` cards in front of the player (occupations + major/minor
    /// improvements, e.g. E041 泥水: 5枚, D047 教会墓地: 10枚).
    MinimumCardsInFront(u8),
    /// Prerequisite `house_is`: the player's house must have this exact material
    /// (e.g., A013 Renovation Company requires a wooden house).
    HouseIs(House),
    /// Prerequisite `room_count`: the player must have exactly `n` rooms
    /// (e.g., A013 Renovation Company requires exactly 2 rooms).
    ExactRoomCount(u8),
    /// D008 シダの胞子 (Fern Seeds): at least `n` sown/cultivated fields.
    MinimumSownFields(u8),
    /// Prerequisite `farmyard_all_used`: every farmyard space must be used
    /// (no empty cell without a stable, e.g., A033 新しい土地 / Big Country).
    FarmyardAllUsed,
    /// Prerequisite `field_count`: the player must have at least `n` field
    /// tiles on the farm (sown and unsown both count, e.g., D040 Cesspit).
    MinimumFields(u8),
    /// Unused farm spaces: neither a tile nor a stable.
    MinimumUnusedFarmSpaces(u8),
    /// B052 成育農場 (Growing Farm): pasture spaces >= completed rounds (round - 1).
    PastureCountAtLeastCompletedRounds,
    /// C052 猟師の帽子: player must own a cooking improvement (Fireplace or Cooking Hearth).
    HasCookingImprovement,
    /// A030 パン焼き天板 (Baking Sheet): `grain_field_count = 0` — the owner
    /// must have exactly `number` fields planted with `crop` (`0` grain fields).
    /// Appended at the enum tail so existing variants' serialized representation
    /// is unaffected.
    ExactCropFields {
        crop: Crop,
        number: u8,
    },
    /// B033 暖炉 (Mantlepiece): prerequisite 「レンガか石の家」 — the owner no
    /// longer lives in a wooden house (clay or stone). The negated mirror of
    /// [`CardRequirement::HouseIs`]; the same "no longer wooden" condition the
    /// A045 防火用貯水池 / A120 レンガ大工 handlers judge internally. With the
    /// three-value [`House`] ladder, `HouseIsNot(Wood)` is exactly "clay or
    /// stone". Appended at the enum tail so existing variants' serialized
    /// representation is unaffected.
    HouseIsNot(House),
    /// Only when strictly more rounds remain than farm spaces are unused.
    RemainingRoundsExceedUnusedFarmSpaces,
}

/// How a card-triggered `operation: renovate` pays for the renovation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenovateCost {
    /// Normal renovation payment (1 clay/stone per room + 1 reed, honoring
    /// passive discounts such as StoneDiscount, C013, and D081).
    Normal,
    /// Pay no building resources (0 clay/stone and 0 reed), e.g., A013
    /// Renovation Company, B088 Established Person, E002 Renovation Materials.
    FreeBuildingResources,
    /// Normal renovation payment minus 1 building resource (1 clay/stone if
    /// affordable, otherwise 1 reed), e.g., E087 Master Renovator.
    DiscountOneBuildingResource,
}

/// Named formulas keep card descriptions outside source and replay data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoreBonusRule {
    PastureArea,
    HouseMaterial,
    UnfencedStables,
    ImprovementCount,
    SparePastureCapacity,
    LaterOccupations,
    /// D100 君主 (Sovereign): 1 bonus point per scoring category that has
    /// reached its maximum of 4 points (fields, pastures, grain, vegetables,
    /// sheep, boar, cattle, fenced stables). Read from the canonical scoring
    /// table in `score.rs` so thresholds can never diverge.
    CategoriesAtMaxFour,
    /// A099 放牧人 (Fellow Grazer): 2 bonus points per pasture covering at
    /// least 3 farm cells, computed from the final farm state.
    LargePastures,
    /// A101 調理器具商 (Cookery Outfitter): 1 bonus point per cooking
    /// improvement in front of the player (the engine's cooking
    /// improvements are the fireplace/hearth set, see `Improvement::is_cooking`).
    CookingImprovements,
    MajorImprovementsCappedByUnusedSpaces,
    /// B100 散らかし屋 (Clutterer): 1 bonus point per card played after this
    /// one whose card text contains 「累積スペース」 (see
    /// [`CUMULATIVE_SPACE_CARDS`]).
    CumulativeSpaceCards,
    /// B030 棒杭柵 (Wood Palisades): 1 bonus point per perimeter fence paid
    /// with 2 wood (tracked on `Player::perimeter_fence_wood_substitutions`).
    PerimeterFenceSubstitutions,
    /// C132 こけら葺き職人 (Timber Shingle Maker): 1 bonus point per stone
    /// house room carrying a wood token (from C132's renovation effect).
    StoneHouseRoomsWithWood,
    /// D036 品種登録 (Breed Registry): 3 bonus points when the player gained
    /// at most 2 sheep outside breeding and never converted sheep to food.
    SheepLimitAndNeverCooked,
    /// C035 ランタンの家 (Lantern House): -1 point per card left in hand.
    MinusPerHandCard,
    /// D032 木のくまで (Wood Rake): +2 points if at least 7 goods stood in
    /// fields before the final harvest. Threshold stored in the variant.
    FieldsGoodsBeforeFinalHarvest(u32),
    /// D034 豪華な宿泊所 (Luxurious Hostel): +4 points if stone rooms exceed
    /// family members.
    StoneRoomsExceedPeople,
    /// E034 登記簿 (Land Register): +2 points if every farmyard space is used.
    FarmyardAllUsed,
    /// E035 人間不信 (Misanthropy): 2/3/5 points for exactly 4/3/2 family members.
    ExactFamilyMembers,
    /// D030 職人地区 (Artisan District): 2/5/8 bonus points when the bottom
    /// row of the supply board holds 3/4/5 or more major improvements
    /// (2 or fewer -> no bonus). The count reuses the canonical bottom-row
    /// judgment shared with `CountKind::MajorImprovementsBottomRow`
    /// (ClayOven, StoneOven, Joinery, Pottery, Basketry); it never counts the total number of
    /// major improvements. Appended at the enum tail so existing serde
    /// variants and saved-game bytes are unchanged.
    MajorImprovementsBottomRowThresholds,
    /// D035 飼料部屋 (Fodder Chamber): 1 bonus point per `threshold` own
    /// livestock (sheep + boar + cattle) at end-game scoring. The
    /// per-player-count threshold (2p: 7, 3p: 5, 4p: 4 animals per point)
    /// is selected by player-count guard prerequisites on the card
    /// definition and projected at game entry, so exactly one threshold is
    /// active per game. Appended at the enum tail so existing serde
    /// variants and saved-game bytes are unchanged.
    LivestockThresholds(u32),
    /// B153 寮長 (Housemaster): at final scoring, sum the major-improvement
    /// scores after doubling the lowest single one (one only, even when the
    /// lowest score is tied), then take 1/2/3/4 bonus points at a doubled
    /// total of 5/7/9/11 or more. With no major improvement there is
    /// nothing to double and no bonus. The ordinary major-improvement
    /// points stay in their own scoring category (`score.rs`); this bonus
    /// is added separately by `score_with_cards`. Appended at the enum tail
    /// so existing serde variants and saved-game bytes are unchanged.
    MajorImprovementsLowestDoubledThresholds,
    /// E032 身廊 (Nave): 1 bonus point per farmyard column (of the 5) that
    /// contains at least one room, computed from the final farm state. Several
    /// rooms standing in the same column still score that column only once.
    ColumnsWithRoom,
    /// A135 家畜官 (Animal Reeve): at end scoring, if the owner has at least
    /// 2 of EACH animal type (sheep, boar, cattle), gain 1 point; at least 3
    /// of each, gain 3 points; at least 4 of each, gain 5 points. Only the
    /// lowest reached threshold scores (not cumulative). Appended at the enum
    /// tail so existing serde variants and saved-game bytes are unchanged.
    AllAnimalThresholds,
    /// A134 満載畜産家 (Full Farmer): 1 bonus point per pasture filled to
    /// capacity at the end of the game. A pasture counts as full when its
    /// animal quantity equals `Player::pasture_capacity` — the same helper
    /// `SparePastureCapacity` reads — and that capacity is positive, so an
    /// empty pasture (quantity 0, capacity 0) never scores. Pets and lone
    /// stables are not pastures and stay out of the count; like every rule
    /// here the value is computed from the live final state and is never
    /// added to the printed `card_points`.
    FullPastures,
    /// C059 シュナップス蒸留所 (Schnapps Distillery): at end scoring, 1 bonus
    /// point for the 5th vegetable in supply and 1 more for the 6th (1 at 5+,
    /// 2 at 6+). Appended at the enum tail so existing serde variants and
    /// saved-game bytes are unchanged.
    VegetablesFifthSixth,
    /// E135 ピクルス作り (Pickler): at end scoring, 3 bonus points to every
    /// player tied for most total vegetables (vegetable tokens on fields +
    /// vegetable in supply). Cross-player comparison; 0 vegetables counts as
    /// a valid score (if all holders have 0, all tied holders gain 3). The
    /// per-player computation in `end_game_bonus_for_definitions` returns 0
    /// for this rule; the actual award is made by
    /// `compute_cross_player_end_game_bonuses` from `standings_with_cards`.
    /// Appended at the enum tail so existing serde variants and saved-game
    /// bytes are unchanged.
    MostTotalVegetables,
    /// C135 村長 (Mayor): at end-game scoring, 3 bonus points to all players
    /// who have never had negative points. Appended at the enum tail so
    /// existing variants' serialized representation and saved-game bytes are
    /// unchanged.
    NoNegativePoints,
    /// C136 牧場長 (Ranch Provost): at final scoring, 3 bonus points to every
    /// player tied for the highest single-pasture livestock capacity (the
    /// capacity of ONE fenced pasture, not the sum of all pastures and not the
    /// animals standing in them). The comparison spans the whole player table,
    /// so the single-player projection returns 0 and the all-player maximum is
    /// compared by `highest_capacity_cross_player_bonuses`, wired into
    /// `score::standings_with_cards`. Appended at the enum tail so existing
    /// serde variants and saved-game bytes are unchanged.
    HighestAnimalCapacity,
    /// D038 搾乳台 (Milking Stool): at end-game scoring, 1 bonus point
    /// per 2 own cattle (`cattle / 2`). Appended at the enum tail so
    /// existing variants' serialized representation and saved-game bytes
    /// are unchanged.
    CattlePerTwo,
    /// D033 避暑地の別荘 (Summer House): at end-game scoring, if living in a
    /// stone house (`House::Stone`), gain 2 bonus points per unused farm space
    /// (`Tile::Empty && !stable`) orthogonally adjacent to a room (`Tile::Room`).
    /// Appended at the enum tail so existing variants' serialized
    /// representation and saved-game bytes are unchanged.
    UnusedAdjacentToStoneHouse,
    OffsetNegativePoints,
    /// C030 木骨の屋敷 (Half-Timbered House): +1 point per stone room
    /// (exclusive with other `stone_house_bonus` cards such as D034; arbitrated
    /// via `stone_house_bonus_ops::resolve_stone_house_bonus`). Appended at the
    /// enum tail so existing variants' serialized representation and saved-game
    /// bytes are unchanged.
    StoneRooms,
    /// D157: the owner is the only seat with five people.
    SoleFivePeople,
    /// D029: one point per species with exactly one single-animal unfenced stable.
    UniqueSingleAnimalStables,
    /// C033 緑化計画 (Greening Plan): at end-game scoring, 2/4/5/6+ empty
    /// plowed fields (`Tile::Field` with no crop planted) score 1/2/3/5
    /// bonus points. The count reuses the canonical empty-field definition
    /// `bonus_scoring_ops::empty_field_indices` (the same one C099 庭園デザイナー
    /// reads) and the tiered values come from
    /// `end_scoring_c031_c033_ops::greening_plan_bonus_points`. Appended at
    /// the enum tail so existing serde variants and saved-game bytes are
    /// unchanged.
    EmptyFieldsTiered,
}

/// Where a card goes after being played. Defaults to the owner's played area;
/// the printed "pass left" cards move to the left neighbour's hand instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostPlayDestination {
    /// Card stays in the owner's played area (default).
    #[default]
    PlayedArea,
    /// Card moves to the left neighbour's hand after play (2016 Lookout:
    /// the printed card is passed to the player on the left).
    LeftNeighborHand,
}

/// Serde skip predicate for the default post-play destination.
pub fn post_play_is_played_area(dest: &PostPlayDestination) -> bool {
    matches!(dest, PostPlayDestination::PlayedArea)
}

/// Mark an already-built definition as a printed "pass left" card.
///
/// The destination belongs in the declarative `post_play` field (the spec's
/// `post_play.destination`); definitions built through a small constructor can
/// wrap that constructor instead of repeating the field. The runtime treats
/// the field and the legacy `CardEffect::PostPlayPassLeft` as equivalent, so
/// both encodings still reach `card_zones::handle_post_play_destination`.
pub(crate) fn pass_left(mut definition: CardDefinition) -> CardDefinition {
    definition.post_play = PostPlayDestination::LeftNeighborHand;
    definition
}

/// Static text-attribute list for B100 散らかし屋 (Clutterer): the cards whose
/// card text contains 「累積スペース」. B100 scores 1 point per card in this
/// list played after it. Derived from the card texts quoted in each spec's
/// review section; confirm against the official wording when the BGA/wiki
/// cross-check is re-run (see docs/bga-card-specification.md).
pub const CUMULATIVE_SPACE_CARDS: &[&str] = &[
    "B004", "B048", "C051", "C154", "C156", "C158", "C159", "C163", "C164", "E066",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDefinition {
    /// A stable programmatic identifier, NOT the card's printed text.
    pub id: String,
    pub kind: CardKind,
    pub cost: Vec<(Good, u32)>,
    pub points: i32,
    pub effects: Vec<CardEffect>,
    /// Where the card goes after being played. `PlayedArea` (the default) is
    /// skipped when serializing, so existing card sets and saved games keep
    /// their exact bytes and `content_hash` is unchanged unless a card
    /// actually passes left.
    #[serde(default, skip_serializing_if = "post_play_is_played_area")]
    pub post_play: PostPlayDestination,
    /// Maximum times this card's effects may resolve per round, for cards
    /// printed with a per-round use limit. `None` = no limit (the default), and
    /// it is skipped when serializing, so existing card sets and saved games
    /// keep their exact bytes and `content_hash` is unchanged unless a limit is
    /// actually declared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub use_limit: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSet {
    pub definitions: Vec<CardDefinition>,
}

impl CardSet {
    pub fn definition(&self, id: &str) -> Option<&CardDefinition> {
        self.definitions.iter().find(|card| card.id == id)
    }

    pub fn enabled(&self) -> bool {
        !self.definitions.is_empty()
    }

    pub(crate) fn requires_worker_positions(&self) -> bool {
        self.definitions.iter().any(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::WorkerOnSpace(_),
                    }
                )
            })
        })
    }

    /// Order-independent content hash of the deck's public metadata.
    ///
    /// Experiment manifests (M12/M13) must show that two runs used the same
    /// card pool. Only `id`, `kind`, `cost`, `points` and `effects` are hashed:
    /// no seed, no dealt hand, no hidden state. The `agricola-card-set-v1`
    /// domain tag keeps an empty set distinct from any populated one.
    pub fn content_hash(&self) -> String {
        let mut entries = self
            .definitions
            .iter()
            .map(|card| {
                (
                    card.id.clone(),
                    serde_json::to_string(card).expect("card definition serialization"),
                )
            })
            .collect::<Vec<_>>();
        entries.sort();
        entries.dedup();
        let mut hasher = Sha256::new();
        hasher.update(b"agricola-card-set-v1\0");
        for (id, definition) in entries {
            hasher.update(id.as_bytes());
            hasher.update([0u8]);
            hasher.update(definition.as_bytes());
            hasher.update([0u8]);
        }
        format!("{:x}", hasher.finalize())
    }

    pub fn validate(&self, players: usize) -> Result<(), String> {
        if !self.enabled() {
            return Ok(());
        }
        let mut ids = BTreeSet::new();
        for card in &self.definitions {
            if card.id.is_empty()
                || card.id.len() > 64
                || !card
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || !ids.insert(card.id.clone())
            {
                return Err("invalid or duplicate card id".into());
            }
            if !(-10..=20).contains(&card.points)
                || card
                    .cost
                    .iter()
                    .any(|(_, quantity)| *quantity == 0 || *quantity > 30)
                || card.effects.iter().any(|effect| {
                    let amount = match effect {
                        CardEffect::AfterWorkerGainBundle { spaces, goods } => {
                            if spaces.is_empty() || goods.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            goods.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                        }
                        CardEffect::PlayCostPerFamilyMember { goods } => {
                            if goods.is_empty() || goods.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            1
                        }
                        CardEffect::AdditionalPlayCostInRounds { rounds, goods } => {
                            if rounds.rounds.is_empty()
                                || rounds.rounds.iter().any(|r| !(1..=14).contains(r))
                                || goods.is_empty()
                                || goods.iter().any(|(_, n)| *n == 0 || *n > 30)
                            {
                                return true;
                            }
                            1
                        }
                        CardEffect::OnPlayPlowUpTo { maximum, sites } => {
                            if !(1..=2).contains(maximum) || sites.is_some() {
                                return true;
                            }
                            u32::from(*maximum)
                        }
                        CardEffect::OnPlayGain { amount, .. }
                        | CardEffect::AfterWorkerGain { amount, .. }
                        | CardEffect::AfterImprovementGainAnimalIfMajor { amount, .. }
                        | CardEffect::AfterBakeBreadGainIfAnimal { amount, .. }
                        // C053 三つ足やかん: one printed batch is 2 goods -> 1
                        // food, so the effect ceiling is the printed food.
                        | CardEffect::AfterCookingConversionBatchGain { amount, .. }
                        | CardEffect::OnPlayGainAnimal { amount, .. }
                        | CardEffect::AfterWorkerGainAnimal { amount, .. }
                        | CardEffect::AfterWorkerSpendPlowField { amount, .. }
                        | CardEffect::AfterWorkerSpendAnimalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::AfterWorkerGainPerAnimal { per: amount, .. }
                        | CardEffect::AfterWorkerPayToScheduleFood {
                            pay_amount: amount, ..
                        }
                        | CardEffect::AfterWorkerOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::AfterWorkerOptionalPayGoodGainAnimal { amount, .. } => {
                            *amount
                        }
                        CardEffect::AfterWorkerOptionalBuySpecificAnimal { food_cost, .. } => {
                            *food_cost
                        }
                        CardEffect::EndGameBonus { .. }
                        | CardEffect::Prerequisite { .. }
                        | CardEffect::PlayCost { .. }
                        | CardEffect::Passive { .. }
                        | CardEffect::PlaceClayOnUnusedFarmyard
                        | CardEffect::FreePlayRoundOneLaborStart
                        | CardEffect::AfterWorkerBonusPoints { .. }
                        | CardEffect::OpenAirFarmer
                        | CardEffect::OnPlayGainByMajorImprovementsThresholds { .. }
                        | CardEffect::AfterWorkerScheduleFood { .. }
                        | CardEffect::HarvestBreedingOptionalBuy { .. }
                        | CardEffect::AfterWorkerOptionalBuyBuildingResource { .. }
                        | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. }
                        | CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. }
                        | CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. }
                        | CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                        | CardEffect::OnPlayGainChoice { .. }
                        | CardEffect::OnPlayFirstOccupationImprovementBonus
                        | CardEffect::OnPlayUnstartedStageBonus
                        | CardEffect::OnPlayPayAnimal { .. }
                        | CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                        | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
                        | CardEffect::HarvestFieldBonusExchange { .. }
                        | CardEffect::HarvestFinalBonusExchange { .. }
                        | CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. }
                        | CardEffect::AfterWorkerOptionalMultiExchange { .. }
                        | CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood { .. }
                        | CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            ..
                        }
                        | CardEffect::AnimalHolding { .. }
                        | CardEffect::HarvestStartBuyAnimalPerPasture { .. }
                        | CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse { .. }
                        | CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => 1,
                        // E140: the printed value is the per-resource food
                        // multiplier; the total depends on the space use.
                        CardEffect::AfterWorkerGainPerBuildingResourceTaken {
                            amount_per_resource,
                            ..
                        } => *amount_per_resource,
                        // t_128d1f02 action-space trigger chapter: every row of
                        // every tier grants a single unit of a good (or one
                        // animal), so the per-effect ceiling is 1.
                        CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
                        | CardEffect::AfterWorkerAccumulationCountGain { .. }
                        | CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
                        | CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
                        | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
                        | CardEffect::AfterWorkerGainIfStockAtMost { .. }
                        | CardEffect::AfterWorkerGainPerMarketAnimal { .. }
                        | CardEffect::AfterWorkerGainPerBakingImprovement { .. }
                        | CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. }
                        | CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => 1,
                        CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => tiers
                            .iter()
                            .map(|tier| tier.reward_amount)
                            .max()
                            .unwrap_or(0),
                        // Choice-based single grants: option lists are bounded,
                        // report the printed single unit for the sanity check.
                        CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                        | CardEffect::AfterWorkerRoundGatedGain { .. }
                        | CardEffect::AfterWorkerChoiceGain { .. }
                        | CardEffect::AfterClaySpacePlaceClayToPlow
                        | CardEffect::AfterReedBankExchangeReedForVegetable
                        | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
                        | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => 1,
                        #[cfg(test)]
                        CardEffect::PendingProbe { .. } => 1,
                        CardEffect::OnPlayGainPerStored { amount, .. }
                        | CardEffect::OnPlayScheduleNonWoodHouse { amount, .. }
                        | CardEffect::OnPlayGainIfHouse { amount, .. }
                        | CardEffect::StartRoundGain { amount, .. }
                        | CardEffect::StartRoundGainIfFoodAtLeastRound { amount, .. }
                        | CardEffect::AfterOccupationGainPerFoodCost { amount, .. }
                        | CardEffect::AfterOccupationGain { amount, .. }
                        | CardEffect::StartRoundGainIfNoMinorPlayed { amount, .. }
                        | CardEffect::HarvestFieldGainIfNoMinorPlayed { amount, .. }
                        | CardEffect::OnPlayGainPerImprovementPlayed { amount, .. }
                        | CardEffect::HarvestFieldGain { amount, .. }
                        | CardEffect::AfterWorkerGainIfUsed { amount, .. }
                        | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                            amount, ..
                        }
                        | CardEffect::AfterClayConstructionGain { amount, .. }
                        | CardEffect::AfterRoomBuildPerRoomFoodPoints { food: amount, .. }
                        | CardEffect::AfterRoomBuildGain { amount, .. }
                        | CardEffect::StockProtectorFencing { wood: amount }
                        | CardEffect::AfterHarvestBakeGain { amount }
                        | CardEffect::OnPlayGainPerCount { amount, .. }
                        | CardEffect::OnPlayGainIfHarvestsEqualOccupations { amount, .. }
                        | CardEffect::AfterImprovementPlayedGain { amount, .. }
                        | CardEffect::OnPlayGainIfRound { amount, .. }
                        | CardEffect::OnPlayGainIfPlayerCount { amount, .. }
                        | CardEffect::AfterAnyWoodRoomBuildGain { amount, .. }
                        | CardEffect::AfterOtherPlayerRenovationGain { amount, .. }
                        | CardEffect::OnPlayGainEachOtherPlayer { amount, .. } => *amount,
                        CardEffect::OnPlayGainAmountEqualRound { .. } => 1,
                        CardEffect::AfterWorkerSpacePlowFields { amount, .. } => *amount,
                        CardEffect::AfterWorkerSpaceFamilyGrowth { food_amount, .. } => {
                            *food_amount
                        }
                        CardEffect::BeforeWorkerGainIfRevealedInRounds { amount, .. }
                        | CardEffect::BeforeWorkerGainIfAccumulatedWood { food: amount, .. }
                        | CardEffect::AfterWorkerGainIfRevealedInRounds { amount, .. }
                        | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { amount, .. }
                        | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { amount, .. } => {
                            *amount
                        }
                        CardEffect::AfterWorkerSpaceBuildStable { wood_cost, .. } => *wood_cost,
                        CardEffect::AfterWorkerSpaceBuildRooms {
                            reed_discount_per_room,
                            ..
                        } => *reed_discount_per_room,
                        CardEffect::AfterHarvestGain { amount, .. }
                        | CardEffect::AfterHarvestGainIfAtLeast { amount, .. }
                        | CardEffect::StartRoundGainIfFamilyAndRooms { amount, .. }
                        | CardEffect::StartRoundGainIfLessonsOccupants { amount, .. }
                        | CardEffect::StartRoundGainIfAccumulationGrew { amount, .. }
                        | CardEffect::StartRoundGainIfAccumulationAtLeast { amount, .. }
                        | CardEffect::StartRoundGainIfNoHarvestAndAnimals { amount, .. }
                        | CardEffect::OnPlayGainIfRoomCount { amount, .. }
                        | CardEffect::OnPlayGainIfRemainingRounds { amount, .. }
                        | CardEffect::OnPlayGainPerCompletedRoundDiv { amount, .. } => *amount,
                        CardEffect::OnPlayGainByEmptyFields { tiers, .. }
                        | CardEffect::OnPlayGainByAnimalTiers { tiers, .. } => {
                            if tiers.is_empty() || tiers.iter().any(|(_, a)| *a == 0) {
                                0
                            } else {
                                tiers.iter().map(|(_, a)| *a).max().unwrap_or(0)
                            }
                        }
                        CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        CardEffect::AfterOccupationBuildStableAtCounts { counts, .. } => {
                            counts.len().max(1) as u32
                        }
                        CardEffect::OnPlayBuildFireplace
                        | CardEffect::OnPlaySiteManagerPurchase
                        | CardEffect::OnPlayFurrows
                        | CardEffect::OnPlayCarriageTrip
                        | CardEffect::OnPlayRenovate { .. } => 1,
                        CardEffect::OnPlayGainEachWithAtLeast { amount, .. } => *amount,
                        // A006 納屋: every matching pair grants one unit, so
                        // the per-effect ceiling is 1 (same convention as the
                        // tier-row variants below).
                        CardEffect::OnPlayGainPerMatchingImprovement { .. } => 1,
                        CardEffect::AfterWorkerGainIfOwnsAnimal { amount, .. } => *amount,
                        CardEffect::AfterWorkerGainIfFencesAtLeastRound { amount, .. } => *amount,
                        CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                            amount, ..
                        } => *amount,
                        CardEffect::AfterRenovationGain { amount, .. } => *amount,
                        CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                            food, ..
                        } => *food,
                        CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                            amount,
                            ..
                        } => *amount,
                        // B054/B117/B160: fixed printed amounts (1) on the
                        // chapter-1 remaining-effect variants.
                        CardEffect::AfterSowGainPerStable { amount, .. }
                        | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { amount, .. }
                        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { amount, .. } => *amount,
                        // B139 森林科学者: the per-round gain is the larger of
                        // the two printed tiers (rounds 1-4 vs round 5+).
                        CardEffect::RoundEndGainIfBoardWoodEmpty {
                            food_rounds_1_4,
                            food_round_5_plus,
                        } => (*food_rounds_1_4).max(*food_round_5_plus),
                        // E071/E079: fixed printed amounts (1) on the
                        // after-sow variants (E071 places crop tokens, not
                        // supply goods, but reports the same fixed amount).
                        CardEffect::AfterSowGainIfSownAtLeast { amount, .. }
                        | CardEffect::AfterSowExtraCropOnPastureAdjacent { amount } => *amount,
                        // A079: the bundle total bounds the sanity check;
                        // C073: the larger of the two round-switch amounts.
                        CardEffect::AfterSowGainIfVegetableSown { gains } => {
                            gains.iter().map(|(_, amount)| *amount).sum()
                        }
                        CardEffect::AfterSowGainWithRoundAlternative {
                            primary_amount,
                            alternate_amount,
                            ..
                        } => (*primary_amount).max(*alternate_amount),
                        // B016 builds a stable instead of granting goods; the
                        // resource-amount sanity check has nothing to measure,
                        // so it reports the neutral unit like the other
                        // non-resource effects.
                        CardEffect::AfterRenovationBuildStable { .. } => 1,
                        CardEffect::BeforeBakeGainPerAccumulationWorker { amount, .. } => *amount,
                        CardEffect::BeforeBakeOptionalExchange { gain_amount, .. } => *gain_amount,
                        CardEffect::AfterHarvestChooseGainIfAtLeast {
                            amount,
                            upgrade_amount,
                            ..
                        } => (*amount).max(*upgrade_amount),
                        CardEffect::HarvestFieldOptionalExchange { gain_amount, .. } => {
                            *gain_amount
                        }

                        CardEffect::AfterAnyWorkerGain { amount, .. }
                        | CardEffect::AfterAnyWorkerPigMarketGain { amount, .. }
                        | CardEffect::AfterAnyWorkerOthersGain { amount, .. }
                        | CardEffect::AfterOwnFamilyGrowthGain { amount, .. }
                        | CardEffect::AfterOtherPlayerFifthPersonGain { amount, .. }
                        | CardEffect::AfterOtherPlayerWorkerGain { amount, .. }
                        | CardEffect::AfterAnyWorkerWoodlandPairGain { amount, .. }
                        | CardEffect::HarvestStartGainIfFields { amount, .. }
                        | CardEffect::HarvestStartGain { amount, .. }
                        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestStartGainAnimalByFencedStables => 1,
                        CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                            base_amount: amount,
                            ..
                        }
                        | CardEffect::OnPlayDiscardGrainFieldForWood {
                            wood_per_grain: amount,
                        }
                        | CardEffect::OnPlayAddStoneToEmptyFields { amount, .. } => *amount,
                        CardEffect::OnPlayRebuildPasturesWithFreeFences { free_fences } => {
                            u32::from(*free_fences)
                        }
                        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                            count,
                        } => u32::from(*count),
                        CardEffect::OnPlayAddGoodToSingleRemainingFields
                        | CardEffect::OnPlayPlowZigzagField
                        | CardEffect::OnPlayReturnWorkerFromSpace { .. } => 1,
                        // PostPlayPassLeft is a zone move, not a gain: no
                        // amount to bound.
                        CardEffect::PostPlayPassLeft
                        | CardEffect::OnPlayPayAlternativeCost { .. }
                        | CardEffect::OnPlaySowCrop { .. } => 1,
                        CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                        | CardEffect::OnPlayGainWoodPerAccumulationSpace => 6,
                        CardEffect::OnPlayExchangeAnimal { receive_amount, .. } => *receive_amount,
                        CardEffect::OnPlayBuyAnimalWithFood { .. } => 1,
                        CardEffect::OnPlayExchangeUpTo { max_amount, .. } => *max_amount,
                        CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                            u32::from(*max_exchanges)
                        }
                        CardEffect::OnPlayChoiceGain { options } => {
                            options.iter().map(|o| o.amount).max().unwrap_or(1)
                        }
                        CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { amount, .. } => {
                            *amount
                        }
                        // C142: the owner's all-or-nothing bundle total bounds
                        // the gain amount to validate.
                        CardEffect::AfterWorkerOptionalBundleGain { owner_goods, .. } => {
                            owner_goods.iter().map(|(_, amount)| *amount).sum::<u32>()
                        }
                        // E136 reports its highest wood tier (the fence half
                        // reports the neutral unit like other non-resource
                        // effects).
                        CardEffect::OnPlayUnstartedRoundsWoodAndFence { thresholds, .. } => {
                            thresholds.iter().map(|(_, amt)| *amt).max().unwrap_or(0)
                        }
                        CardEffect::AllPlayerEndGameBonus { rule } => {
                            all_player_end_game_bonus_points(*rule).max(0) as u32
                        }
                        CardEffect::OnPlayBuildPasture { .. } => 1,
                        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => *food_cost,
                        CardEffect::OnPlayGainByHandOccupationCount { .. } => 1,
                        CardEffect::OnPlayExchangeGain {
                            give_amount,
                            receive_amount,
                            ..
                        } => (*give_amount).max(*receive_amount),
                        CardEffect::OnPlayExchange { receive, .. } => {
                            // Each receive resource represents 1 unit; validate count
                            receive.len().max(1) as u32
                        }
                        CardEffect::OnPlayGainOrExchangeAnimal {
                            gain_amount,
                            pay_amount,
                            ..
                        } => (*gain_amount).max(*pay_amount),
                        // A140: the amount is read from the public
                        // accumulations at resolution time, not fixed here.
                        // A137: one item moves from the paired space, so the
                        // per-effect ceiling is the single unit.
                        // Chapter 1 round-start cards: no direct resource amount to validate
                        CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
                        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
                        | CardEffect::StartRoundPlowFieldIfHouse { .. }
                        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. }
                        | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                        | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                        | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                        | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => 1,
                        CardEffect::AfterSowGain { amount, .. }
                        | CardEffect::AfterSowGainPerDistinctCrop { amount }
                        | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount } => {
                            *amount
                        }
                        // Round-space placement (A019/A044/A047/B020/B045/D043):
                        // the payoff is per payload, so the largest payload
                        // amount bounds the sanity check; a field-tile
                        // placement pays no good and reports the neutral
                        // unit. The collection variant grants nothing new.
                        CardEffect::OnPlayPlaceAlternatingPayloads { first, second, .. } => {
                            let amount = |payload: &RoundSpacePayload| match payload {
                                RoundSpacePayload::Good { amount, .. }
                                | RoundSpacePayload::Animal { amount, .. } => *amount,
                                _ => 1,
                            };
                            amount(first).max(amount(second))
                        }
                        CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. }
                        | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { payloads, .. } => {
                            payloads
                                .iter()
                                .map(|payload| match payload {
                                    RoundSpacePayload::Good { amount, .. }
                                    | RoundSpacePayload::Animal { amount, .. } => *amount,
                                    RoundSpacePayload::FieldTile
                                    | RoundSpacePayload::Stable
                                    | RoundSpacePayload::Room
                                    | RoundSpacePayload::Marker => 1,
                                })
                                .max()
                                .unwrap_or(1)
                        }
                        // E139: the placed food amount is the chosen round
                        // offset, at most 13 (round 1 -> round 14).
                        CardEffect::OnPlayPlaceFoodOnChosenFutureRound => 13,
                        CardEffect::StartRoundCollectOwnRoundSpace => 1,
                        CardEffect::AfterRenovationInRounds { goods, points, .. }
                        | CardEffect::OnPlayGainInRounds { goods, points, .. }
                        | CardEffect::StartRoundGainInRounds { goods, points, .. }
                        | CardEffect::AfterWorkerGainInRounds { goods, points, .. } => goods
                            .iter()
                            .map(|(_, a)| *a)
                            .max()
                            .unwrap_or(0)
                            .max(*points),
                        // A120 レンガ大工 / D111 内装業者: the scheduled payload pays per round,
                        // so the per-round payload amount bounds the check.
                        CardEffect::AfterRenovationPlaceOnRoundSpaces { amount, .. }
                        | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
                            amount, ..
                        } => *amount,
                        // Special breed: the grain cost is a payment, not a
                        // grant; bound it like any other amount (0 is valid
                        // for D167 純血種の育成者, so map to a neutral 1).
                        CardEffect::SpecialBreed { grain, .. } => (*grain).clamp(1, 30),
                        CardEffect::NonHarvestRoundEndChooseExchange { options } => options
                            .iter()
                            .map(|(_, _, _, receive)| *receive)
                            .max()
                            .unwrap_or(1)
                            .clamp(1, 30),
                        CardEffect::NonHarvestRoundEndBakeBread
                        | CardEffect::NonHarvestRoundEndFoodDebt => 1,
                        // A041 キッチンスライサー: two goods are granted per
                        // upgrade; the larger printed amount bounds the check.
                        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                            (*wood).max(*vegetable)
                        }
                        CardEffect::OnPlayPlowField { .. } => 1,
                        // B132: no good-amount to validate (points only)
                        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | CardEffect::AfterWorkerSpaceBakeBread { .. } => 1,
                        CardEffect::AfterWorkerGainPerNewAnimal { amount, .. }
                        | CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
                            amount, ..
                        } => *amount,
                        // A095 釣り師: the granted action grants no good by
                        // itself, so the resource-amount sanity check has
                        // nothing to measure and reports the neutral unit.
                        CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                            ..
                        }
                        // A115 森林官: the granted sow grants no good either;
                        // the same neutral unit applies.
                        | CardEffect::AfterWorkerSpaceSowOneField { .. } => 1,
                        CardEffect::HarvestFeedingGain { amount, .. }
                        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { amount, .. }
                        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestFeedingGainIfHouse { clay_amount, stone_amount, .. } => (*clay_amount).max(*stone_amount),
                        CardEffect::HarvestFeedingOptionalExchange { options, .. } => options
                            .iter()
                            .map(|option| {
                                option.receive_food
                                    + option.receive_points.max(0) as u32
                                    + if option.receive_animal { 1 } else { 0 }
                            })
                            .max()
                            .unwrap_or(1),
                        CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                            amount,
                            ..
                        } => *amount,
                        // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
                        // C103/E102) and the work-phase-start card (A076): fixed printed
                        // amounts, so the sanity check reports them directly.
                        CardEffect::StartRoundGainIfStoneStock {
                            amount,
                            round14_amount,
                            ..
                        } => (*amount).max(*round14_amount),
                        CardEffect::StartRoundGainIfStoneSpaceRevealed { amount, .. } => *amount,
                        CardEffect::StartRoundGainIfReedBedReceivedReed { amount, .. } => *amount,
                        CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => *wood_cost,
                        CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
                            offers.iter().map(|o| o.gain_amount).max().unwrap_or(1)
                        }
                        CardEffect::StartRoundChooseExchange { options } => options
                            .iter()
                            .flat_map(|o| o.receive.iter())
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1),
                        CardEffect::StartRoundBuyGoodForFamilyFood { .. } => 1,
                        CardEffect::WorkPhaseStartOptionalExchange { give_amount, .. } => {
                            *give_amount
                        }
                        CardEffect::BeforeBakeBreadOptionalExchange { receive_amount, .. }
                        | CardEffect::AfterBakeBreadOptionalExchange { receive_amount, .. } => {
                            *receive_amount
                        }
                        CardEffect::WorkPhaseStartGain { amount, .. } => *amount,
                        CardEffect::WorkPhaseStartGainPointsIfResources { points, .. } => *points,
                        // E099: bonus points are not a supply resource; the
                        // printed 1 point still bounds the value used here.
                        CardEffect::AfterHarvestGainPointsIfHouse { points, .. } => *points,
                        CardEffect::OnPlayPlaceOnCard { amount, .. }
                        | CardEffect::AfterWorkerPlaceOnCard { amount, .. }
                        | CardEffect::AfterWorkerGainFromCard { amount, .. }
                        | CardEffect::AfterRenovationRestockCard {
                            refill_to: amount, ..
                        }
                        | CardEffect::StartRoundGainFromCard { amount, .. }
                        | CardEffect::AfterHarvestPlaceOnCard { amount, .. }
                        | CardEffect::OnPlayPlaceFieldTilesOnCard { amount }
                        | CardEffect::AfterWorkerPlowExtraFromCard { max: amount, .. }
                        | CardEffect::OnPlayPlaceFencesOnCard { amount }
                        | CardEffect::BuildFenceFreeFromCard { max: amount, .. }
                        | CardEffect::StartRoundCardChoice {
                            food_move_amount: amount,
                            ..
                        }
                        | CardEffect::AfterCardPlayGainFromCard { amount, .. }
                        | CardEffect::AfterMajorImprovementPlaceOnCard { amount, .. }
                        | CardEffect::AfterAnyWorkerPlaceOnCard { amount, .. }
                        | CardEffect::MajorImprovementFreeFromCard {
                            food_amount: amount,
                        }
                        | CardEffect::AfterRoomBuildPlaceOnCard { amount, .. }
                        | CardEffect::BeforeCookingImprovementMoveFromCard { max: amount }
                        | CardEffect::AfterAnyImprovementPlaceOnCard { amount, .. }
                        | CardEffect::PlowField { amount, .. }
                        | CardEffect::AfterImprovementGain { amount, .. }
                        | CardEffect::AfterFenceBuildStable { amount, .. } => *amount,
                        CardEffect::AfterImprovementChooseGain { options } => {
                            options.iter().map(|(_, a)| *a).max().unwrap_or(0)
                        }
                        CardEffect::AfterFencePlaceSheepOnLargePasture { amount, .. }
                        | CardEffect::AfterFenceNewPastureGain { amount, .. }
                        | CardEffect::AfterStableBuiltGainFood { amount, .. }
                        | CardEffect::AfterTurnMultipleStablesGainAnimal { amount, .. } => *amount,
                        CardEffect::AfterFenceBuildExchange {
                            food_amount,
                            points,
                            ..
                        } => (*food_amount).saturating_add((*points).max(0) as u32),
                        CardEffect::AfterStableOrdinalGain { .. } => 1,
                        CardEffect::HarvestFieldOptionalAddCrop { rule } => {
                            u32::from(rule.amount_per_field) * u32::from(rule.max_fields)
                        }
                        CardEffect::OtherPlayerReactionCard { .. } => 1,
                        CardEffect::SkipNextHarvest
                        | CardEffect::ReplantLastCropAfterHarvest
                        | CardEffect::StableFertilizerExtraHarvest => 1,
                        CardEffect::SowYieldDelta { delta } => delta.unsigned_abs(),
                        CardEffect::OtherPlayerInterruptCard { .. } => 1,
                        CardEffect::OnPlayGainPerRemainingRound {
                            amount,
                            bonus_points,
                            ..
                        } => (*amount).max(*bonus_points),
                        CardEffect::AfterOccupationPlayOrderReward { rewards } => {
                            if rewards.is_empty()
                                || rewards.iter().any(|reward| match reward {
                                    OccupationOrderReward::Gain { amount, .. }
                                    | OccupationOrderReward::PlowField { amount } => {
                                        *amount == 0 || *amount > 30
                                    }
                                })
                            {
                                0
                            } else {
                                1
                            }
                        }
                        CardEffect::OnPlayReturnStablesForGood {
                            amount_per_stable, ..
                        } => *amount_per_stable,
                        CardEffect::OnPlayGainBySpace {
                            on_space_amount,
                            other_amount,
                            ..
                        } => (*on_space_amount).max(*other_amount),
                        CardEffect::CardEmptyTrigger { .. }
                        | CardEffect::CardThresholdTrigger { .. }
                        | CardEffect::EndGameScoreFromCard { .. }
                        | CardEffect::OnPlayOccupationGainAllFromCard { .. }
                        | CardEffect::FeedingPhaseGainFromCard { .. }
                        | CardEffect::FeedingPhaseGainPerCardCounter { .. }
                        | CardEffect::GrowFamilyNoRoom
                        | CardEffect::MoveAllCardCounterToSupply { .. }
                        | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                        | CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. }
                        | CardEffect::HarvestStartBasketCarrierPurchase { .. }
                        | CardEffect::EndScoringGainVegetablesByCardSets => 1,
                        CardEffect::Anytime(_) => 1,
                        // C113 冬場の管理人: the purchased amount bounds the
                        // gain; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalExchange { gain_amount, .. } => {
                            *gain_amount
                        }
                        // CardStackLoad places tokens on the card instead of
                        // granting them; the token count bounds the sanity
                        // check the same way a grant amount would.
                        CardEffect::CardStackLoad { tokens } => tokens.len().max(1) as u32,
                    };
                    amount == 0 || amount > 30
                })
                || card.effects.iter().any(|effect| {
                    matches!(effect, CardEffect::OnPlayGainPerStored { divisor: 0, .. })
                        || match effect {
                            CardEffect::Prerequisite {
                                rule: CardRequirement::RoundIn(filter),
                            }
                            | CardEffect::AfterRenovationInRounds { rounds: filter, .. }
                            | CardEffect::OnPlayGainInRounds { rounds: filter, .. }
                            | CardEffect::StartRoundGainInRounds { rounds: filter, .. }
                            | CardEffect::AfterWorkerGainInRounds { rounds: filter, .. } => {
                                filter.validate().is_err()
                            }
                            _ => false,
                        }
                        || matches!(
                            effect,
                            CardEffect::AfterWorkerOptionalExchange {
                                receive_amount: 0,
                                ..
                            }
                        )
                        || matches!(
                            effect,
                            CardEffect::HarvestFieldGain {
                                rule: HarvestFieldRule::Animals { sheep_per: 0, .. }
                                    | HarvestFieldRule::Animals { cattle_per: 0, .. },
                                ..
                            }
                        )
                })
            {
                return Err("unsupported card cost, points, or effect".into());
            }
        }
        for card in &self.definitions {
            // Parse effects to find prerequisite guards for each effect.
            // A consecutive run of player-count prerequisites
            // (MinimumPlayers/MaximumPlayers) guards every following effect
            // UP TO the next player-count run or the end of the list. A
            // trailing run with no following effect is a whole-card
            // requirement. Non-player prerequisites (occupation/animal/field
            // counts) guard only the immediately following effect and are
            // evaluated at play time, not here.
            let Some(strict_err) = players_guarded_effects_valid(&card.id, &card.effects, players)
            else {
                continue;
            };
            return Err(strict_err);
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let count = self.definitions.iter().filter(|c| c.kind == kind).count();
            // Minimum: one complete 7-card hand of each kind per player.
            // The 2-player verified preset (16 occ / 19 minor >= 14) meets the full
            // 7*players requirement. 3-4 player catalogs must have sufficient cards
            // to deal full hands; if they don't, the deck is invalid without new
            // card implementations (P1-2 scope excludes adding cards).
            if count < 7 * players {
                return Err(
                    "implemented card set needs at least seven cards of each kind per player"
                        .into(),
                );
            }
        }
        Ok(())
    }

    /// Project this card set to a specific player count, exactly once, at a
    /// game entry point (PR #368 close verdict: 人数投影を全ゲーム入口で固定し
    /// 未投影セットを拒否).
    ///
    /// A consecutive run of player-count prerequisites guards every following
    /// effect up to the next player-count run or the end of the list, and a
    /// trailing run is a whole-card requirement — the same grammar
    /// `CardSet::validate` enforces. Effects guarded for a different player
    /// count are removed. A card that originally had effects but would lose
    /// ALL of them for this player count is not playable here: the set is
    /// unprojectable and rejected rather than silently kept as a dead card
    /// (raw A155 in a 2-player game is the motivating case).
    ///
    /// The projection is idempotent: a set already projected for its player
    /// count (the verified 2-player preset, the v5 save fixtures, every
    /// `card_set_for_game` set) has no unsatisfied guards and passes through
    /// unchanged, so content hashes and recorded replays are preserved.
    pub fn projected_for_players(&self, players: usize) -> Result<CardSet, String> {
        let mut definitions = Vec::with_capacity(self.definitions.len());
        for card in &self.definitions {
            let effects = project_effects_for_players(&card.effects, players);
            if !card.effects.is_empty() && effects.is_empty() {
                return Err(format!(
                    "card {} has no active effects at {players} players",
                    card.id
                ));
            }
            definitions.push(CardDefinition {
                use_limit: card.use_limit,
                id: card.id.clone(),
                kind: card.kind,
                cost: card.cost.clone(),
                points: card.points,
                effects,
                // Preserve the printed pass-left destination: projection only
                // filters effects by player count, it never changes where the
                // card goes after play.
                post_play: card.post_play,
            });
        }
        Ok(CardSet { definitions })
    }
}

/// Whether a player-count requirement player guard is satisfied for `players`.
fn players_guard_satisfied(rule: &CardRequirement, players: usize) -> bool {
    match rule {
        CardRequirement::MinimumPlayers(min) => *min != 0 && usize::from(*min) <= players,
        CardRequirement::MaximumPlayers(max) => *max != 0 && usize::from(*max) >= players,
        _ => true,
    }
}

/// One segment of the player-count guard grammar: a consecutive run of
/// MinimumPlayers/MaximumPlayers prerequisites (`guards`) plus everything that
/// run covers (`covered`): every following effect up to the next player-count
/// run or the end of the list, including non-player play-time prerequisites
/// that stay attached to the effect they precede. The leading segment before
/// any player-count prerequisite has no guards.
#[derive(Default)]
struct PlayerGuardSegment {
    guards: Vec<CardEffect>,
    covered: Vec<CardEffect>,
}

impl PlayerGuardSegment {
    fn has_player_guard(&self) -> bool {
        !self.guards.is_empty()
    }

    fn guards_satisfied(&self, players: usize) -> bool {
        self.guards.iter().all(|effect| match effect {
            CardEffect::Prerequisite { rule } => players_guard_satisfied(rule, players),
            _ => true,
        })
    }

    fn regular_effect_count(&self) -> usize {
        self.covered
            .iter()
            .filter(|effect| !matches!(effect, CardEffect::Prerequisite { .. }))
            .count()
    }
}

/// Segment a card's effect list into player-count guard runs: consecutive
/// player-count prerequisites merge into one run, and a run ends at the next
/// player-count prerequisite once it has covered at least one effect.
fn player_guard_segments(effects: &[CardEffect]) -> Vec<PlayerGuardSegment> {
    let is_player_guard = |rule: &CardRequirement| {
        matches!(
            rule,
            CardRequirement::MinimumPlayers(_) | CardRequirement::MaximumPlayers(_)
        )
    };
    let mut segments: Vec<PlayerGuardSegment> = Vec::new();
    let mut current = PlayerGuardSegment {
        guards: Vec::new(),
        covered: Vec::new(),
    };
    for effect in effects {
        if let CardEffect::Prerequisite { rule } = effect {
            if is_player_guard(rule) {
                if !current.covered.is_empty() {
                    segments.push(std::mem::take(&mut current));
                }
                current.guards.push(effect.clone());
                continue;
            }
            // Non-player prerequisite: play-time guard on the next effect;
            // stays with the effect it precedes.
            current.covered.push(effect.clone());
            continue;
        }
        current.covered.push(effect.clone());
    }
    segments.push(current);
    segments
}

/// Strict player-count guard check for `CardSet::validate` (PR #368 close
/// verdict: 人数投影を全ゲーム入口で固定し未投影セットを拒否). A set handed to
/// a game entry is projected by [`CardSet::projected_for_players`] first, so
/// an unsatisfied player-count guard at validation time means an unprojected
/// (raw) set reached validation and must be rejected instead of being treated
/// as validated.
///
/// Grammar, shared with the entry projection: a consecutive run of
/// MinimumPlayers/MaximumPlayers prerequisites guards every following effect
/// up to the next player-count run or the end of the list; effects before the
/// first player-count run are unguarded; a trailing run with no following
/// regular effect is a whole-card requirement. Non-player prerequisites are
/// play-time checks on the effect they precede and are ignored here.
fn players_guarded_effects_valid(
    card_id: &str,
    effects: &[CardEffect],
    players: usize,
) -> Option<String> {
    for segment in player_guard_segments(effects) {
        if !segment.has_player_guard() || segment.guards_satisfied(players) {
            continue;
        }
        if segment.regular_effect_count() > 0 {
            return Some(format!(
                "card {card_id} carries an effect guarded for a different player count"
            ));
        }
        return Some(format!(
            "card {card_id} is not eligible for this player count"
        ));
    }
    None
}

/// Project a card's effects to `players` with the shared guard grammar
/// (PR #368: every game entry projects exactly once). A run whose guards are
/// unsatisfied loses its covered effects together with the run itself;
/// satisfied runs stay in place, so the projection is idempotent on sets that
/// were already projected (the verified 2-player preset, v5 save fixtures,
/// `card_set_for_game` output). A trailing run covering no effect is a
/// whole-card requirement: it is kept so [`CardSet::validate`] rejects the
/// set instead of silently stripping the requirement.
pub(crate) fn project_effects_for_players(
    effects: &[CardEffect],
    players: usize,
) -> Vec<CardEffect> {
    let mut result: Vec<CardEffect> = Vec::with_capacity(effects.len());
    for segment in player_guard_segments(effects) {
        let keep = !segment.has_player_guard()
            || segment.guards_satisfied(players)
            || segment.regular_effect_count() == 0;
        if keep {
            result.extend(segment.guards);
            result.extend(segment.covered);
        }
    }
    result
}

/// Private: must never be serialized into a player's Observation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardState {
    pub hands: Vec<Vec<String>>,
    pub undealt: Vec<String>,
    /// Unplayed cards removed from each player's hand, in discard order.
    /// Omit the empty zone so legacy v5 saves and state hashes are unchanged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub discarded: BTreeMap<usize, Vec<String>>,
}

impl CardState {
    pub fn discarded_for(&self, player: usize) -> &[String] {
        self.discarded
            .get(&player)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn discard_counts(&self) -> Vec<usize> {
        if self.discarded.is_empty() {
            return Vec::new();
        }
        (0..self.hands.len())
            .map(|player| self.discarded_for(player).len())
            .collect()
    }

    pub fn deal(set: &CardSet, seed: u64, players: usize) -> Self {
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xA5E1_9C32_76D4_50BF);
        let mut hands = vec![Vec::new(); players];
        let mut undealt = Vec::new();
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind)
                .map(|c| c.id.clone())
                .collect::<Vec<_>>();
            pool.shuffle(&mut rng);
            for hand in &mut hands {
                for _ in 0..7.min(pool.len()) {
                    hand.push(pool.pop().expect("checked length"));
                }
            }
            undealt.extend(pool);
        }
        Self {
            hands,
            undealt,
            ..Self::default()
        }
    }

    /// Build a card state from explicit, fully specified starting hands.
    ///
    /// This is the M11 draft-to-game bridge (#104): it never re-shuffles or
    /// deals randomly. Every card id must already exist in `set`, appear at
    /// most once across all seats, and each seat must hold exactly seven
    /// occupations and seven minor improvements. Cards that no seat was given
    /// become `undealt`, so the usual "every implemented card has exactly one
    /// location" invariant still holds.
    pub fn from_hands(set: &CardSet, hands: &[Vec<String>]) -> Result<Self, String> {
        if !set.enabled() {
            return Err("cannot seed hands from an empty card set".into());
        }
        if hands.is_empty() {
            return Err("at least one seat is required".into());
        }
        let mut seen = BTreeSet::new();
        for (seat, hand) in hands.iter().enumerate() {
            for id in hand {
                let definition = set
                    .definition(id)
                    .ok_or_else(|| format!("seat {seat} was given unknown card {id}"))?;
                if !seen.insert(id.clone()) {
                    return Err(format!("starting card {id} appears more than once"));
                }
                let _ = definition;
            }
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                if count != 7 {
                    return Err(format!(
                        "seat {seat} must start with seven {}, got {count}",
                        match kind {
                            CardKind::Occupation => "occupations",
                            CardKind::MinorImprovement => "minor improvements",
                        }
                    ));
                }
            }
        }
        let undealt = set
            .definitions
            .iter()
            .filter(|card| !seen.contains(&card.id))
            .map(|card| card.id.clone())
            .collect();
        Ok(Self {
            hands: hands.to_vec(),
            undealt,
            ..Self::default()
        })
    }

    /// In-game location validation: every implemented card ID occupies exactly
    /// one zone (undealt, hand, played area, or discard), with no duplicates and no
    /// orphans. This is the invariant every card move must preserve, so it
    /// holds for the whole game — including positions where cards changed hands
    /// or were acquired after the initial deal.
    pub fn validate_location_invariant(
        &self,
        set: &CardSet,
        players: &[Player],
    ) -> Result<(), String> {
        if self.hands.len() != players.len() {
            return Err("card hand count mismatch".into());
        }
        for (&seat, discarded) in &self.discarded {
            if discarded.is_empty() || players.get(seat).is_none_or(|p| !p.has_discarded_from_hand)
            {
                return Err("discard zone must belong to a player with discard history".into());
            }
        }
        let mut all = BTreeSet::new();
        for id in self
            .undealt
            .iter()
            .chain(self.hands.iter().flatten())
            .chain(players.iter().flat_map(|player| player.played_cards.iter()))
            .chain(self.discarded.values().flatten())
        {
            if set.definition(id).is_none() || !all.insert(id.as_str()) {
                return Err("card missing, duplicate or unknown".into());
            }
        }
        if all.len() != set.definitions.len() {
            return Err("card partition is missing an implemented card".into());
        }
        Ok(())
    }

    /// Initial distribution validation: each player starts with exactly seven
    /// occupations and seven minor improvements across hand + played area.
    ///
    /// This is a *setup* property, not a running invariant: once play begins,
    /// cards change hands and can be acquired, so the per-player 7+7 count stops
    /// holding by design. Enforce it at deal/setup time only.
    pub fn validate_initial_distribution(
        &self,
        set: &CardSet,
        players: &[Player],
    ) -> Result<(), String> {
        if self.hands.len() != players.len() {
            return Err("card hand count mismatch".into());
        }
        if !self.discarded.is_empty() {
            return Err("initial card distribution cannot include discards".into());
        }
        for (hand, player) in self.hands.iter().zip(players) {
            let own = hand.iter().chain(player.played_cards.iter());
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                let count = own
                    .clone()
                    .filter(|id| set.definition(id).is_some_and(|c| c.kind == kind))
                    .count();
                if count != if set.enabled() { 7 } else { 0 } {
                    return Err("player has incorrect original card allocation".into());
                }
            }
        }
        Ok(())
    }

    /// Card score invariant: a player's cached `card_points` equals the sum of
    /// the points printed on the cards in their played area.
    pub fn validate_card_points(&self, set: &CardSet, players: &[Player]) -> Result<(), String> {
        for (_hand, player) in self.hands.iter().zip(players) {
            let points: i32 = player
                .played_cards
                .iter()
                .filter_map(|id| set.definition(id))
                .map(|card| card.points)
                .sum();
            if points != player.card_points {
                return Err("card score mismatch".into());
            }
        }
        Ok(())
    }

    /// Running-position validation: location partition + card score. Use this
    /// for any state reached by play; it does not assume the initial 7+7 deal.
    pub fn validate_in_game(&self, set: &CardSet, players: &[Player]) -> Result<(), String> {
        self.validate_location_invariant(set, players)?;
        self.validate_card_points(set, players)
    }

    /// Full validation: the running invariants plus the initial-distribution
    /// count. Keep this for setup/deal state; in-game callers use
    /// [`Self::validate_in_game`], because a transfer or a newly acquired card
    /// legitimately breaks the per-player 7+7 count.
    pub fn validate(&self, set: &CardSet, players: &[Player]) -> Result<(), String> {
        self.validate_location_invariant(set, players)?;
        self.validate_initial_distribution(set, players)?;
        self.validate_card_points(set, players)
    }
}

/// Verify card affordability using aggregate costs (including occupation fees).
pub(crate) fn card_costs(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    round: Option<u8>,
) -> Option<std::collections::BTreeMap<Good, u32>> {
    // Discounts apply to the total, which can exceed u32 before discounting.
    let mut amounts = std::collections::BTreeMap::<Good, u64>::new();
    for &(good, amount) in &card.cost {
        let total = amounts.entry(good).or_default();
        *total = total.checked_add(u64::from(amount))?;
    }
    for effect in &card.effects {
        let (goods, multiplier) = match effect {
            CardEffect::AdditionalPlayCostInRounds { rounds, goods } if rounds.matches(round?) => {
                (goods, 1)
            }
            CardEffect::PlayCostPerFamilyMember { goods } => (goods, u64::from(player.family)),
            _ => continue,
        };
        for &(good, amount) in goods {
            let total = amounts.entry(good).or_default();
            *total = total.checked_add(u64::from(amount).checked_mul(multiplier)?)?;
        }
    }
    if card.kind == CardKind::MinorImprovement {
        let clay_discount = if player.played_cards.iter().any(|id| id == "C122") {
            1
        } else {
            0
        };
        for (good, discount) in [
            (Good::Wood, player.improvement_wood_discount),
            (Good::Clay, clay_discount),
            (Good::Stone, player.stone_cost_discount),
        ] {
            if let Some(total) = amounts.get_mut(&good) {
                *total = total.saturating_sub(u64::from(discount));
            }
        }
    }
    let food = amounts.entry(Good::Food).or_default();
    *food = food.checked_add(u64::from(extra_food))?;
    amounts
        .into_iter()
        .map(|(good, total)| Some((good, u32::try_from(total).ok()?)))
        .collect()
}

pub(crate) fn payable_costs_with_plan(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    round: Option<u8>,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<std::collections::BTreeMap<Good, u32>, String> {
    let scope = match card.kind {
        CardKind::MinorImprovement => crate::model::CostSubstitutionScope::ImprovementCost,
        CardKind::Occupation => crate::model::CostSubstitutionScope::OccupationCost,
    };
    let costs = card_costs(card, player, extra_food, round)
        .ok_or_else(|| "cannot pay card costs".to_string())?;
    player.resolve_cost_with_substitution_plan(scope, &costs, plan)
}

pub(crate) fn payable_costs(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    round: Option<u8>,
) -> Option<std::collections::BTreeMap<Good, u32>> {
    payable_costs_with_plan(card, player, extra_food, round, None).ok()
}

/// Raw affordability without a card set. Use `can_play` for an actual play,
/// including effects from cards already in front of the owner.
pub fn affordable(card: &CardDefinition, player: &Player, extra_food: u32) -> bool {
    payable_costs(card, player, extra_food, None).is_some()
}

/// Project an improvement's mandatory pre-payment income once. Used for
/// affordability, price choices and committing either kind of improvement.
pub(crate) fn payer_before_improvement_cost<'a>(
    definitions: &[CardDefinition],
    player: &'a Player,
) -> Result<std::borrow::Cow<'a, Player>, String> {
    use std::borrow::Cow;
    let mut payer = Cow::Borrowed(player);
    for id in &player.played_cards {
        let Some(card) = definitions.iter().find(|card| card.id == *id) else {
            continue;
        };
        for effect in &card.effects {
            if let CardEffect::Passive {
                rule: PassiveRule::BeforeImprovementCostGain { good, amount },
            } = effect
            {
                safe_gain(payer.to_mut(), *good, *amount)?;
            }
        }
    }
    Ok(payer)
}

/// Expand a [`PlayCostExpr`] into its flat list of concrete cost options for
/// `round`. Returns an empty `Vec` if a `ByRound` expression has no band
/// covering `round` (fail-closed, e.g. A020 after round 5).
pub fn expand_play_cost_expr(expr: &PlayCostExpr, round: u8) -> Vec<ResolvedPlayCostOption> {
    match expr {
        PlayCostExpr::Item { item } => {
            let mut opt = ResolvedPlayCostOption::default();
            match *item {
                PlayCostAtom::Good { good, amount } => {
                    if amount > 0 {
                        opt.goods.insert(good, amount);
                    }
                }
                PlayCostAtom::Animal { animal, amount } => {
                    if amount > 0 {
                        opt.animals.insert(animal, amount);
                    }
                }
                PlayCostAtom::ReturnStable { amount } => {
                    opt.return_stables = amount;
                }
            }
            vec![opt]
        }
        PlayCostExpr::AllOf { items } => {
            let mut acc = vec![ResolvedPlayCostOption::default()];
            for sub in items {
                let sub_opts = expand_play_cost_expr(sub, round);
                if sub_opts.is_empty() {
                    return Vec::new();
                }
                let mut next = Vec::with_capacity(acc.len().saturating_mul(sub_opts.len()));
                for base in &acc {
                    for add in &sub_opts {
                        if let Some(merged) = merge_cost_options(base, add) {
                            next.push(merged);
                        }
                    }
                }
                acc = next;
            }
            acc
        }
        PlayCostExpr::OneOf { options } => {
            let mut out = Vec::new();
            for sub in options {
                out.extend(expand_play_cost_expr(sub, round));
            }
            out
        }
        PlayCostExpr::ByRound { bands } => {
            let Some(band) = bands
                .iter()
                .find(|b| round >= b.min_round && round <= b.max_round)
            else {
                return Vec::new();
            };
            expand_play_cost_expr(&band.cost, round)
        }
    }
}

pub(crate) enum BeforeCardCostError {
    OccupationForbidden,
    GainOverflow,
}

impl From<BeforeCardCostError> for String {
    fn from(error: BeforeCardCostError) -> Self {
        match error {
            BeforeCardCostError::OccupationForbidden => "cannot play another occupation".into(),
            BeforeCardCostError::GainOverflow => "card resource overflow".into(),
        }
    }
}

fn merge_cost_options(
    a: &ResolvedPlayCostOption,
    b: &ResolvedPlayCostOption,
) -> Option<ResolvedPlayCostOption> {
    let mut out = a.clone();
    for (&good, &amount) in &b.goods {
        let entry = out.goods.entry(good).or_insert(0);
        *entry = entry.checked_add(amount)?;
    }
    for (&animal, &amount) in &b.animals {
        let entry = out.animals.entry(animal).or_insert(0);
        *entry = entry.checked_add(amount)?;
    }
    out.return_stables = out.return_stables.checked_add(b.return_stables)?;
    Some(out)
}

/// Returns whether `card` declares at least one `CardEffect::PlayCost`.
pub fn has_play_cost_expr(card: &CardDefinition) -> bool {
    card.effects
        .iter()
        .any(|e| matches!(e, CardEffect::PlayCost { .. }))
}

/// Expand all declared play-cost options for `card` in `round` (before
/// affordability filtering so option indices stay stable).
pub fn raw_card_cost_options(card: &CardDefinition, round: u8) -> Vec<ResolvedPlayCostOption> {
    let mut base = ResolvedPlayCostOption::default();
    for &(good, amount) in &card.cost {
        if amount > 0 {
            let Some(next) = base
                .goods
                .get(&good)
                .copied()
                .unwrap_or(0)
                .checked_add(amount)
            else {
                return Vec::new();
            };
            base.goods.insert(good, next);
        }
    }
    let mut acc = vec![base];
    for effect in &card.effects {
        if let CardEffect::PlayCost { expr } = effect {
            let sub_opts = expand_play_cost_expr(expr, round);
            if sub_opts.is_empty() {
                return Vec::new();
            }
            let mut next = Vec::with_capacity(acc.len().saturating_mul(sub_opts.len()));
            for b in &acc {
                for add in &sub_opts {
                    if let Some(merged) = merge_cost_options(b, add) {
                        next.push(merged);
                    }
                }
            }
            acc = next;
        }
    }
    acc
}

/// Indices of farm cells holding a stable that can be returned to supply
/// without orphaning any animals. Prefers empty unfenced stables first, then
/// stables in pastures whose animals still fit after removing one stable.
fn removable_stable_cells(player: &Player) -> Vec<usize> {
    let mut unfenced = Vec::new();
    let mut fenced = Vec::new();
    for (idx, cell) in player.farm.iter().enumerate() {
        if !cell.stable {
            continue;
        }
        match cell.tile {
            Tile::Pasture { id } => {
                if let Some(pasture) = player.pastures.iter().find(|p| p.id == id) {
                    if pasture.quantity == 0 {
                        fenced.push(idx);
                    } else {
                        let stables_in_pasture = pasture
                            .cells
                            .iter()
                            .filter(|&&c| player.farm[c].stable)
                            .count() as u32;
                        let cap_after = if stables_in_pasture > 1 {
                            (pasture.cells.len() as u32)
                                .saturating_mul(2)
                                .saturating_mul(1u32 << (stables_in_pasture - 1).min(4))
                        } else {
                            (pasture.cells.len() as u32).saturating_mul(2)
                        };
                        if pasture.quantity <= cap_after {
                            fenced.push(idx);
                        }
                    }
                }
            }
            _ => {
                if cell.stable_animal.is_none() {
                    unfenced.push(idx);
                }
            }
        }
    }
    unfenced.extend(fenced);
    unfenced
}

fn resolve_single_option_for_player(
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    raw: &ResolvedPlayCostOption,
) -> Option<ResolvedPlayCostOption> {
    let mut goods = std::collections::BTreeMap::<Good, u64>::new();
    for (&good, &amount) in &raw.goods {
        let total = goods.entry(good).or_default();
        *total = total.checked_add(u64::from(amount))?;
    }
    if card.kind == CardKind::MinorImprovement {
        for (good, discount) in [
            (Good::Wood, player.improvement_wood_discount),
            (Good::Stone, player.stone_cost_discount),
        ] {
            if let Some(total) = goods.get_mut(&good) {
                *total = total.saturating_sub(u64::from(discount));
            }
        }
    }
    if extra_food > 0 {
        let food = goods.entry(Good::Food).or_default();
        *food = food.checked_add(u64::from(extra_food))?;
    }
    let goods_u32: std::collections::BTreeMap<Good, u32> = goods
        .into_iter()
        .filter(|&(_, total)| total > 0)
        .map(|(good, total)| Some((good, u32::try_from(total).ok()?)))
        .collect::<Option<_>>()?;
    let scope = match card.kind {
        CardKind::MinorImprovement => crate::model::CostSubstitutionScope::ImprovementCost,
        CardKind::Occupation => crate::model::CostSubstitutionScope::OccupationCost,
    };
    let resolved_goods = player.resolve_cost_with_substitutions(scope, &goods_u32)?;
    for (&animal, &amount) in &raw.animals {
        if player.animal_count(animal) < amount {
            return None;
        }
    }
    if raw.return_stables > 0 && removable_stable_cells(player).len() < raw.return_stables as usize
    {
        return None;
    }
    Some(ResolvedPlayCostOption {
        goods: resolved_goods,
        animals: raw.animals.clone(),
        return_stables: raw.return_stables,
    })
}

/// Round-aware affordability check supporting both legacy `card.cost` and
/// `CardEffect::PlayCost` (`V08_PLAY_COST`).
pub fn affordable_in_round(
    card: &CardDefinition,
    player: &Player,
    round: u8,
    extra_food: u32,
) -> bool {
    if !has_play_cost_expr(card) {
        return affordable(card, player, extra_food);
    }
    raw_card_cost_options(card, round)
        .iter()
        .any(|opt| resolve_single_option_for_player(card, player, extra_food, opt).is_some())
}

fn pay_animals_from_farm(player: &mut Player, kind: Animal, count: u32) -> Result<(), String> {
    if count == 0 {
        return Ok(());
    }
    if player.animal_count(kind) < count {
        return Err(format!("not enough {kind:?} to pay card cost"));
    }
    let mut remaining = count;
    if player.pet == Some(kind) && remaining > 0 {
        player.pet = None;
        remaining -= 1;
    }
    if remaining > 0 {
        for cell in &mut player.farm {
            if cell.stable_animal == Some(kind) && remaining > 0 {
                let take_extra = remaining.min(cell.stable_extra);
                cell.stable_extra -= take_extra;
                remaining -= take_extra;
                if remaining > 0 {
                    cell.stable_animal = None;
                    remaining -= 1;
                }
            }
        }
    }
    if remaining > 0 {
        for pasture in &mut player.pastures {
            if pasture.animal == Some(kind) && remaining > 0 {
                let take = remaining.min(pasture.quantity);
                pasture.quantity -= take;
                remaining -= take;
                if pasture.quantity == 0 {
                    pasture.animal = None;
                }
            }
        }
    }
    if remaining > 0 {
        for holding in &mut player.card_animal_holdings {
            while remaining > 0 {
                if let Some(pos) = holding.animals.iter().position(|&a| a == kind) {
                    holding.animals.remove(pos);
                    remaining -= 1;
                } else {
                    break;
                }
            }
        }
    }
    if remaining > 0 {
        return Err(format!("failed to remove {kind:?} for card cost"));
    }
    Ok(())
}

fn return_stables_from_farm(player: &mut Player, count: u32) -> Result<(), String> {
    if count == 0 {
        return Ok(());
    }
    let cells = removable_stable_cells(player);
    if cells.len() < count as usize {
        return Err("cannot return required stable without orphaning animals".into());
    }
    for idx in cells.into_iter().take(count as usize) {
        player.farm[idx].stable = false;
    }
    Ok(())
}

fn pay_resolved_cost_option(
    player: &mut Player,
    opt: &ResolvedPlayCostOption,
) -> Result<(), String> {
    for (&good, &amount) in &opt.goods {
        player.supply.pay(good, amount)?;
    }
    for (&animal, &amount) in &opt.animals {
        pay_animals_from_farm(player, animal, amount)?;
    }
    return_stables_from_farm(player, opt.return_stables)?;
    Ok(())
}

/// Check ongoing play restrictions and project mandatory income without changing
/// the game. Moonshine (B003) shares this step but retains its own replacement fee.
pub(crate) fn payer_before_card_cost<'a>(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &'a Player,
    card_counters: Option<&BTreeMap<String, BTreeMap<Good, u32>>>,
) -> Result<std::borrow::Cow<'a, Player>, BeforeCardCostError> {
    use std::borrow::Cow;
    if card.kind != CardKind::Occupation {
        return Ok(Cow::Borrowed(player));
    }
    let mut food = Some(player.supply.food);
    for id in &player.played_cards {
        let Some(source) = definitions.iter().find(|def| &def.id == id) else {
            continue;
        };
        for effect in &source.effects {
            match effect {
                CardEffect::Passive {
                    rule: PassiveRule::ForbidOccupationPlay,
                } => {
                    return Err(BeforeCardCostError::OccupationForbidden);
                }
                CardEffect::Passive {
                    rule: PassiveRule::BeforeOccupationCost(rule),
                } if rule.source_card == source.id => {
                    let credit = crate::field_sow_occ_ops::total_before_pay_occupation_food(
                        std::slice::from_ref(rule),
                        &card.id,
                    );
                    food = food.and_then(|total| total.checked_add(credit));
                }
                CardEffect::Passive {
                    rule: PassiveRule::BeforeOccupationCostCopyFoodCounter,
                } => {
                    let credit = card_counters
                        .and_then(|cards| cards.get(&source.id))
                        .and_then(|goods| goods.get(&Good::Food))
                        .copied()
                        .unwrap_or_default();
                    food = food.and_then(|total| total.checked_add(credit));
                }
                _ => {}
            }
        }
    }
    let food = food.ok_or(BeforeCardCostError::GainOverflow)?;
    if food == player.supply.food {
        return Ok(Cow::Borrowed(player));
    }
    let mut payer = player.clone();
    payer.supply.food = food;
    Ok(Cow::Owned(payer))
}

/// Legality, policy detail selection and commit use the same post-payment supply.
/// The full fee still reaches the cost resolver and after-play effects.
pub(crate) fn projected_card_supply(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &Player,
    extra_food: u32,
    context: CardPlayContext<'_>,
    plan: Option<&crate::model::CostSubstitutionPlan>,
) -> Result<crate::model::Supply, String> {
    let payer = match card.kind {
        CardKind::MinorImprovement => payer_before_improvement_cost(definitions, player)?,
        CardKind::Occupation => {
            payer_before_card_cost(definitions, card, player, context.card_counters)?
        }
    };
    if card.id == "D082" {
        let animal_cost = crate::field_sow_occ_ops::AnimalPlayCost::d082_hunting_trophy();
        let can_cook = crate::field_sow_occ_ops::can_pay_animal_play_cost(
            &payer,
            &animal_cost,
            crate::field_sow_occ_ops::AnimalPaymentMode::Cook,
        );
        let can_return = crate::field_sow_occ_ops::can_pay_animal_play_cost(
            &payer,
            &animal_cost,
            crate::field_sow_occ_ops::AnimalPaymentMode::ReturnToSupply,
        );
        if !can_cook && !can_return {
            return Err("cannot pay animal play cost".into());
        }
    }
    let mut supply = payer.supply.clone();
    for (good, amount) in
        payable_costs_with_plan(card, &payer, extra_food, Some(context.round()), plan)?
    {
        supply.pay(good, amount)?;
    }
    for effect in &card.effects {
        if let CardEffect::OnPlayPayAlternativeCost { options } = effect {
            let can_pay_any = options.iter().any(|opt| {
                opt.iter()
                    .all(|(good, amount)| supply.get(*good) >= *amount)
            });
            if !can_pay_any {
                return Err("cannot pay alternative card cost".into());
            }
        }
    }
    Ok(supply)
}

pub(crate) fn remove_animals_any(
    player: &mut Player,
    kind: Animal,
    mut count: u32,
) -> Result<(), String> {
    if player.animal_count(kind) < count {
        return Err(format!("not enough {kind:?} to pay"));
    }
    if player.pet == Some(kind) && count > 0 {
        player.pet = None;
        count -= 1;
    }
    for cell in &mut player.farm {
        if count == 0 {
            break;
        }
        if cell.stable_animal == Some(kind) {
            cell.stable_animal = None;
            count -= 1;
        }
    }
    for pasture in &mut player.pastures {
        if count == 0 {
            break;
        }
        if pasture.animal == Some(kind) {
            let take = pasture.quantity.min(count);
            pasture.quantity -= take;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
            count -= take;
        }
    }
    Ok(())
}

pub(crate) fn auto_place_animals_with_capacity(
    player: &mut Player,
    kind: Animal,
    count: u32,
    definitions: &[CardDefinition],
) -> Result<(), String> {
    let plan = crate::card_events::auto_animal_plan(player, kind, count);
    if plan.discard > 0 {
        return Err(format!("no capacity for {kind:?}"));
    }
    crate::engine::place_animals(player, &plan, count, definitions)
}

pub(crate) fn sow_first_empty_field(
    player: &mut Player,
    crop: crate::model::Crop,
    max_fields: u8,
) -> Result<(), String> {
    let crop_good = match crop {
        crate::model::Crop::Grain => Good::Grain,
        crate::model::Crop::Vegetable => Good::Vegetable,
    };
    let mut planted = 0u8;
    for cell in &mut player.farm {
        if planted >= max_fields {
            break;
        }
        if matches!(cell.tile, Tile::Field { crop: None, .. }) && cell.field_stones == 0 {
            player.supply.pay(crop_good, 1)?;
            let tokens = match crop {
                crate::model::Crop::Grain => 3,
                crate::model::Crop::Vegetable => 2,
            };
            cell.tile = Tile::Field {
                crop: Some(crop),
                remaining: tokens,
            };
            planted += 1;
        }
    }
    if planted == 0 {
        return Err("no empty field available to sow".into());
    }
    Ok(())
}

pub(crate) fn has_minor_choice(card: &CardDefinition) -> bool {
    card.effects.iter().any(|e| {
        matches!(
            e,
            CardEffect::OnPlayPayAlternativeCost { .. }
                | CardEffect::OnPlayBuyAnimalWithFood { .. }
                | CardEffect::OnPlayExchangeUpTo { .. }
                | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
        )
    })
}

fn barter_animal_and_cost(idx: usize) -> Option<(Animal, u32)> {
    match idx {
        0 => Some((Animal::Sheep, 2)),
        1 => Some((Animal::Boar, 3)),
        2 => Some((Animal::Cattle, 4)),
        _ => None,
    }
}

fn decode_barter_option(option: usize, max_exchanges: u8) -> Option<Vec<(Animal, u32)>> {
    if option == 0 {
        return Some(vec![]);
    }
    if option <= 3 && max_exchanges >= 1 {
        return barter_animal_and_cost(option - 1).map(|x| vec![x]);
    }
    if max_exchanges >= 2 && (4..=12).contains(&option) {
        let first = barter_animal_and_cost((option - 4) / 3)?;
        let second = barter_animal_and_cost((option - 4) % 3)?;
        return Some(vec![first, second]);
    }
    None
}

fn pay_building_resources(supply: &mut crate::model::Supply, mut total: u32) -> Result<(), String> {
    let available: u32 = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
        .iter()
        .map(|g| supply.get(*g))
        .sum();
    if available < total {
        return Err("not enough building resources".into());
    }
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        if total == 0 {
            break;
        }
        let take = supply.get(good).min(total);
        if take > 0 {
            supply.pay(good, take)?;
            total -= take;
        }
    }
    Ok(())
}

pub(crate) fn validate_minor_choice(
    card: &CardDefinition,
    player: &Player,
    option: usize,
) -> Result<(), String> {
    for effect in &card.effects {
        match effect {
            CardEffect::OnPlayPayAlternativeCost { options } => {
                let opt = options
                    .get(option)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                if !opt
                    .iter()
                    .all(|(good, amount)| player.supply.get(*good) >= *amount)
                {
                    return Err("cannot pay chosen alternative cost".into());
                }
                return Ok(());
            }
            CardEffect::OnPlayBuyAnimalWithFood { options } => {
                if option > options.len() {
                    return Err("on-play choice index out of range".into());
                }
                if option > 0 {
                    let (animal, food_cost) = options[option - 1];
                    if player.supply.food < food_cost {
                        return Err("not enough food to buy animal".into());
                    }
                    let plan = crate::card_events::auto_animal_plan(player, animal, 1);
                    if plan.discard > 0 {
                        return Err("no capacity for chosen animal".into());
                    }
                }
                return Ok(());
            }
            CardEffect::OnPlayExchangeUpTo {
                give, max_amount, ..
            } => {
                if option > *max_amount as usize {
                    return Err("on-play choice index out of range".into());
                }
                if player.supply.get(*give) < option as u32 {
                    return Err("not enough resources to exchange".into());
                }
                return Ok(());
            }
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                let trades = decode_barter_option(option, *max_exchanges)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                let total_cost: u32 = trades.iter().map(|(_, c)| *c).sum();
                let available: u32 = [Good::Wood, Good::Clay, Good::Reed, Good::Stone]
                    .iter()
                    .map(|g| player.supply.get(*g))
                    .sum();
                if available < total_cost {
                    return Err("not enough building resources for barter".into());
                }
                return Ok(());
            }
            _ => {}
        }
    }
    Err("card does not offer an on-play choice".into())
}

pub(crate) fn apply_minor_choice(
    definitions: &[CardDefinition],
    card: &CardDefinition,
    player: &mut Player,
    option: usize,
) -> Result<(), String> {
    for effect in &card.effects {
        match effect {
            CardEffect::OnPlayPayAlternativeCost { options } => {
                let opt = options
                    .get(option)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                for (good, amount) in opt {
                    player.supply.pay(*good, *amount)?;
                }
                return Ok(());
            }
            CardEffect::OnPlayBuyAnimalWithFood { options } => {
                if option > 0 {
                    let (animal, food_cost) = options[option - 1];
                    player.supply.pay(Good::Food, food_cost)?;
                    auto_place_animals_with_capacity(player, animal, 1, definitions)?;
                }
                return Ok(());
            }
            CardEffect::OnPlayExchangeUpTo {
                give,
                receive,
                max_amount,
            } => {
                let n = (option as u32).min(*max_amount);
                player.supply.pay(*give, n)?;
                safe_gain(player, *receive, n)?;
                return Ok(());
            }
            CardEffect::OnPlayBarterBuildingResourcesForAnimals { max_exchanges } => {
                let trades = decode_barter_option(option, *max_exchanges)
                    .ok_or_else(|| "on-play choice index out of range".to_string())?;
                for (animal, cost) in trades {
                    pay_building_resources(&mut player.supply, cost)?;
                    auto_place_animals_with_capacity(player, animal, 1, definitions)?;
                }
                return Ok(());
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn occupation_count(set: &CardSet, player: &Player) -> usize {
    player
        .played_cards
        .iter()
        .filter(|id| {
            set.definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .count()
}

/// Count completed harvests strictly before `round`.
/// Uses `HARVEST_ROUNDS` from the model, so round 8 has harvests 4 and 7
/// completed (count 2), round 11 has 4, 7, 9 (count 3), etc.
pub(crate) fn completed_harvest_count(round: u8) -> u32 {
    crate::model::HARVEST_ROUNDS
        .iter()
        .filter(|&&harvest_round| harvest_round < round)
        .count() as u32
}

/// Count clay rooms (rooms in clay or stone house).
pub(crate) fn clay_room_count(player: &Player) -> usize {
    if matches!(player.house, House::Clay | House::Stone) {
        player.rooms()
    } else {
        0
    }
}

/// Count major improvements in the bottom row of the major-improvement supply board.
///
/// The five printed slots are shared with
/// `MajorViaMinorScope::SupplyBoardBottomRow` (Lookout Revised Edition rules, p. 2).
pub(crate) fn major_improvements_bottom_row(player: &Player) -> usize {
    player
        .improvements
        .iter()
        .filter(|imp| SUPPLY_BOARD_BOTTOM_ROW_MAJORS.contains(imp))
        .count()
}

/// Count sown fields: fields with a crop planted, plus fields carrying C006
/// stones (`field_stones > 0`) that count as cultivated until the field phase
/// reset harvests the stones.
pub(crate) fn sown_field_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| {
            matches!(cell.tile, Tile::Field { crop: Some(_), .. }) || cell.field_stones > 0
        })
        .count()
        + player
            .card_fields
            .iter()
            .map(|cf| cf.sown_slots())
            .sum::<usize>()
}

/// Count farm fields and virtual field slots with at least one of this crop.
pub(crate) fn growing_crop_field_count(player: &Player, crop: Crop) -> u32 {
    let farm = player.farm.iter().filter(|cell| {
        matches!(cell.tile, Tile::Field { crop: Some(grown), remaining: 1.. } if grown == crop)
    }).count();
    let card = player
        .card_fields
        .iter()
        .flat_map(|field| field.slots.iter().flatten())
        .filter(|planting| planting.remaining > 0 && planting.crop.as_crop() == Some(crop))
        .count();
    (farm + card) as u32
}

/// B038 建設予定地 (Future Building Site): while the card is in play, an unused
/// farm space that touches a room cannot be used until every OTHER farm space
/// is used (a stable counts as used, matching the scoring `unused` category).
pub fn future_site_locked(p: &Player, i: usize) -> bool {
    if !p.future_building_site || i >= crate::model::FARM_CELLS {
        return false;
    }
    if !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return false;
    }
    let touches_room = crate::model::neighbors(i)
        .iter()
        .any(|&j| matches!(p.farm[j].tile, Tile::Room));
    if !touches_room {
        return false;
    }
    // Locked while any other farm space is still unused.
    p.farm
        .iter()
        .enumerate()
        .any(|(j, cell)| j != i && matches!(cell.tile, Tile::Empty) && !cell.stable)
}

pub(crate) fn unused_farm_spaces(p: &Player) -> usize {
    p.farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Empty) && !cell.stable)
        .count()
}

pub(crate) fn unused_scoring_spaces(p: &Player) -> usize {
    p.farm
        .iter()
        .enumerate()
        .filter(|(i, cell)| {
            matches!(cell.tile, Tile::Empty) && !cell.stable && !future_site_score_exempt(p, *i)
        })
        .count()
}

/// B038 scoring helper: an unused space adjacent to the house counts as used
/// (so it is not penalised in the scoring `unused` category) once every OTHER
/// farm space is used.
pub fn future_site_score_exempt(p: &Player, i: usize) -> bool {
    if !p.future_building_site || i >= crate::model::FARM_CELLS {
        return false;
    }
    if !matches!(p.farm[i].tile, Tile::Empty) || p.farm[i].stable {
        return false;
    }
    let touches_room = crate::model::neighbors(i)
        .iter()
        .any(|&j| matches!(p.farm[j].tile, Tile::Room));
    if !touches_room {
        return false;
    }
    // Exempt only when no OTHER farm space is unused.
    !p.farm
        .iter()
        .enumerate()
        .any(|(j, cell)| j != i && matches!(cell.tile, Tile::Empty) && !cell.stable)
}

/// Check if a player can play a card (costs and prerequisites).
/// Accommodate one gained animal on the farm: the granting card's own holding
/// space first (its slot accepts the species), then a pasture with room, then
/// an empty unfenced stable, then the pet slot. When nothing can take it the
/// animal is not gained. Deterministic order keeps replays and the content
/// hash stable; the player-facing order choice belongs to the placement
/// decision API, not to an on-play gain.
fn accommodate_one_animal(player: &mut Player, card_id: &str, animal: Animal, set: &CardSet) {
    let definitions = &set.definitions;
    if crate::card_animal_hold::place(player, card_id, animal, definitions).is_ok() {
        return;
    }
    let pasture_id = player
        .pastures
        .iter()
        .find(|pasture| {
            (pasture.animal.is_none() || pasture.animal == Some(animal))
                && pasture.quantity < player.pasture_capacity(pasture)
        })
        .map(|pasture| pasture.id);
    if let Some(id) = pasture_id {
        let pasture = player
            .pastures
            .iter_mut()
            .find(|pasture| pasture.id == id)
            .expect("pasture found above");
        pasture.animal = Some(animal);
        pasture.quantity += 1;
        return;
    }
    let stable = (0..crate::model::FARM_CELLS).find(|&i| {
        player.farm[i].stable
            && matches!(player.farm[i].tile, Tile::Empty)
            && player.farm[i].stable_animal.is_none()
    });
    if let Some(index) = stable {
        player.farm[index].stable_animal = Some(animal);
        return;
    }
    if player.pet.is_none() {
        player.pet = Some(animal);
    }
}

/// Board information needed to evaluate a card play. Standalone card helpers
/// have no worker positions and cannot certify a board-dependent requirement.
#[derive(Clone, Copy)]
pub(crate) struct CardPlayContext<'a> {
    round: u8,
    worker_spaces: Option<&'a BTreeSet<Space>>,
    player_count: Option<usize>,
    card_counters: Option<&'a BTreeMap<String, BTreeMap<Good, u32>>>,
}

impl<'a> CardPlayContext<'a> {
    fn without_board(round: u8) -> Self {
        Self::with_worker_spaces(round, None)
    }

    pub(crate) fn with_worker_spaces(
        round: u8,
        worker_spaces: Option<&'a BTreeSet<Space>>,
    ) -> Self {
        Self {
            round,
            worker_spaces,
            player_count: None,
            card_counters: None,
        }
    }

    pub(crate) fn for_seat(public: &'a crate::model::PublicState, seat: usize) -> Self {
        Self {
            player_count: Some(public.players.len()),
            card_counters: public.card_accumulations.get(&seat),
            ..Self::with_worker_spaces(public.round, public.used_by_player.get(seat))
        }
    }

    pub(crate) fn with_card_counters(
        mut self,
        card_counters: Option<&'a BTreeMap<String, BTreeMap<Good, u32>>>,
    ) -> Self {
        self.card_counters = card_counters;
        self
    }

    pub(crate) fn round(self) -> u8 {
        self.round
    }
}

pub fn can_play(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    round: u8,
    extra_food: u32,
) -> bool {
    can_play_in_context(
        set,
        card,
        player,
        CardPlayContext::without_board(round),
        extra_food,
    )
}

pub(crate) fn can_play_in_context(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
    extra_food: u32,
) -> bool {
    if has_play_cost_expr(card) {
        return affordable_in_round(card, player, context.round(), extra_food)
            && prerequisites_met_in_context(set, card, player, context);
    }
    projected_card_supply(&set.definitions, card, player, extra_food, context, None).is_ok()
        && prerequisites_met_in_context(set, card, player, context)
        && on_play_plows_executable(player, card)
}

/// A002 移動耕作 (Shifting Cultivation) / B068 マメ畑 (Beanfield) / C017
/// 新しい畑 (Newly-Plowed Field): `OnPlayPlowField` resolves through
/// [`crate::engine::auto_plow_fields`], which aborts the whole play with
/// `Err("no empty cell available for plowing")` when the farm cannot take
/// every required field (the play path owns the rollback). A card whose
/// on-play plow cannot be placed is therefore not playable in this context,
/// and every consumer of the predicate — engine space legality, playability
/// hints, and the default AI policies — must reject it before the action is
/// offered. The check runs the engine's own placement on a throwaway clone,
/// so the judgement can never drift from the real play path.
fn on_play_plows_executable(player: &Player, card: &CardDefinition) -> bool {
    let mut projected = player.clone();
    for effect in &card.effects {
        let CardEffect::OnPlayPlowField {
            fields,
            adjacent,
            vegetable_only,
        } = effect
        else {
            continue;
        };
        if crate::engine::auto_plow_fields(&mut projected, *fields, *adjacent, *vegetable_only)
            .is_err()
        {
            return false;
        }
    }
    true
}

pub(crate) fn pasture_spaces_cover_completed_rounds(player: &Player, round: u8) -> bool {
    player
        .pastures
        .iter()
        .map(|pasture| pasture.cells.len())
        .sum::<usize>()
        >= usize::from(round.saturating_sub(1))
}

#[cfg(test)]
fn prerequisites_met(set: &CardSet, card: &CardDefinition, player: &Player, round: u8) -> bool {
    prerequisites_met_in_context(set, card, player, CardPlayContext::without_board(round))
}

fn prerequisites_met_in_context(
    set: &CardSet,
    card: &CardDefinition,
    player: &Player,
    context: CardPlayContext<'_>,
) -> bool {
    let occupations = occupation_count(set, player);
    card.effects.iter().all(|effect| {
        let CardEffect::Prerequisite { rule } = effect else {
            return true;
        };
        match rule {
            CardRequirement::MinimumOccupations(min) => occupations >= usize::from(*min),
            CardRequirement::MaximumOccupations(max) => occupations <= usize::from(*max),
            CardRequirement::MinimumAnimals { animal, number } => {
                player.animal_count(*animal) >= *number
            }
            CardRequirement::MinimumCropFields { crop, number } => {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(cell.tile, Tile::Field { crop: Some(found), .. } if found == *crop)
                            || cell.field_stones > 0
                    })
                    .count()
                    >= usize::from(*number)
            }
            CardRequirement::MinimumFieldsWithCrop { crop, number } => {
                declared_crop_fields_growing(player, *crop) >= u32::from(*number)
            }
            CardRequirement::AnimalCountLess { animal, number } => {
                player.animal_count(*animal) < *number
            }
            CardRequirement::MinimumImprovements(min) => {
                improvement_count_in_front(set, player) >= u32::from(*min)
            }
            CardRequirement::MinimumRound(min) => context.round >= *min,
            CardRequirement::RoundIn(filter) => filter.matches(context.round),
            CardRequirement::WorkerOnSpace(space) => context
                .worker_spaces
                .is_some_and(|spaces| spaces.contains(space)),
            CardRequirement::NoHandDiscard => !player.has_discarded_from_hand,
            CardRequirement::HouseIs(house) => player.house == *house,
            CardRequirement::ExactRoomCount(n) => player.rooms() == usize::from(*n),
            CardRequirement::MinimumSownFields(min) => {
                sown_field_count(player) >= usize::from(*min)
            }
            CardRequirement::ExactFieldCount(n) => player.farm_fields() == usize::from(*n),
            CardRequirement::MaxGood { good, max } => player.supply.get(*good) <= *max,
            CardRequirement::MinimumFields(min) => player.fields() >= usize::from(*min),
            CardRequirement::HasLShapedFields(_) => {
                crate::pass_left_special_ops::has_l_shaped_three_fields(player)
            }
            CardRequirement::MinimumGrainFields(min) => {
                crate::pass_left_special_ops::sown_grain_field_count(player) >= usize::from(*min)
            }
            CardRequirement::MinimumUnusedFarmSpaces(min) => {
                unused_farm_spaces(player) >= usize::from(*min)
            }
            CardRequirement::MinimumFences(min) => player.fences.len() >= usize::from(*min),
            CardRequirement::MinimumPlayers(_) => true,
            CardRequirement::MaximumPlayers(_) => true,
            CardRequirement::PastureCount(n) => player.pastures.len() >= usize::from(*n),
            CardRequirement::PastureCountAtLeastCompletedRounds => {
                pasture_spaces_cover_completed_rounds(player, context.round())
            }
            // A068 アスパラガスの贈り物: empty fields are plowed fields with no
            // crop and no C006 stone (a stone field counts as sown).
            CardRequirement::MinimumEmptyFields(min) => {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(cell.tile, Tile::Field { crop: None, .. })
                            && cell.field_stones == 0
                    })
                    .count()
                    >= usize::from(*min)
            }
            CardRequirement::ExactPastureCount(n) => player.pastures.len() == usize::from(*n),
            CardRequirement::MinimumStables(min) => player.occupied_stables() >= usize::from(*min),
            CardRequirement::HasImprovement(imp) => player.improvements.contains(imp),
            CardRequirement::MinimumCardsInFront(min) => {
                occupations as u32 + improvement_count_in_front(set, player) >= u32::from(*min)
            }
            CardRequirement::FarmyardAllUsed => player
                .farm
                .iter()
                .all(|cell| !matches!(cell.tile, Tile::Empty) || cell.stable),
            CardRequirement::HasCookingImprovement => {
                crate::vocab_ext_ops::has_cooking_improvement(player)
            }
            CardRequirement::ExactCropFields { crop, number } => {
                player
                    .farm
                    .iter()
                    .filter(|cell| {
                        matches!(
                            cell.tile,
                            Tile::Field {
                                crop: Some(found),
                                ..
                            } if found == *crop
                        )
                    })
                    .count()
                    == usize::from(*number)
            }
            CardRequirement::HouseIsNot(house) => player.house != *house,
            CardRequirement::RemainingRoundsExceedUnusedFarmSpaces => {
                crate::cd_special_and_renovate_ops::can_play_sculpture(
                    context.round(),
                    unused_farm_spaces(player) as u32,
                )
            }
        }
    })
}

fn safe_gain(player: &mut Player, good: Good, amount: u32) -> Result<(), String> {
    let next = player
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("card resource overflow")?;
    player.supply.set(good, next);
    Ok(())
}

/// Apply pairs in printed order, retaining each caller's existing overflow diagnostic.
pub(crate) fn gain_per_matching_improvement(
    player: &mut Player,
    pairs: &[(crate::model::Improvement, Good)],
    overflow: &'static str,
) -> Result<(), String> {
    for &(improvement, good) in pairs {
        if player.improvements.contains(&improvement) {
            let next = player.supply.get(good).checked_add(1).ok_or(overflow)?;
            player.supply.set(good, next);
        }
    }
    Ok(())
}

/// Execute one prevalidated card play; the containing Game transaction provides rollback.
/// This function validates the play, pays costs, applies on-play effects (Before phase),
/// moves the card from hand to played, and updates card_points.
/// This is the canonical public API used by evaluation, policy, and unit tests.
pub fn play(
    set: &CardSet,
    hand: &mut Vec<String>,
    player: &mut Player,
    id: &str,
    kind: CardKind,
    round: u8,
    extra_food: u32,
) -> Result<(), String> {
    play_in_context(
        set,
        hand,
        player,
        id,
        kind,
        CardPlayContext::without_board(round),
        extra_food,
    )
}

pub(crate) fn play_in_context(
    set: &CardSet,
    hand: &mut Vec<String>,
    player: &mut Player,
    id: &str,
    kind: CardKind,
    context: CardPlayContext<'_>,
    extra_food: u32,
) -> Result<(), String> {
    play_validate_pay_with_plan(PlayValidatePayArgs {
        set,
        hand,
        player,
        id,
        kind,
        context,
        extra_food,
        substitution_plan: None,
        cost_option: None,
    })?;
    let card = set.definition(id).ok_or("unknown card")?;
    // Apply on-play (Before phase) effects
    apply_on_play_effects_at_round(set, player, id, Some(context.round))?;
    if let Some(player_count) = context.player_count {
        apply_player_count_play_gains(set, player, id, player_count)?;
    }
    // Move card from hand to played via the single canonical implementation
    crate::card_zones::hand_to_played(hand, player, id).map_err(|e| e.to_string())?;
    update_card_points_on_play(player, card.points)
}

pub(crate) struct PlayValidatePayArgs<'a> {
    pub set: &'a CardSet,
    pub hand: &'a mut [String],
    pub player: &'a mut Player,
    pub id: &'a str,
    pub kind: CardKind,
    pub context: CardPlayContext<'a>,
    pub extra_food: u32,
    pub substitution_plan: Option<&'a crate::model::CostSubstitutionPlan>,
    pub cost_option: Option<usize>,
}

/// Boardless low-level helper for card-effect fixtures.
pub(crate) fn play_validate_pay(
    set: &CardSet,
    hand: &mut [String],
    player: &mut Player,
    id: &str,
    kind: CardKind,
    round: u8,
    extra_food: u32,
) -> Result<(), String> {
    play_validate_pay_with_plan(PlayValidatePayArgs {
        set,
        hand,
        player,
        id,
        kind,
        context: CardPlayContext::without_board(round),
        extra_food,
        substitution_plan: None,
        cost_option: None,
    })
}

/// Validate and pay only. The engine handles effects, zone movement, and rollback.
pub(crate) fn play_validate_pay_with_plan(args: PlayValidatePayArgs<'_>) -> Result<(), String> {
    let PlayValidatePayArgs {
        set,
        hand,
        player,
        id,
        kind,
        context,
        extra_food,
        substitution_plan,
        cost_option,
    } = args;
    let card = set.definition(id).ok_or("unknown card")?;
    if card.kind != kind || !hand.iter().any(|x| x == id) {
        return Err("card is not in the player's hand or is the wrong kind".into());
    }
    if !prerequisites_met_in_context(set, card, player, context) {
        return Err("cannot pay card costs or prerequisites are unmet".into());
    }
    if !has_play_cost_expr(card) {
        if let Some(idx) = cost_option {
            if idx != 0 {
                return Err("play cost option index out of range".into());
            }
        }
        player.supply = projected_card_supply(
            &set.definitions,
            card,
            player,
            extra_food,
            context,
            substitution_plan,
        )?;
        if card.id == "D082" {
            let animal_cost = crate::field_sow_occ_ops::AnimalPlayCost::d082_hunting_trophy();
            let mode = if crate::field_sow_occ_ops::can_pay_animal_play_cost(
                player,
                &animal_cost,
                crate::field_sow_occ_ops::AnimalPaymentMode::Cook,
            ) {
                crate::field_sow_occ_ops::AnimalPaymentMode::Cook
            } else {
                crate::field_sow_occ_ops::AnimalPaymentMode::ReturnToSupply
            };
            crate::field_sow_occ_ops::pay_animal_play_cost(player, &animal_cost, mode)?;
        }
        return Ok(());
    }
    let raw_options = raw_card_cost_options(card, context.round());
    if raw_options.is_empty() {
        return Err("card cannot be played in this round".into());
    }
    let chosen = if let Some(idx) = cost_option {
        let raw = raw_options
            .get(idx)
            .ok_or_else(|| "play cost option index out of range".to_string())?;
        resolve_single_option_for_player(card, player, extra_food, raw)
            .ok_or("cannot pay selected card cost option")?
    } else {
        raw_options
            .iter()
            .find_map(|raw| resolve_single_option_for_player(card, player, extra_food, raw))
            .ok_or("cannot pay card costs or prerequisites are unmet")?
    };
    pay_resolved_cost_option(player, &chosen)
}

/// Compute bonus vegetables gained at end scoring (e.g. B133 村の農婦).
pub(crate) fn end_scoring_bonus_vegetables(set: &CardSet, player: &Player) -> u32 {
    end_scoring_bonus_vegetables_from(&set.definitions, player)
}

fn end_scoring_bonus_vegetables_from(definitions: &[CardDefinition], player: &Player) -> u32 {
    let definition = |id: &str| definitions.iter().find(|card| card.id == id);
    let mut bonus = 0u32;
    for cid in &player.played_cards {
        if let Some(def) = definition(cid) {
            for eff in &def.effects {
                if matches!(eff, CardEffect::EndScoringGainVegetablesByCardSets) {
                    let majors = player.improvements.len() as u32;
                    let minors = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            definition(id).is_some_and(|d| d.kind == CardKind::MinorImprovement)
                        })
                        .count() as u32;
                    let occs = player
                        .played_cards
                        .iter()
                        .filter(|id| definition(id).is_some_and(|d| d.kind == CardKind::Occupation))
                        .count() as u32;
                    bonus = bonus.saturating_add(majors.min(minors).min(occs));
                }
            }
        }
    }
    bonus
}

/// Apply static on-play (Before phase) effects without a game round.
/// Round-dependent effects must use the round-aware play path instead.
pub fn apply_on_play_effects(set: &CardSet, player: &mut Player, id: &str) -> Result<(), String> {
    apply_on_play_effects_at_round(set, player, id, None)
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
                PassiveRule::BuildStableAlternateCost { .. } => {}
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
                    for rule in
                        crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::d088_millwright()
                    {
                        crate::field_sow_occ_ops::register_flexible_cost_substitution(player, rule);
                    }
                }
                PassiveRule::CarpentersApprentice
                | PassiveRule::Bricklayer
                | PassiveRule::WoodenHutExtender
                | PassiveRule::ClayPlasterer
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

/// Calculated at read time from public played cards; it is never added to the
/// immutable printed-points counter and therefore cannot be counted twice.
pub fn end_game_bonus(set: &CardSet, player: &Player) -> i32 {
    end_game_bonus_for_definitions(&set.definitions, player)
}

/// Points carried by an all-player end-game rule (used by the effect
/// resource-amount sanity check).
fn all_player_end_game_bonus_points(rule: AllPlayerScoreBonusRule) -> i32 {
    match rule {
        AllPlayerScoreBonusRule::MostPastures(points) => points,
    }
}

/// Shared helper for comparative "each player with the most X gets `points`"
/// all-player end-game bonuses. When `require_positive` is `true`, a maximum of
/// 0 awards nothing; when `false`, all players tied at 0 receive `points`.
fn award_most_metric<F>(
    players: &[Player],
    points: i32,
    require_positive: bool,
    metric: F,
) -> Vec<i32>
where
    F: Fn(&Player) -> u32,
{
    let metrics: Vec<u32> = players.iter().map(metric).collect();
    let zero_policy = if require_positive {
        crate::bureaucrat_scoring_ops::ZeroPolicy::RequirePositive
    } else {
        crate::bureaucrat_scoring_ops::ZeroPolicy::AllowZero
    };
    crate::bureaucrat_scoring_ops::evaluate_all_player_bonus(
        crate::bureaucrat_scoring_ops::AllPlayerBonusRule::MostComparison {
            bonus_vp: points,
            tie_policy: crate::bureaucrat_scoring_ops::TiePolicy::AllTiedWinners,
            zero_policy,
        },
        &metrics,
    )
}

/// Compute per-player end-game bonuses from all `CardEffect::AllPlayerEndGameBonus`
/// cards played by ANY player in `players` (owner and opponents alike). Each
/// in-play card's rule is evaluated independently and summed.
pub fn all_player_end_game_bonuses(set: &CardSet, players: &[Player]) -> Vec<i32> {
    all_player_end_game_bonuses_for_definitions(&set.definitions, players)
}

/// Same computation as [`all_player_end_game_bonuses`] over a borrowed
/// definition slice.
pub fn all_player_end_game_bonuses_for_definitions(
    definitions: &[CardDefinition],
    players: &[Player],
) -> Vec<i32> {
    let mut totals = vec![0i32; players.len()];
    if players.is_empty() {
        return totals;
    }
    for owner in players {
        for card_id in &owner.played_cards {
            let Some(card) = definitions.iter().find(|c| c.id == *card_id) else {
                continue;
            };
            for effect in &card.effects {
                let CardEffect::AllPlayerEndGameBonus { rule } = effect else {
                    continue;
                };
                let delta: Vec<i32> = match *rule {
                    AllPlayerScoreBonusRule::MostPastures(points) => {
                        award_most_metric(players, points, false, |p| p.pastures.len() as u32)
                    }
                };
                for (slot, add) in totals.iter_mut().zip(delta) {
                    *slot += add;
                }
            }
        }
    }
    totals
}

/// Same computation as [`end_game_bonus`] over a borrowed definition slice.
///
/// The evaluation hot path owns only `Observation::card_definitions`, and
/// rebuilding a `CardSet` there would clone every definition once per candidate
/// action. This entry point keeps the lookup borrowed so search cost does not
/// scale with the size of the card pool.
pub fn end_game_bonus_for_definitions(definitions: &[CardDefinition], player: &Player) -> i32 {
    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    let base: i32 = player
        .played_cards
        .iter()
        .filter_map(definition)
        .flat_map(|card| card.effects.iter())
        .map(|effect| match effect {
            CardEffect::EndGameBonus { rule } => match rule {
                ScoreBonusRule::PastureArea => {
                    let squares = player.pastures.iter().map(|p| p.cells.len()).sum::<usize>();
                    [6, 7, 8, 10].iter().filter(|&&n| squares >= n).count() as i32
                }
                ScoreBonusRule::HouseMaterial => match player.house {
                    House::Wood => 3,
                    House::Clay => 2,
                    House::Stone => 0,
                },
                ScoreBonusRule::UnfencedStables => player
                    .farm
                    .iter()
                    .filter(|cell| cell.stable && !matches!(cell.tile, Tile::Pasture { .. }))
                    .count() as i32,
                ScoreBonusRule::UniqueSingleAnimalStables => {
                    [Animal::Sheep, Animal::Boar, Animal::Cattle]
                        .into_iter()
                        .filter(|&species| {
                            player
                                .farm
                                .iter()
                                .filter(|cell| {
                                    cell.stable
                                        && matches!(cell.tile, Tile::Empty)
                                        && cell.stable_animal == Some(species)
                                        && cell.stable_extra == 0
                                })
                                .count()
                                == 1
                        })
                        .count() as i32
                }
                ScoreBonusRule::ImprovementCount => {
                    let minor = player
                        .played_cards
                        .iter()
                        .filter(|id| {
                            definition(id)
                                .is_some_and(|card| card.kind == CardKind::MinorImprovement)
                        })
                        .count();
                    let total = minor + player.improvements.len();
                    match total {
                        0..=4 => 0,
                        5 => 2,
                        6 => 3,
                        7 => 4,
                        8 => 5,
                        9 => 7,
                        _ => 9,
                    }
                }
                ScoreBonusRule::SparePastureCapacity => player
                    .pastures
                    .iter()
                    .filter(|pasture| {
                        pasture.quantity > 0
                            && player
                                .pasture_capacity(pasture)
                                .saturating_sub(pasture.quantity)
                                >= 3
                    })
                    .count() as i32,
                ScoreBonusRule::LaterOccupations => {
                    let tutor = player.played_cards.iter().position(|id| {
                        definition(id).is_some_and(|card| {
                            card.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    CardEffect::EndGameBonus {
                                        rule: ScoreBonusRule::LaterOccupations
                                    }
                                )
                            })
                        })
                    });
                    tutor.map_or(0, |index| {
                        player.played_cards[index + 1..]
                            .iter()
                            .filter(|id| {
                                definition(id).is_some_and(|card| card.kind == CardKind::Occupation)
                            })
                            .count() as i32
                    })
                }
                ScoreBonusRule::CategoriesAtMaxFour => {
                    let categories = &crate::score::score(player).categories;
                    // B133 receives vegetables before scoring, including D100's
                    // count of categories at their four-point maximum.
                    let vegetables = player
                        .total_crop(Crop::Vegetable)
                        .saturating_add(end_scoring_bonus_vegetables_from(definitions, player));
                    [
                        "fields",
                        "pastures",
                        "grain",
                        "sheep",
                        "boar",
                        "cattle",
                        "fenced_stables",
                    ]
                    .iter()
                    .filter(|name| categories.get(**name).copied().unwrap_or(0) >= 4)
                    .count() as i32
                        + i32::from(vegetables >= 4)
                }
                ScoreBonusRule::LargePastures => (player
                    .pastures
                    .iter()
                    .filter(|pasture| pasture.cells.len() >= 3)
                    .count() as i32)
                    .saturating_mul(2),
                ScoreBonusRule::MajorImprovementsCappedByUnusedSpaces => {
                    player.improvements.len().min(unused_scoring_spaces(player)) as i32
                }
                ScoreBonusRule::CookingImprovements => player
                    .improvements
                    .iter()
                    .filter(|improvement| improvement.is_cooking())
                    .count() as i32,
                ScoreBonusRule::CumulativeSpaceCards => {
                    // B100: 1 point per card played after this one whose text
                    // contains 「累積スペース」 (static tag list).
                    let clutterer = player.played_cards.iter().position(|id| {
                        definition(id).is_some_and(|card| {
                            card.effects.iter().any(|effect| {
                                matches!(
                                    effect,
                                    CardEffect::EndGameBonus {
                                        rule: ScoreBonusRule::CumulativeSpaceCards
                                    }
                                )
                            })
                        })
                    });
                    clutterer.map_or(0, |index| {
                        player.played_cards[index + 1..]
                            .iter()
                            .filter(|id| CUMULATIVE_SPACE_CARDS.contains(&id.as_str()))
                            .count() as i32
                    })
                }
                ScoreBonusRule::PerimeterFenceSubstitutions => {
                    player.perimeter_fence_wood_substitutions as i32
                }
                ScoreBonusRule::StoneHouseRoomsWithWood => {
                    if player.house == House::Stone {
                        player
                            .farm
                            .iter()
                            .filter(|cell| matches!(cell.tile, Tile::Room) && cell.wood_on_room > 0)
                            .count() as i32
                    } else {
                        0
                    }
                }
                ScoreBonusRule::SheepLimitAndNeverCooked => {
                    let gained = player.sheep_gained_excluding_breeding;
                    let cooked = player.sheep_converted_to_food;
                    if gained <= 2 && !cooked {
                        3
                    } else {
                        0
                    }
                }
                ScoreBonusRule::MinusPerHandCard => -(player.hand_size as i32),
                ScoreBonusRule::FieldsGoodsBeforeFinalHarvest(threshold) => {
                    // Snapshot taken at end of final harvest field phase; if missing, treat as 0.
                    let goods = player.field_goods_before_final_harvest.unwrap_or(0);
                    if goods >= *threshold {
                        2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::StoneRoomsExceedPeople | ScoreBonusRule::StoneRooms => {
                    // Arbitrated exclusively after the per-card sum via `stone_house_bonus_ops`.
                    0
                }
                ScoreBonusRule::FarmyardAllUsed => {
                    if farmyard_all_used(player) {
                        2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::ExactFamilyMembers => match player.family {
                    4 => 2,
                    3 => 3,
                    2 => 5,
                    _ => 0,
                },
                ScoreBonusRule::MajorImprovementsBottomRowThresholds => {
                    // Bottom row only (Joinery/Pottery/Basketry), never the
                    // total major-improvement count.
                    match major_improvements_bottom_row(player) {
                        3 => 2,
                        4 => 5,
                        n if n >= 5 => 8,
                        _ => 0,
                    }
                }
                ScoreBonusRule::LivestockThresholds(threshold) => {
                    // D035: 1 point per `threshold` own livestock of any
                    // species (sheep, boar, cattle).
                    let livestock = player
                        .animal_count(Animal::Sheep)
                        .saturating_add(player.animal_count(Animal::Boar))
                        .saturating_add(player.animal_count(Animal::Cattle));
                    livestock.saturating_div(*threshold) as i32
                }
                ScoreBonusRule::MajorImprovementsLowestDoubledThresholds => {
                    // B153 寮長 (Housemaster): the lowest single score is
                    // doubled (exactly one, even when the lowest score is
                    // tied), then each of the thresholds 5/7/9/11 pays its
                    // point once, so the bonus is the count of thresholds
                    // met (1/2/3/4). No major improvement -> nothing to
                    // double and a total of 0 -> no bonus.
                    let mut scores: Vec<i32> = player
                        .improvements
                        .iter()
                        .map(|improvement| improvement.points())
                        .collect();
                    if let Some(lowest) = scores.iter_mut().min() {
                        *lowest *= 2;
                    }
                    let total: i32 = scores.iter().sum();
                    [5, 7, 9, 11].iter().filter(|&&t| total >= t).count() as i32
                }
                ScoreBonusRule::ColumnsWithRoom => {
                    // The farmyard is a 5-column x 3-row grid (see
                    // `model::neighbors`), so column c holds the cells c, c + 5
                    // and c + 10. A column scores once when it carries at least
                    // one room, no matter how many rooms stand in it.
                    const COLUMNS: usize = 5;
                    (0..COLUMNS)
                        .filter(|&column| {
                            player
                                .farm
                                .iter()
                                .skip(column)
                                .step_by(COLUMNS)
                                .any(|cell| matches!(cell.tile, Tile::Room))
                        })
                        .count() as i32
                }
                ScoreBonusRule::AllAnimalThresholds => {
                    // A135 家畜官 (Animal Reeve): at scoring, if the owner has at least
                    // 2 of EACH animal type (sheep, boar, cattle), gain 1 point; at least 3
                    // of each, gain 3 points; at least 4 of each, gain 5 points. Only the
                    // lowest reached threshold scores (not cumulative).
                    let sheep = player.animal_count(Animal::Sheep);
                    let boar = player.animal_count(Animal::Boar);
                    let cattle = player.animal_count(Animal::Cattle);
                    let min_count = sheep.min(boar).min(cattle);
                    match min_count {
                        0..=1 => 0,
                        2 => 1,
                        3 => 3,
                        _ => 5,
                    }
                }
                ScoreBonusRule::FullPastures => player
                    .pastures
                    .iter()
                    .filter(|pasture| {
                        let capacity = player.pasture_capacity(pasture);
                        capacity > 0 && pasture.quantity == capacity
                    })
                    .count() as i32,
                ScoreBonusRule::VegetablesFifthSixth => {
                    // C059: the 5th and 6th vegetable in supply each score 1 point.
                    player.supply.vegetable.saturating_sub(4).min(2) as i32
                }
                // Only standings have all seats available; do not also score locally.
                ScoreBonusRule::MostTotalVegetables | ScoreBonusRule::SoleFivePeople => 0,
                ScoreBonusRule::NoNegativePoints => {
                    // C135 村長: at end-game scoring, 3 bonus points to all players
                    // who have never had negative points. This is computed
                    // cross-player when all player states are available.
                    // Currently 0 as this hand-less function only accesses
                    // the owner's state; cross-player scoring is pending.
                    0
                }
                ScoreBonusRule::HighestAnimalCapacity => {
                    // C136 牧場長 (Ranch Provost): the printed rule compares the
                    // whole player table ("the player with the most capacity in one
                    // fenced pasture"), so a single-farm projection cannot decide it
                    // and returns 0. The all-player maximum is compared by
                    // `highest_capacity_cross_player_bonuses` and wired into
                    // `score::standings_with_cards`.
                    0
                }
                ScoreBonusRule::CattlePerTwo => (player.animal_count(Animal::Cattle) / 2) as i32,
                ScoreBonusRule::OffsetNegativePoints => {
                    let printed_points = player
                        .played_cards
                        .iter()
                        .filter_map(definition)
                        .map(|card| card.points);
                    let hand_card_penalties = player
                        .played_cards
                        .iter()
                        .filter_map(definition)
                        .flat_map(|card| &card.effects)
                        .filter(|effect| {
                            matches!(
                                effect,
                                CardEffect::EndGameBonus {
                                    rule: ScoreBonusRule::MinusPerHandCard
                                }
                            )
                        })
                        .count()
                        .saturating_mul(player.hand_size as usize);
                    crate::score::writing_chamber_bonus(
                        player,
                        printed_points,
                        end_scoring_bonus_vegetables_from(definitions, player) > 0,
                        hand_card_penalties,
                    )
                }
                ScoreBonusRule::UnusedAdjacentToStoneHouse => {
                    if matches!(player.house, House::Stone) {
                        let adjacent_unused = player
                            .farm
                            .iter()
                            .enumerate()
                            .filter(|(idx, cell)| {
                                matches!(cell.tile, Tile::Empty)
                                    && !cell.stable
                                    && crate::model::neighbors(*idx)
                                        .into_iter()
                                        .any(|n| matches!(player.farm[n].tile, Tile::Room))
                            })
                            .count();
                        (adjacent_unused as i32) * 2
                    } else {
                        0
                    }
                }
                ScoreBonusRule::EmptyFieldsTiered => {
                    // C033 緑化計画 (Greening Plan): 2/4/5/6+ empty plowed
                    // fields score 1/2/3/5 bonus points. An empty field is a
                    // plowed farm cell with no crop planted — exactly the
                    // state the engine leaves after plowing and after each
                    // harvest — read through the shared
                    // `bonus_scoring_ops::empty_field_indices` helper.
                    crate::end_scoring_c031_c033_ops::greening_plan_bonus_points(
                        crate::bonus_scoring_ops::empty_field_indices(player).len() as u32,
                    ) as i32
                }
            },
            _ => 0,
        })
        .sum();

    let mut owned_stone_cards = Vec::new();
    for card in player.played_cards.iter().filter_map(definition) {
        for effect in &card.effects {
            if let CardEffect::EndGameBonus { rule } = effect {
                match rule {
                    ScoreBonusRule::StoneRooms => {
                        owned_stone_cards.push(
                            crate::stone_house_bonus_ops::StoneHouseBonusCard::C030HalfTimberedHouse,
                        );
                    }
                    ScoreBonusRule::StoneRoomsExceedPeople => {
                        owned_stone_cards.push(
                            crate::stone_house_bonus_ops::StoneHouseBonusCard::D034LuxuriousHostel,
                        );
                    }
                    _ => {}
                }
            }
        }
    }
    let stone_house_bonus = if owned_stone_cards.is_empty() {
        0
    } else {
        let ctx = crate::stone_house_bonus_ops::StoneHouseScoringContext {
            is_stone_house: matches!(player.house, House::Stone),
            room_count: player.rooms() as u32,
            family_members: u32::from(player.family),
        };
        crate::stone_house_bonus_ops::resolve_stone_house_bonus(
            &owned_stone_cards,
            ctx,
            crate::stone_house_bonus_ops::StoneHouseBonusPolicy::MaxScore,
        )
        .map(|res| res.bonus_points)
        .unwrap_or(0)
    };

    base + stone_house_bonus
}

/// Computes cross-player end-game bonuses for all players.
/// D157 compares all seats, while E135 compares only card holders.
pub fn compute_cross_player_end_game_bonuses(
    players: &[Player],
    definitions: &[CardDefinition],
) -> Vec<i32> {
    let mut bonuses = vec![0; players.len()];
    let holds = |p: &Player, rule: ScoreBonusRule| {
        p.played_cards.iter().any(|card_id| {
            definitions.iter().any(|def| {
                &def.id == card_id && def.effects.contains(&CardEffect::EndGameBonus { rule })
            })
        })
    };

    // D157: +3 VP if the player is the sole owner of 5 family members.
    let mut five = players.iter().enumerate().filter(|(_, p)| p.family == 5);
    if let Some((i, owner)) = five.next() {
        if five.next().is_none() && holds(owner, ScoreBonusRule::SoleFivePeople) {
            bonuses[i] += 3;
        }
    }

    // MostTotalVegetables: +3 VP to each card holder tied for most total vegetables.
    let has_card: Vec<bool> = players
        .iter()
        .map(|p| holds(p, ScoreBonusRule::MostTotalVegetables))
        .collect();
    if has_card.iter().any(|&x| x) {
        // Compute total vegetables for each player (field vegetables + supply vegetables).
        let veg_counts: Vec<u32> = players
            .iter()
            .map(|p| {
                p.total_crop(Crop::Vegetable)
                    .saturating_add(p.supply.vegetable)
            })
            .collect();

        // Find the maximum vegetable count only among players who have the card.
        let max_veg = veg_counts
            .iter()
            .enumerate()
            .filter(|(i, _)| has_card[*i])
            .map(|(_, &count)| count)
            .max()
            .unwrap_or(0);

        // Award 3 points to all players with the card who are tied for maximum.
        for (i, (&count, &has)) in veg_counts.iter().zip(has_card.iter()).enumerate() {
            if has && count == max_veg {
                bonuses[i] += 3;
            }
        }
    }

    // D154 煙突掃除人 (Chimney Sweep): +1 VP per other player living in a Stone house.
    let player_houses: Vec<crate::construction_cost_pipeline::HouseMaterial> = players
        .iter()
        .map(|p| match p.house {
            House::Wood => crate::construction_cost_pipeline::HouseMaterial::Wood,
            House::Clay => crate::construction_cost_pipeline::HouseMaterial::Clay,
            House::Stone => crate::construction_cost_pipeline::HouseMaterial::Stone,
        })
        .collect();
    for (i, p) in players.iter().enumerate() {
        if p.played_cards.iter().any(|id| id == "D154") {
            let extra =
                crate::construction_cost_pipeline::score_d154_other_stone_houses(i, &player_houses);
            bonuses[i] += extra as i32;
        }
    }

    bonuses
}

/// Highest livestock capacity of any ONE of the player's fenced pastures
/// (stables multiply the 2 animals per cell, plus any capacity bonus). A player
/// without a pasture has capacity 0 and therefore cannot be "the player with
/// the most capacity in one fenced pasture".
fn best_single_pasture_capacity(player: &Player) -> u32 {
    player
        .pastures
        .iter()
        .map(|pasture| player.pasture_capacity(pasture))
        .max()
        .unwrap_or(0)
}

/// C136 牧場長 (Ranch Provost): the end-game bonus that compares every player's
/// best single-pasture livestock capacity and awards 3 points to each card
/// holder tied for the maximum. The result is aligned with `players`; the
/// per-player entry point (`end_game_bonus_for_definitions`) returns 0 for the
/// rule because it sees one farm at a time.
///
/// Model notes: only players who actually hold the card can score, and the
/// maximum is taken over the whole table (not only over the holders), matching
/// the printed "the player with the most capacity in one fenced pasture".
pub fn highest_capacity_cross_player_bonuses(
    definitions: &[CardDefinition],
    players: &[Player],
) -> Vec<i32> {
    let definition = |id: &String| definitions.iter().find(|card| &card.id == id);
    let holds_c136 = |player: &Player| {
        player
            .played_cards
            .iter()
            .filter_map(definition)
            .flat_map(|card| card.effects.iter())
            .any(|effect| {
                matches!(
                    effect,
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::HighestAnimalCapacity
                    }
                )
            })
    };
    let capacities: Vec<u32> = players.iter().map(best_single_pasture_capacity).collect();
    let best = capacities.iter().copied().max().unwrap_or(0);
    if best == 0 {
        // Nobody owns a pasture, so nobody is "the player with the most
        // capacity in one fenced pasture".
        return vec![0; players.len()];
    }
    players
        .iter()
        .zip(&capacities)
        .map(|(player, capacity)| {
            let is_tied_for_best = *capacity == best && holds_c136(player);
            if is_tied_for_best {
                3
            } else {
                0
            }
        })
        .collect()
}

#[cfg(test)]
mod card_prerequisite_tests {
    use super::*;

    fn prerequisite_card(rule: CardRequirement) -> (CardSet, CardDefinition) {
        let card = CardDefinition {
            use_limit: None,
            id: "check".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![CardEffect::Prerequisite { rule }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        };
        (
            CardSet {
                definitions: vec![card.clone()],
            },
            card,
        )
    }

    #[test]
    fn unrepresentable_costs_reject_play_before_any_payment() {
        for (cost, fee) in [
            (vec![(Good::Food, u32::MAX)], 1),
            (vec![(Good::Wood, u32::MAX), (Good::Wood, 1)], 0),
        ] {
            let (mut set, _) = prerequisite_card(CardRequirement::MinimumRound(1));
            set.definitions[0].cost = cost;
            let card = &set.definitions[0];
            let mut p = Player::new(0, 0);
            p.supply.wood = u32::MAX;
            p.supply.food = u32::MAX;
            let before = p.clone();
            let mut hand = vec![card.id.clone()];
            assert!(!can_play(&set, card, &p, 1, fee));
            assert!(play(&set, &mut hand, &mut p, &card.id, card.kind, 1, fee).is_err());
            assert_eq!(p, before);
            assert_eq!(hand, vec![card.id.clone()]);
        }
    }

    #[test]
    fn discounts_apply_once_before_narrowing_and_fee_is_paid_once() {
        let (mut set, _) = prerequisite_card(CardRequirement::MinimumRound(1));
        let card = &mut set.definitions[0];
        card.cost = vec![
            (Good::Wood, u32::MAX),
            (Good::Wood, 1),
            (Good::Stone, 3),
            (Good::Food, 1),
        ];
        card.points = 2;
        let mut p = Player::new(0, 0);
        p.improvement_wood_discount = 1;
        p.stone_cost_discount = 1;
        p.supply.wood = u32::MAX;
        p.supply.stone = 2;
        p.supply.food = 3;
        let mut hand = vec!["check".to_string()];
        play(
            &set,
            &mut hand,
            &mut p,
            "check",
            CardKind::MinorImprovement,
            1,
            2,
        )
        .unwrap();
        assert_eq!((p.supply.wood, p.supply.stone, p.supply.food), (0, 0, 0));
        assert_eq!(p.card_points, 2);
        assert!(hand.is_empty());
    }

    #[test]
    fn occupations_minimum_and_maximum_are_exact() {
        let (mut set, card) = prerequisite_card(CardRequirement::MinimumOccupations(2));
        set.definitions
            .extend(["one", "two"].into_iter().map(|id| CardDefinition {
                use_limit: None,
                id: id.into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }));
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.played_cards.push("one".into());
        assert!(!can_play(&set, &card, &p, 1, 0));
        p.played_cards.push("two".into());
        assert!(can_play(&set, &card, &p, 1, 0));
        let (_, too_many) = prerequisite_card(CardRequirement::MaximumOccupations(1));
        assert!(!can_play(&set, &too_many, &p, 1, 0));
    }

    #[test]
    fn five_sheep_required_for_a038() {
        let set = CardSet {
            definitions: verified_scoring_cards(2),
        };
        let card = set.definition("A038").unwrap();
        let mut p = Player::new(0, 0);
        p.pet = Some(Animal::Sheep);
        assert!(!can_play(&set, card, &p, 1, 0));
        p.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2, 3, 4],
            animal: Some(Animal::Sheep),
            quantity: 4,
        });
        assert!(can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn crop_field_prerequisite_counts_only_planted_type() {
        let (set, card) = prerequisite_card(CardRequirement::MinimumCropFields {
            crop: Crop::Grain,
            number: 2,
        });
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        assert!(!can_play(&set, &card, &p, 1, 0));
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert!(can_play(&set, &card, &p, 1, 0));
    }

    #[test]
    fn c006_stone_fields_count_as_cultivated_until_harvest() {
        // C006 石取り作業: 石を置かれた空き畑は、次フィールドフェイズで
        // 石が収穫されるまで「栽培中」と数えられる。
        let set = CardSet {
            definitions: verified_band_c_cards(),
        };
        let mut p = Player::new(0, 0);
        p.supply.food = 1;
        p.played_cards.push("occ1".to_string());
        let mut set_with_occ = set.clone();
        set_with_occ.definitions.push(CardDefinition {
            use_limit: None,
            id: "occ1".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        assert_eq!(sown_field_count(&p), 1);
        play(
            &set_with_occ,
            &mut vec!["C006".to_string()],
            &mut p,
            "C006",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.farm[0].field_stones, 1);
        assert_eq!(p.farm[1].field_stones, 1);
        // 1 畑に作物 + 2 畑に石 = 3 畑が栽培中
        assert_eq!(sown_field_count(&p), 3);
        // 収穫で石は消費され、栽培中扱いも解除される
        harvest_field_stones(&set_with_occ, &mut p).unwrap();
        assert_eq!(p.farm[0].field_stones, 0);
        assert_eq!(p.farm[1].field_stones, 0);
        assert_eq!(sown_field_count(&p), 1);
    }

    #[test]
    fn minimum_crop_fields_counts_stone_fields_as_cultivated() {
        let (set, card) = prerequisite_card(CardRequirement::MinimumCropFields {
            crop: Crop::Grain,
            number: 2,
        });
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.farm[0].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        // 1 枚だけでは足りない
        assert!(!can_play(&set, &card, &p, 1, 0));
        // 石を置かれた空き畑も栽培中とみなされ、要件を満たす
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.farm[1].field_stones = 1;
        assert!(can_play(&set, &card, &p, 1, 0));
    }

    #[test]
    fn player_count_requirement_rejected_by_card_set() {
        let mut cards = verified_scoring_cards(3);
        cards.push(CardDefinition {
            use_limit: None,
            id: "extra".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
        let set = CardSet { definitions: cards };
        assert!(set.validate(2).is_err());
    }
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
                let same_good_was_used = space.accumulation().is_some_and(|(trigger_good, _)| {
                    player.work_phase_used_spaces.iter().any(|prior| {
                        prior
                            .accumulation()
                            .is_some_and(|(prior_good, _)| prior_good == trigger_good)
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
    definitions.extend(
        verified_round_and_harvest_cards()
            .into_iter()
            .filter(|c| c.id != "A145" && c.id != "A157"),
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

#[cfg(test)]
mod a063_baking_tests {
    use super::*;
    #[test]
    fn after_harvest_bread_action_only_and_exact_three_food() {
        let set = CardSet {
            definitions: verified_extra_simple_cards(),
        };
        let mut player = Player::new(0, 0);
        player.played_cards.push("A063".into());
        after_harvest_baking(&set, &mut player, 4, true).unwrap();
        after_harvest_baking(&set, &mut player, 5, false).unwrap();
        after_harvest_baking(&set, &mut player, 6, true).unwrap();
        assert_eq!(player.supply.food, 0);
        for round in [5, 8, 10, 12, 14] {
            after_harvest_baking(&set, &mut player, round, true).unwrap();
        }
        assert_eq!(player.supply.food, 15);
    }
    #[test]
    fn correct_improvement_cost_and_card_points() {
        let set = CardSet {
            definitions: verified_extra_simple_cards(),
        };
        let mut player = Player::new(0, 0);
        player.supply.wood = 2;
        player.supply.stone = 2;
        let mut hand = vec!["A063".into()];
        play(
            &set,
            &mut hand,
            &mut player,
            "A063",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(player.card_points, 2);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.stone, 0);
    }
}

#[cfg(test)]
mod card_set_content_hash_tests {
    use super::*;

    fn card(id: &str, kind: CardKind, points: i32) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.into(),
            kind,
            cost: Vec::new(),
            points,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }
    }

    #[test]
    fn empty_and_populated_sets_have_distinct_hashes() {
        let empty = CardSet::default();
        let one = CardSet {
            definitions: vec![card("X1", CardKind::Occupation, 1)],
        };
        assert_eq!(empty.content_hash().len(), 64);
        assert_ne!(empty.content_hash(), one.content_hash());
        // Deterministic across calls.
        assert_eq!(one.content_hash(), one.content_hash());
    }

    #[test]
    fn hash_ignores_definition_order_but_tracks_every_field() {
        let a = card("X1", CardKind::Occupation, 1);
        let b = card("X2", CardKind::MinorImprovement, 2);
        let forward = CardSet {
            definitions: vec![a.clone(), b.clone()],
        };
        let reverse = CardSet {
            definitions: vec![b.clone(), a.clone()],
        };
        assert_eq!(forward.content_hash(), reverse.content_hash());

        // Each individual field change must change the hash.
        let mut renamed = a.clone();
        renamed.id = "X9".into();
        let mut rekinded = a.clone();
        rekinded.kind = CardKind::MinorImprovement;
        let mut rescored = a.clone();
        rescored.points = 7;
        let mut recosted = a.clone();
        recosted.cost = vec![(Good::Wood, 2)];
        let mut reeffected = a.clone();
        reeffected.effects = vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::PastureArea,
        }];
        for changed in [renamed, rekinded, rescored, recosted, reeffected] {
            let other = CardSet {
                definitions: vec![changed],
            };
            assert_ne!(
                forward.content_hash(),
                other.content_hash(),
                "a changed field must change the deck hash"
            );
        }
    }

    #[test]
    fn verified_two_player_pool_hashes_stably() {
        let first = verified_basic_card_set(2).unwrap();
        let second = verified_basic_card_set(2).unwrap();
        assert!(!first.definitions.is_empty());
        assert_eq!(first.content_hash(), second.content_hash());
        // The hash must not depend on how the pool was assembled.
        let mut shuffled = first.clone();
        shuffled.definitions.reverse();
        assert_eq!(first.content_hash(), shuffled.content_hash());
    }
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

#[cfg(test)]
mod p1_2_repro_tests {
    use super::*;
    use crate::card_pool::builtin_implemented_cards;
    use crate::model::Good;

    #[test]
    fn repro_builtin_vs_registry_count() {
        let builtin = builtin_implemented_cards();
        let registry = default_registry();

        println!("builtin_implemented_cards count: {}", builtin.len());
        println!("registry count: {}", registry.len());

        let builtin_ids: std::collections::BTreeSet<_> =
            builtin.iter().map(|c| c.id.clone()).collect();
        let registry_ids: std::collections::BTreeSet<_> =
            registry.iter().map(|c| c.external_id.clone()).collect();

        let missing: Vec<_> = registry_ids.difference(&builtin_ids).collect();
        let extra: Vec<_> = builtin_ids.difference(&registry_ids).collect();

        println!("Missing from builtin: {:?}", missing);
        println!("Extra in builtin: {:?}", extra);

        // Both must carry exactly the same catalog. The hard count is
        // intentionally not pinned: the implemented catalog grows as cards
        // land on main (65 at the original P1-2 audit, 75 after the M7-C
        // implementation wave merged there); what must not drift is the
        // builtin/registry identity itself.
        assert_eq!(
            builtin.len(),
            registry.len(),
            "builtin_implemented_cards and registry must cover the same cards"
        );
        assert!(
            missing.is_empty(),
            "builtin should not miss any registry cards"
        );
        assert!(extra.is_empty(), "builtin should not have extra cards");
    }

    #[test]
    fn debug_four_player_minor_improvements() {
        // Informational: the 4-player experimental pool deals partial hands because
        // the minor improvement count is below 7*4=28. This test documents the
        // current count without enforcing a specific number (which would brittle).
        let registry = default_registry();
        let pool = crate::registry::CardPool::new(&registry, 4);
        let minor_ids: Vec<_> = pool.eligible_kind(&registry, CardKind::MinorImprovement);
        println!(
            "4p experimental minors (implemented catalog): {}",
            minor_ids.len()
        );
        // No assertion - this is an informational test only
    }

    #[test]
    fn repro_card_set_for_game_validate() {
        for players in [2, 3, 4] {
            for experimental in [false, true] {
                let set = card_set_for_game(players, experimental);
                let occ = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == CardKind::Occupation)
                    .count();
                let minor = set
                    .definitions
                    .iter()
                    .filter(|c| c.kind == CardKind::MinorImprovement)
                    .count();
                let result = set.validate(players);
                println!(
                    "card_set_for_game({}, {}): {} ({} cards, occ={}, minor={})",
                    players,
                    experimental,
                    if result.is_ok() { "OK" } else { "FAIL" },
                    set.definitions.len(),
                    occ,
                    minor
                );
                if let Err(e) = &result {
                    println!("  Error: {}", e);
                }
                // After fix, all should pass
                assert!(
                    result.is_ok(),
                    "card_set_for_game({}, {}) should validate: {}",
                    players,
                    experimental,
                    result.unwrap_err()
                );
            }
        }
    }

    #[test]
    fn repro_b121_effects_per_player_count() {
        for players in [2, 3, 4] {
            let set = card_set_for_game(players, true);
            if let Some(b121) = set.definition("B121") {
                let active: Vec<_> = b121
                    .effects
                    .iter()
                    .filter(|e| !matches!(e, CardEffect::Prerequisite { .. }))
                    .collect();
                let has_claypit = b121.effects.iter().any(|e| matches!(e, CardEffect::AfterWorkerGain { space, .. } if *space == Space::ClayPit));
                println!(
                    "B121 at {} players: {} total effects ({} active), has ClayPit: {}",
                    players,
                    b121.effects.len(),
                    active.len(),
                    has_claypit
                );

                if players == 2 {
                    assert_eq!(
                        active.len(),
                        2,
                        "B121 at 2 players should have 2 active effects"
                    );
                    assert!(!has_claypit, "B121 at 2 players should NOT have ClayPit");
                } else {
                    assert_eq!(
                        active.len(),
                        3,
                        "B121 at {} players should have 3 active effects",
                        players
                    );
                    assert!(
                        has_claypit,
                        "B121 at {} players should have ClayPit",
                        players
                    );
                }
            } else {
                panic!("B121 at {} players: NOT FOUND", players);
            }
        }
    }

    #[test]
    fn repro_b102_per_player_count() {
        for players in [2, 3, 4] {
            let set = card_set_for_game(players, true);
            if let Some(b102) = set.definition("B102") {
                let active: Vec<_> = b102
                    .effects
                    .iter()
                    .filter(|e| !matches!(e, CardEffect::Prerequisite { .. }))
                    .collect();
                println!(
                    "B102 at {} players: {} total effects ({} active)",
                    players,
                    b102.effects.len(),
                    active.len()
                );

                match players {
                    2 => {
                        assert_eq!(active.len(), 1);
                        assert!(matches!(
                            &active[0],
                            CardEffect::OnPlayGain {
                                good: Good::Clay,
                                amount: 3
                            }
                        ));
                    }
                    3 => {
                        assert_eq!(active.len(), 1);
                        assert!(matches!(
                            &active[0],
                            CardEffect::OnPlayGain {
                                good: Good::Reed,
                                amount: 2
                            }
                        ));
                    }
                    4 => {
                        // 4 players: Sheep 2 through the existing OnPlayGainAnimal
                        // on-play auto-placement path (C083's vocabulary).
                        assert_eq!(active.len(), 1);
                        assert!(matches!(
                            &active[0],
                            CardEffect::OnPlayGainAnimal {
                                animal: Animal::Sheep,
                                amount: 2
                            }
                        ));
                    }
                    _ => {}
                }
            } else {
                panic!("B102 at {players} players: NOT FOUND (must exist at 2/3/4)");
            }
        }
    }

    /// Registry-merge forms (B121/B102 via `merge_card_variants`) carry
    /// player-count prerequisite guards that the cards.rs raw variants do not,
    /// so their projected effects are pinned per player count instead of being
    /// compared against the raw catalog.
    fn pinned_registry_effects(players: usize, id: &str) -> Option<Vec<CardEffect>> {
        let gain = |space: Space, good: Good, amount: u32| CardEffect::AfterWorkerGain {
            space,
            good,
            amount,
        };
        match id {
            "B102" => match players {
                2 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(2),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(2),
                    },
                    CardEffect::OnPlayGain {
                        good: Good::Clay,
                        amount: 3,
                    },
                ]),
                3 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(3),
                    },
                    CardEffect::OnPlayGain {
                        good: Good::Reed,
                        amount: 2,
                    },
                ]),
                4 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(4),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(4),
                    },
                    CardEffect::OnPlayGainAnimal {
                        animal: Animal::Sheep,
                        amount: 2,
                    },
                ]),
                _ => None,
            },
            "B121" => Some({
                let mut effects = vec![
                    gain(Space::Forest, Good::Clay, 1),
                    gain(Space::ReedBank, Good::Clay, 1),
                ];
                if players >= 3 {
                    effects.push(CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    });
                    effects.push(gain(Space::ClayPit, Good::Clay, 1));
                }
                effects
            }),
            "D035" => match players {
                2 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(2),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::LivestockThresholds(7),
                    },
                ]),
                3 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(3),
                    },
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MaximumPlayers(3),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::LivestockThresholds(5),
                    },
                ]),
                4 => Some(vec![
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(4),
                    },
                    CardEffect::EndGameBonus {
                        rule: ScoreBonusRule::LivestockThresholds(4),
                    },
                ]),
                _ => None,
            },
            _ => None,
        }
    }

    #[test]
    fn repro_all_cards_per_player_count_parity() {
        use std::collections::BTreeMap;

        let registry = default_registry();
        // 実測 @ b10a61a: デフォルトレジストリ = 77 枚
        // (2026-11-21 の Actions main+A109 マージビルドでは 78 枚)。
        // 総数は main のカード追加で変動しうるためここでは固定しない: 主アサーションは下の
        // field-parity ループ（cards.rs 生定義 vs registry 投影の id/kind/cost/points/effects、
        // 欠落・過剰ゼロ）であり、レジストリ組込自体は repro_builtin_vs_registry_count で
        // builtin_implemented_cards との一致を別途保証する。
        let _ = registry.len();

        // cards.rs 生カタログ: external_id -> (person count -> raw CardDefinition)
        let mut catalog: BTreeMap<String, BTreeMap<usize, CardDefinition>> = BTreeMap::new();
        let mut insert_cards = |players: usize, cards: &[CardDefinition]| {
            for card in cards {
                let entry = catalog.entry(card.id.clone()).or_default();
                assert!(
                    entry.insert(players, card.clone()).is_none(),
                    "cards.rs catalog duplicate: {} at {players} players",
                    card.id
                );
            }
        };
        for players in [2usize, 3, 4] {
            insert_cards(players, &verified_scoring_cards(players));
            insert_cards(players, &verified_minor_worker_cards(players));
            insert_cards(players, &verified_worker_bonus_cards(players));
            insert_cards(players, &verified_simple_occupations(players));
            insert_cards(players, &verified_multiplayer_passive_cards(players));
        }
        let count_independent: [Vec<CardDefinition>; 21] = [
            verified_immediate_resource_cards(),
            verified_round_and_harvest_cards(),
            verified_passive_cards(),
            verified_extra_simple_cards(),
            // Chapter 1 round-start cards (A090/A151/A152/B097/B106/B135/C064)
            verified_round_start_cards(),
            // Chapter 2 round-start / preparation-phase / work-phase-start
            // cards (A076/A096/B070/B089/B110/B116/C103/E102) — mirrors
            // build_default_registry's independent_cards collection.
            verified_round_start_phase_cards(),
            verified_band_a_cards(),
            verified_band_b_cards(),
            verified_band_c_cards(),
            verified_band_d_cards(),
            verified_band_d_three_plus_player_cards(),
            verified_band_e_cards(),
            // B-deck chapter 1: after_worker_space simple gain cards
            // (B017/B047/B051/B060/B063) — mirrors build_default_registry's
            // independent_cards collection (not in the verified 2p preset).
            verified_b_afterworker_simple_cards(),
            // on_play build_stable cards (A001/C002/E001)
            verified_build_stable_cards(),
            // B-deck chapter 1: on-play simple cards (B002/B003/B005/B008/B009)
            verified_b_onplay_simple_cards(),
            verified_after_worker_space_cards(),
            // Common animal-holding infrastructure (see card_animal_hold) —
            // mirrors build_default_registry's independent_cards collection.
            verified_animal_holding_cards(),
            // On-card counter accumulation/refill/spend cards (PR #709) —
            // mirrors build_default_registry's independent_cards collection.
            verified_band_b_counter_cards(),
            verified_band_c_counter_cards(),
            verified_band_d_counter_cards(),
            verified_band_e_counter_cards(),
        ];
        for cards in count_independent {
            for players in [2usize, 3, 4] {
                insert_cards(players, &cards);
            }
        }

        for players in [2usize, 3, 4] {
            let live_mechanism_cards: Vec<_> = new_mechanism_card_definitions(players)
                .into_iter()
                .filter(|card| matches!(card.id.as_str(), "A040" | "B030" | "B038" | "B100"))
                .collect();
            insert_cards(players, &live_mechanism_cards);
        }

        for players in [2usize, 3, 4] {
            let pool = CardPool::new(&registry, players);
            let set = card_set_for_game(players, true);
            assert!(
                set.validate(players).is_ok(),
                "card_set_for_game({players}, true) must validate"
            );

            let occ = set
                .definitions
                .iter()
                .filter(|c| c.kind == CardKind::Occupation)
                .count();
            let minor = set
                .definitions
                .iter()
                .filter(|c| c.kind == CardKind::MinorImprovement)
                .count();
            // 実測 @ b10a61a: 2p = 72 枚 (occ 34 / minor 38)、3p = 76 枚 (occ 38 / minor 38)、
            // 4p = 76 枚 (occ 38 / minor 38)。main のカード追加（2026-11-21 の Actions マージ
            // ビルドでは A109 により 73/77/77）で変動しうるため、ここでは総数を固定しない。
            // 主アサーションは下の field-parity ループ（cards.rs 生定義 vs registry 投影の
            // id/kind/cost/points/effects、欠落・過剰ゼロ）であり、数はコメントの
            // 実測値を参照する。
            let _ = (occ, minor);

            // --- cards.rs 生定義 vs registry 投影 (id, kind, cost, points, effects) ---
            for (id, raw_by_count) in &catalog {
                let Some(raw) = raw_by_count.get(&players) else {
                    continue;
                };
                let reg = registry.get_by_external(id).unwrap_or_else(|| {
                    panic!("{id} is in the cards.rs catalog but missing from the default registry")
                });
                let def = reg.to_card_definition();
                assert_eq!(def.kind, raw.kind, "{id} kind mismatch at {players}p");
                assert_eq!(def.cost, raw.cost, "{id} cost mismatch at {players}p");
                assert_eq!(def.points, raw.points, "{id} points mismatch at {players}p");

                if pool.contains(reg.id) {
                    let expected_effects =
                        pinned_registry_effects(players, id).unwrap_or_else(|| raw.effects.clone());
                    let actual_effects = reg.to_card_definition_for_players(players).effects;
                    assert_eq!(
                        actual_effects, expected_effects,
                        "{id} effects at {players}p diverge from the cards.rs raw definition \
                     (registry-merge forms B121/B102 are pinned exceptions)"
                    );
                }
            }

            // --- registry プール eligibility vs cards.rs カタログ ---
            let mut unexpected_eligible = Vec::new();
            for reg in registry.iter() {
                let in_catalog = catalog
                    .get(&reg.external_id)
                    .map(|raw_by_count| raw_by_count.contains_key(&players))
                    .unwrap_or(false);
                if pool.contains(reg.id) && !in_catalog {
                    unexpected_eligible.push(reg.external_id.clone());
                }
            }
            assert!(
            unexpected_eligible.is_empty(),
            "registry-eligible but absent from cards.rs catalog at {players}p: {unexpected_eligible:?}"
        );

            let ineligible: Vec<_> = registry
                .iter()
                .filter(|c| !pool.contains(c.id))
                .map(|c| c.external_id.clone())
                .collect();
            println!("{players}p pool-ineligible cards: {ineligible:?}");
        }

        // 修正1: `filter_effects_for_players` を run-grammar に統一後の 2p 投影。
        // 統一前は A155 -> [Grain@TravelingPlayers]、B144 -> [Wood@Hollow, Reed@ClayPit] と
        // 守衛直後の1効果のみを守衛して無防備化する設計欠陥があった。正しくは全員 []。
        for id in ["A155", "B142", "B144"] {
            let effects = registry
                .get_by_external(id)
                .unwrap_or_else(|| panic!("{id} missing from registry"))
                .to_card_definition_for_players(2)
                .effects;
            assert!(
            effects.is_empty(),
            "{id} 2-player projection must be [] after unifying with the run grammar, got {effects:?}"
        );
        }

        // 2p プリセットのハッシュは D054（main 側 +1 minor）と D026/E024（本 PR +2 minors）
        // の追加により 39 -> 41 defs（content_hash 再計測済み、意図的変更）。
        // 加えて C013 木製スライドハンマー（PR #487 merge、+1 minor）後に再々計測。
        // PR #452 union（D081/B016/A037、+3 minors: 48 -> 51 defs）後に再計測。
        // PR #472 merge（A025/A026 minors + A085/A087 occupations: 51 -> 55 defs）
        // 後に再計測。
        // A121 の ExtraLessons 発火追加後と、B050 の印刷点・B061 の職業前提の修正後に再計測。
        let preset = verified_basic_card_set(2).unwrap();
        // PR #671 merge (A040/B030/B038/B100: 55 -> 59 defs) 後に再計測。
        // #782: A042/A077の効果を印刷どおりに修正。59枚のIDと順序は不変。
        // PR #560: A005 は実行時の共通 pass-left 経路で処理する。基本プリセットの
        // 定義直列化は互換のため変更しない（content_hash 不変、59枚のIDと順序も不変）。
        assert_eq!(
            preset.content_hash(),
            "58491e865725a8362f89cb5dbc9dd5b71f2a9e9579a2d4e26b0c72e7f4619e83",
            "2-player preset content hash"
        );

        // 実測の pool 不適格セット @ b10a61a（main 追加で変動可）。
        // 2p: [A133, A143, A155, B142, B144]（A133/A143 は 3人+、A155 は 4人のみ、B142/B144 は 3人+ のみ；
        // Round 2 指摘対象は A155/B142/B144）。3p: [A155] のみ。4p: B102 は sheep2
        // 実装により eligible になり不適格セットから外れた。
        // A109（main 2026-11-21 追加）は全人数 eligible なのでいずれの不適格セットにも入らない。
        // 主アサーションは「cards.rs カタログと registry の person-count 整合」の欠落/過剰ゼロ
        //（上のループの field-parity チェック）であり、総数・不適格セットの厳密な列挙は
        // コメントの実測値を参照する。
        let pool2 = CardPool::new(&registry, 2);
        let ineligible_2: Vec<_> = registry
            .iter()
            .filter(|c| !pool2.contains(c.id))
            .map(|c| c.external_id.clone())
            .collect();
        for id in ["A133", "A143", "A155", "B142", "B144"] {
            assert!(
                ineligible_2.contains(&id.to_string()),
                "{id} must be pool-ineligible at 2 players"
            );
        }
        let pool3 = CardPool::new(&registry, 3);
        let ineligible_3: Vec<_> = registry
            .iter()
            .filter(|c| !pool3.contains(c.id))
            .map(|c| c.external_id.clone())
            .collect();
        assert!(
            ineligible_3.contains(&"A155".to_string()),
            "A155 must be pool-ineligible at 3 players"
        );
        let pool4 = CardPool::new(&registry, 4);
        let ineligible_4: Vec<_> = registry
            .iter()
            .filter(|c| !pool4.contains(c.id))
            .map(|c| c.external_id.clone())
            .collect();
        // B102 女性顧問 is now eligible at 4 players too (4p = Sheep 2 via the
        // existing OnPlayGainAnimal on-play auto-placement path), so it appears
        // in every player-count pool instead of being the only 4p dropout.
        let b102_id = registry
            .card_id("B102")
            .expect("B102 is in the default registry");
        assert!(
            !ineligible_4.contains(&"B102".to_string()),
            "B102 must be pool-eligible at 4 players (4p = sheep 2)"
        );
        assert!(
            pool2.contains(b102_id) && pool3.contains(b102_id) && pool4.contains(b102_id),
            "B102 must be pool-eligible at 2, 3 and 4 players"
        );
    }
}
