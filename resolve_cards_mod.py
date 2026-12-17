with open('src/cards/mod.rs', 'r') as f:
    content = f.read()

# Conflict 1: CardEffect enum variants
old1 = '''<<<<<<< HEAD
    /// After the owner uses any space matched by `matcher`, grant an
    /// additional Bake Bread action via `PendingKind::BakeBread` (e.g., C025
    /// Steam Machine). Appended at the enum tail for serde compatibility.
    AfterWorkerMatcherBakeBread {
        matcher: AccumulationMatcher,
    },
=======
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
    /// A167 種畜買い付け人 (Breeder Buyer): after a worker turn in which the
    /// owner builds at least `min_rooms` (1) room and at least `min_stables` (1)
    /// stable, gain 1 Sheep / Boar / Cattle according to their current house
    /// material (Wood / Clay / Stone).
    AfterWorkerBuildRoomAndStableGainAnimalByHouse {
        min_rooms: usize,
        min_stables: usize,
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
    /// Appended at the enum tail so existing serde variants, saved-game
    /// bytes and `CardSet::content_hash` stay byte-identical.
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
    /// C045 Stew: after using `space`, place `amount` of `good` on each of the
    /// next `rounds` round spaces.
    AfterWorkerSpacePlaceOnRoundSpaces {
        space: Space,
        good: Good,
        amount: u32,
        rounds: u8,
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
    /// A077: resolve the owner's immediate Pig Market gain before actor choices can pause.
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
    /// After this owner completes a major improvement, including exchanges.
    AfterImprovementGainAnimalIfMajor {
        animal: Animal,
        amount: u32,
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
>>>>>>> origin/main'''

new1 = '''    /// After the owner uses any space matched by `matcher`, grant an
    /// additional Bake Bread action via `PendingKind::BakeBread` (e.g., C025
    /// Steam Machine). Appended at the enum tail for serde compatibility.
    AfterWorkerMatcherBakeBread {
        matcher: AccumulationMatcher,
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
    /// A167 種畜買い付け人 (Breeder Buyer): after a worker turn in which the
    /// owner builds at least `min_rooms` (1) room and at least `min_stables` (1)
    /// stable, gain 1 Sheep / Boar / Cattle according to their current house
    /// material (Wood / Clay / Stone).
    AfterWorkerBuildRoomAndStableGainAnimalByHouse {
        min_rooms: usize,
        min_stables: usize,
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
    /// Appended at the enum tail so existing serde variants, saved-game
    /// bytes and `CardSet::content_hash` stay byte-identical.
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
    /// C045 Stew: after using `space`, place `amount` of `good` on each of the
    /// next `rounds` round spaces.
    AfterWorkerSpacePlaceOnRoundSpaces {
        space: Space,
        good: Good,
        amount: u32,
        rounds: u8,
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
    /// A077: resolve the owner's immediate Pig Market gain before actor choices can pause.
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
    /// After this owner completes a major improvement, including exchanges.
    AfterImprovementGainAnimalIfMajor {
        animal: Animal,
        amount: u32,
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
    },'''

if old1 in content:
    content = content.replace(old1, new1)
    print("Conflict 1 resolved")
else:
    print("Conflict 1 NOT FOUND")

with open('src/cards/mod.rs', 'w') as f:
    f.write(content)

print("Done writing cards/mod.rs (conflict 1)")