//! `CardRegistryBuilder` and effect-to-event indexing.
//! Split from `src/registry.rs` with no behavior changes.

use super::*;
use std::collections::BTreeSet;

/// Builder for CardRegistry (validated construction, then freeze).
#[derive(Debug, Default)]
pub struct CardRegistryBuilder {
    pub(super) cards: Vec<RegisteredCard>,
    pub(super) external_to_id: BTreeMap<String, CardId>,
    pub(super) id_to_index: BTreeMap<CardId, usize>,
    pub(super) event_index: EventIndex,
    pub(super) rules_semantic_version: String,
}

impl CardRegistryBuilder {
    pub fn new() -> Self {
        Self {
            cards: Vec::new(),
            external_to_id: BTreeMap::new(),
            id_to_index: BTreeMap::new(),
            event_index: EventIndex::new(),
            rules_semantic_version: "2016-revised-v1".to_string(),
        }
    }

    /// Set custom rules semantic version (for future rule changes).
    pub fn rules_semantic_version(mut self, version: String) -> Self {
        self.rules_semantic_version = version;
        self
    }

    /// Add a card definition with its review metadata.
    ///
    /// The external_id must be in the canonical A001–E168 list.
    /// Returns error if duplicate external_id or invalid ID.
    #[allow(clippy::too_many_arguments)]
    pub fn add_card(
        mut self,
        external_id: String,
        kind: CardKind,
        cost: Vec<(crate::model::Good, u32)>,
        points: i32,
        effects: Vec<crate::cards::CardEffect>,
        use_limit: Option<u32>,
        post_play: PostPlayDestination,
        review: CardReview,
    ) -> Result<Self, RegistryBuildError> {
        // Validate external ID is known
        let canonical = canonical_external_ids();
        if !canonical.contains(&external_id) {
            return Err(RegistryBuildError::UnknownExternalId(external_id));
        }

        // Assign stable CardId from canonical position (1-indexed)
        let card_id = CardId::from_raw(
            canonical
                .iter()
                .position(|id| id == &external_id)
                .ok_or_else(|| RegistryBuildError::UnknownExternalId(external_id.clone()))?
                as u16
                + 1,
        );

        // Check duplicates
        if self.external_to_id.contains_key(&external_id) {
            return Err(RegistryBuildError::DuplicateExternalId(external_id));
        }
        if self.id_to_index.contains_key(&card_id) {
            return Err(RegistryBuildError::DuplicateCardId(card_id.raw()));
        }

        let index = self.cards.len();
        let card = RegisteredCard {
            id: card_id,
            external_id: external_id.clone(),
            kind,
            cost,
            points,
            effects,
            use_limit,
            post_play,
            review,
        };

        self.cards.push(card);
        self.external_to_id.insert(external_id, card_id);
        self.id_to_index.insert(card_id, index);

        // Index by event kind (minimal: infer from effect types)
        // For Step 1, we index based on CardEffect variants present
        for effect in &self.cards[index].effects {
            let kind = match effect {
                crate::cards::CardEffect::LazybonesReserveStables { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerSpaceAddUnderCrop
                | crate::cards::CardEffect::AfterWorkerGain { .. }
                | crate::cards::CardEffect::AfterWorkerGainBundle { .. } => EventKind::WorkerPlaced,
                // t_128d1f02 action-space trigger chapter: all seven variants
                // are after-worker scans (worker placement sites).
                crate::cards::CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
                | crate::cards::CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
                | crate::cards::CardEffect::AfterWorkerAccumulationCountGain { .. }
                | crate::cards::CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
                | crate::cards::CardEffect::AfterWorkerGainByOtherAccumulation { .. }
                | crate::cards::CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfStockAtMost { .. }
                | crate::cards::CardEffect::AfterWorkerGainPerMarketAnimal { .. }
                | crate::cards::CardEffect::AfterWorkerGainPerBakingImprovement { .. }
                // C081 資源拠点: an after-worker take trigger (engine scan).
                | crate::cards::CardEffect::AfterAnyTakeGainFromCardStack { .. } => {
                    EventKind::WorkerPlaced
                }
                // t_45273004 action-space trigger chapter 2: the after-worker
                // round-card/choice rows scan the same worker-placement site;
                // the before-worker rows are indexed here too so their cards
                // register against WorkerPlaced (their dedicated dispatcher
                // ships with the follow-up before-worker chapter).
                crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
                | crate::cards::CardEffect::BeforePayOccupationCostOptionalExchange { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
                | crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
                | crate::cards::CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
                | crate::cards::CardEffect::AfterWorkerRoundGatedGain { .. }
                | crate::cards::CardEffect::AfterWorkerChoiceGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayGain { .. }
                | crate::cards::CardEffect::OnPlayGainPerStored { .. }
                | crate::cards::CardEffect::OnPlayGainIfHouse { .. }
                | crate::cards::CardEffect::OnPlayGainIfRoomCount { .. }
                | crate::cards::CardEffect::OnPlayGainByEmptyFields { .. }
                | crate::cards::CardEffect::OnPlayGainByAnimalTiers { .. }
                | crate::cards::CardEffect::OnPlayGainIfRemainingRounds { .. }
                | crate::cards::CardEffect::OnPlayGainByRemainingRounds { .. }
                | crate::cards::CardEffect::OnPlayFirstOccupationImprovementBonus
                | crate::cards::CardEffect::OnPlayUnstartedStageBonus
                | crate::cards::CardEffect::OnPlayPayAnimal { .. }
                | crate::cards::CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
                | crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                | crate::cards::CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
                | crate::cards::CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
                | crate::cards::CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
                | crate::cards::CardEffect::OnPlayGainPerImprovementPlayed { .. }
                | crate::cards::CardEffect::OnPlayGainPerCount { .. }
                | crate::cards::CardEffect::PlaceClayOnUnusedFarmyard
                | crate::cards::CardEffect::FreePlayRoundOneLaborStart
                | crate::cards::CardEffect::OpenAirFarmer
| crate::cards::CardEffect::OnPlayExchange { .. }
                                // B-deck on-play chapter 1
                                | crate::cards::CardEffect::OnPlayBuildPasture { .. }
                                | crate::cards::CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. }
                                | crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { .. }
                                | crate::cards::CardEffect::OnPlayGainByHandOccupationCount { .. }
                                | crate::cards::CardEffect::OnPlayExchangeGain { .. }
                                | crate::cards::CardEffect::OnPlayGainOrExchangeAnimal { .. }
                                | crate::cards::CardEffect::OnPlayGainEachWithAtLeast { .. }
                                // A006 納屋: per-matching-improvement gain is a
                                // play-time event.
                                | crate::cards::CardEffect::OnPlayGainPerMatchingImprovement { .. }
                                | crate::cards::CardEffect::OnPlayGainIfRound { .. }
                                | crate::cards::CardEffect::OnPlayGainIfPlayerCount { .. }
                                | crate::cards::CardEffect::OnPlayGainAmountEqualRound { .. }
                                | crate::cards::CardEffect::OnPlayGainEachOtherPlayer { .. }
                                | crate::cards::CardEffect::OnPlayChoiceGain { .. }
                                | crate::cards::CardEffect::OnPlayImmediateAction { .. }
                                | crate::cards::CardEffect::OnPlayEachPlayerChooseGain { .. }
                                | crate::cards::CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
                                | crate::cards::CardEffect::OnPlayAddGoodToSingleRemainingFields
                                | crate::cards::CardEffect::OnPlayPlowZigzagField
                                | crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { .. }
                                | crate::cards::CardEffect::OnPlayDiscardGrainFieldForWood { .. }
                                | crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
                                | crate::cards::CardEffect::OnPlayAddStoneToEmptyFields { .. }
                                | crate::cards::CardEffect::PostPlayPassLeft
                                | crate::cards::CardEffect::OnPlayPayAlternativeCost { .. }
                                | crate::cards::CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                                | crate::cards::CardEffect::OnPlayExchangeAnimal { .. }
                                | crate::cards::CardEffect::OnPlayGainWoodPerAccumulationSpace
                                | crate::cards::CardEffect::OnPlayBuyAnimalWithFood { .. }
                                | crate::cards::CardEffect::OnPlayExchangeUpTo { .. }
                                | crate::cards::CardEffect::OnPlaySowCrop { .. }
                                | crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. }
                                // A019/A044/A047/B020/B045/D043: the placement is a
                                // play-time event; the round-start collection
                                // is indexed below.
                                | crate::cards::CardEffect::OnPlayScheduleNonWoodHouse { .. }
                                | crate::cards::CardEffect::OnPlayPlaceOnRoundSpaces { .. }
                                | crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                                    ..
                                }
                                | crate::cards::CardEffect::OnPlayPlaceGrainByPaidMaterial { .. }
                                | crate::cards::CardEffect::OnPlayPlaceFoodOnChosenFutureRound
                                // D097 無心する学生: the begging marker is
                                // taken while the card is played.
                                | crate::cards::CardEffect::OnPlayGainBegging { .. } => {
                                    EventKind::CardPlayed
                                }
                                crate::cards::CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. } => {
                                    EventKind::CardPlayed
                                }
                                crate::cards::CardEffect::AfterImprovementPlayedGain { .. } => {
                    EventKind::ImprovementPlayed
                }
                crate::cards::CardEffect::StartRoundGain { .. } => EventKind::RoundStart,
                // A019/B020 (+ A044/A047/B045/D043): collected at each round start.
                crate::cards::CardEffect::StartRoundCollectOwnRoundSpace => EventKind::RoundStart,
                crate::cards::CardEffect::StartRoundGainIfFoodAtLeastRound { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundGainIfNoMinorPlayed { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundGainIfFamilyAndRooms { .. }
                | crate::cards::CardEffect::StartRoundGainIfLessonsOccupants { .. }
                | crate::cards::CardEffect::StartRoundGainIfAccumulationGrew { .. }
                | crate::cards::CardEffect::StartRoundGainIfAccumulationAtLeast { .. }
                | crate::cards::CardEffect::StartRoundGainIfNoHarvestAndAnimals { .. } => {
                    EventKind::RoundStart
                }
                // A015/A018/A021/A023/A024/B015 after_worker_space effects
                crate::cards::CardEffect::AfterWorkerSpaceBuildStable { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood { .. }
                // A072 石灰肥料: the field growth fires after the owner's
                // own Quarry use, like its sibling space-trigger family.
                | crate::cards::CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceOptionalPlow { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlowFields { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceFamilyGrowth { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceImprovementAction { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBakeBread { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceBuildRooms { .. } => {
                    EventKind::WorkerPlaced
                }
                // A095 釣り師: the granted Major-or-Minor Improvement action
                // follows the worker placement.
                crate::cards::CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                    ..
                } => EventKind::WorkerPlaced,
                // A115 森林官: the granted one-field sow follows the worker
                // placement.
                crate::cards::CardEffect::AfterWorkerSpaceSowOneField { .. } => {
                    EventKind::WorkerPlaced
                }
                // E115 種の下僕: the granted Bake Bread / Sow action follows
                // the worker placement.
                crate::cards::CardEffect::GrantActionAfterSpace { .. } => {
                    EventKind::WorkerPlaced
                }
                // A073 農業用肥料: the extra Sow action follows the worker
                // placement whose action converted the farmyard spaces.
                crate::cards::CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. } => {
                    EventKind::WorkerPlaced
                }
                // E015 釘入れかご: the stone placement and the granted
                // Build Fences action follow the worker placement on the
                // used wood accumulation space.
                crate::cards::CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. } => {
                    EventKind::WorkerPlaced
                }
                // B028 林学教育: the wood return and the granted free
                // occupation play follow the worker placement on the used
                // Forest accumulation space.
                crate::cards::CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => {
                    EventKind::WorkerPlaced
                }
                // B026 耕地の垣根: the optional Build Fences replacement
                // follows the worker placement on Grain Utilization.
                crate::cards::CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. } => {
                    EventKind::WorkerPlaced
                }
                // B027 工具箱: the post-turn workshop build offer follows the
                // worker placement that built the room/stable/fence.
                crate::cards::CardEffect::AfterTurnBuildWorkshopGrant => EventKind::WorkerPlaced,
                // D027 再教育: the post-renovation-turn swap offer follows the
                // worker placement that renovated the house.
                crate::cards::CardEffect::AfterTurnRetrainingSwapOffer => EventKind::WorkerPlaced,
                // A048 削り馬: the post-deposit wood threshold exchange follows
                // the worker placement that deposited wood.
                crate::cards::CardEffect::AfterWoodDepositThresholdExchange => {
                    EventKind::WorkerPlaced
                }
                // D074 王家の木材 (Royal Wood): the post-turn wood rebate follows
                // the worker placement that used Farm Expansion or built an
                // improvement.
                crate::cards::CardEffect::AfterTurnWoodPaidRefund { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::HarvestFieldGainIfNoMinorPlayed { .. } => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { .. } => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterOccupationGainPerFoodCost { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterOccupationGain { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::AfterOccupationBuildStableAtCounts { .. } => {
                    EventKind::CardPlayed
                }
                // B025 パン焼き棒: the bake grant follows the occupation play.
                crate::cards::CardEffect::AfterOccupationBakeBread => EventKind::CardPlayed,
                // B049 fires from dispatch_play's two after-play scans when an
                // occupation or an improvement is placed, so it is indexed under
                // the card-play event.
                crate::cards::CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                    ..
                } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestFieldGain { .. } => EventKind::Harvest,
                crate::cards::CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterHarvestGain { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::AfterHarvestGainIfAtLeast { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::AfterHarvestChooseGainIfAtLeast { .. } => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::AfterHarvestGainPointsIfHouse { .. } => {
                    EventKind::AfterHarvestComplete
                }
                // C113 冬場の管理人: "at the end of each harvest" — the same
                // harvest-tail site as the A145/C066 family.
                crate::cards::CardEffect::AfterHarvestOptionalExchange { .. } => {
                    EventKind::AfterHarvestComplete
                }
                // B082 資産価値: "after each harvest" — the same harvest-tail
                // site as C113 冬場の管理人.
                crate::cards::CardEffect::AfterHarvestOptionalPurchase => {
                    EventKind::AfterHarvestComplete
                }
                crate::cards::CardEffect::HarvestFieldOptionalExchange { .. } => EventKind::Harvest,
                // E146 転売人: the major-build half fires from the
                // clay-construction After scan; the minor-play half runs
                // through the engine's post-work hook and bypasses this
                // index entirely.
                crate::cards::CardEffect::AfterImprovementGainPrintedCost => {
                    EventKind::ClayConstruction
                }
                crate::cards::CardEffect::AfterClayConstructionGain { .. }
                | crate::cards::CardEffect::AfterRoomBuildGain { .. } => {
                    EventKind::ClayConstruction
                }
                // A131 工芸指南: the free-play offer fires from the same
                // major-improvement purchase dispatch as C115 種まき人.
                crate::cards::CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => {
                    EventKind::ClayConstruction
                }
                // D081 / B016 renovation follow-ups fire from the same clay
                                // construction dispatch as the legacy family.
                                crate::cards::CardEffect::AfterRenovationGain { .. }
                                | crate::cards::CardEffect::AfterRenovationGainPerStabledPasture { .. }
                                | crate::cards::CardEffect::AfterRenovationBuildStable { .. }
                                // A120 レンガ大工: the renovation half writes the round-space
                                // schedule, so it is indexed under the same clay-construction
                                // event (its collection half is the RoundStart variant).
                                | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpaces { .. }
                                | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpacesStacking { .. }
                                | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { .. }
                                | crate::cards::CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => {
                                    EventKind::ClayConstruction
                                }
                                // A041 キッチンスライサー: the fireplace -> hearth
                                // upgrade is detected at the same clay-construction
                                // After scan as the renovation follow-ups.
                                | crate::cards::CardEffect::AfterFireplaceUpgradeGain { .. }
                                | crate::cards::CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { .. } => {
                                    EventKind::ClayConstruction
                                }
                crate::cards::CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange { .. } => {
                    EventKind::ClayConstruction
                }
                crate::cards::CardEffect::AfterRenovationInRounds { .. } => {
                    EventKind::ClayConstruction
                }
                crate::cards::CardEffect::OnPlayGainInRounds { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::StartRoundGainInRounds { .. } => EventKind::RoundStart,
                crate::cards::CardEffect::AfterWorkerGainInRounds { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterHarvestBakeGain { .. } => EventKind::Bake,
                crate::cards::CardEffect::AfterWorkerGainIfUsed { .. }
                | crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed { .. }
                | crate::cards::CardEffect::AfterWorkerGainPerNewAnimal { .. }
                | crate::cards::CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayGainAnimal { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayPlowField { .. } => EventKind::CardPlayed,
                // A001/C002/E001: free stable builds fire at play time.
                crate::cards::CardEffect::OnPlayBuildStable { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayReturnStablesForGood { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OnPlayBuildFireplace
                | crate::cards::CardEffect::OnPlaySiteManagerPurchase
                | crate::cards::CardEffect::OnPlayFurrows
                | crate::cards::CardEffect::OnPlayCarriageTrip
                | crate::cards::CardEffect::OnPlayRenovate { .. }
                // A027 窯置き場: the granted fixed-cost oven build fires when
                // its card is played (spec `play: [on_play]`).
                | crate::cards::CardEffect::OnPlayBuildMajorImprovement { .. }
                // E094 預言者: the granted normal-cost fence action fires
                // when its card is played (spec effect `order: 1`).
                | crate::cards::CardEffect::OnPlayBuildFences
                // C072 収穫祭計画: the immediate field phase and granted
                // improvement action fire when its card is played.
                | crate::cards::CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterWorkerGainAnimal { .. }
                | crate::cards::CardEffect::AfterRoomBuildPlaceOnRoundSpaces { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlaceOnRoundSpaces { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterWorkerSpendPlowField { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerSpendAnimalExchange { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerScheduleFood { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::HarvestBreedingOptionalBuy { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
                | crate::cards::CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainPerAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerPayToScheduleFood { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalExchange { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalPayGoodGainAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterOwnFamilyGrowthGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerFifthPersonGain { .. } => EventKind::AfterFamilyGrowth,
                crate::cards::CardEffect::AfterOtherPlayerRenovationGain { .. }
                | crate::cards::CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { .. }
                | crate::cards::CardEffect::AfterOtherPlayerRenovationToHouseGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerRoomBuildGain { .. }
                | crate::cards::CardEffect::AfterRoomBuildPerRoomFoodPoints { .. }
                | crate::cards::CardEffect::AfterAnyWoodRoomBuildGain { .. } => EventKind::ClayConstruction,
                crate::cards::CardEffect::StockProtectorFencing { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::BeforeWorkerGainIfAccumulatedWood { .. } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterAnyWorkerGain { .. }
                | crate::cards::CardEffect::AfterOtherPlayerWorkerGain { .. }
                | crate::cards::CardEffect::AfterAnyWorkerWoodlandPairGain { .. }
                | crate::cards::CardEffect::AfterAnyWorkerQuarryGain { .. }
                | crate::cards::CardEffect::AfterAnyWorkerPigMarketGainAnimal { .. }
                | crate::cards::CardEffect::AfterAnyWorkerPigMarketGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnyWorkerOthersGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnyWorkerGainByCountIfNotActor { .. } => {
                    EventKind::WorkerPlaced
                }
                // A140 ショベル運搬人: after-worker dynamic-count effect.
                crate::cards::CardEffect::AfterWorkerGainOtherAccumulationFood { .. } => {
                    EventKind::WorkerPlaced
                }
                // A137 川辺の羊飼い: after-worker optional take from the paired space.
                crate::cards::CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                    EventKind::WorkerPlaced
                }
                // A082 労働証明書: after-worker optional take from any
                // qualifying building-resource accumulation space (any use).
                crate::cards::CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerOptionalBundleGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainIfOwnsAnimal { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainIfFencesAtLeastRound { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterAnimalAcquisitionBonusPoints { .. } => {
                    EventKind::WorkerPlaced
                }
                // B054 肥料運搬車: the per-stable food gain fires when the
                // owner's Sow action resolves.
                crate::cards::CardEffect::AfterSowGainPerStable { .. } => EventKind::AfterSow,
                // A079 園芸用くわ / C073 海藻肥料: both fire after the
                // owner's unconditional Sow resolves.
                crate::cards::CardEffect::AfterSowGainIfVegetableSown { .. }
                | crate::cards::CardEffect::AfterSowGainWithRoundAlternative { .. }
                // E071/E079: both halves fire when the owner's sow resolves.
                | crate::cards::CardEffect::AfterSowGainIfSownAtLeast { .. }
                | crate::cards::CardEffect::AfterSowExtraCropOnPastureAdjacent { .. } => {
                    EventKind::AfterSow
                }
                // B117 情報屋 / B160 飲み屋の亭主: both fire at the end of
                // the work phase, for every player.
                crate::cards::CardEffect::AfterWorkPhaseGainIfResourceGreaterThan { .. }
                | crate::cards::CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { .. }
                | crate::cards::CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { .. } => {
                    EventKind::WorkPhaseEnd
                }
                // C084 ライ麦飼料 family / B053 / D064 / A058 / A070: fires at
                // the round-end dispatch.
                crate::cards::CardEffect::SpecialBreed { .. }
                | crate::cards::CardEffect::NonHarvestRoundEndChooseExchange { .. }
                | crate::cards::CardEffect::NonHarvestRoundEndBakeBread
                | crate::cards::CardEffect::NonHarvestRoundEndFoodDebt
                | crate::cards::CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange
                | crate::cards::CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
                    EventKind::RoundEnd
                }
                // B139 森林科学者: fires at the round-end dispatch in EVERY
                // round (printed trigger: each round's Return Home phase,
                // harvest rounds included).
                crate::cards::CardEffect::RoundEndGainIfBoardWoodEmpty { .. } => {
                    EventKind::RoundEnd
                }
                // D079 Carrot Museum: fires at the round-end dispatch, but
                // only in the printed rounds (the condition scan gates the
                // round set).
                crate::cards::CardEffect::RoundEndGainFromVegetables { .. } => {
                    EventKind::RoundEnd
                }
                crate::cards::CardEffect::HarvestStartGainIfFields { .. }
                | crate::cards::CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex
                | crate::cards::CardEffect::HarvestStartGain { .. }
                | crate::cards::CardEffect::HarvestStartGainAnimalByFencedStables
                | crate::cards::CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. } => {
                    EventKind::Harvest
                }
                // Chapter 1 round-start cards
                crate::cards::CardEffect::StartRoundPlowFieldIfHouse { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                | crate::cards::CardEffect::StartRoundPlaceFoodAndPlayMinor { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace => {
                    EventKind::WorkPhaseStart
                }
                crate::cards::CardEffect::BeforeFinalHarvestTakeBoardBuildingResources => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
                | crate::cards::CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
                | crate::cards::CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
                | crate::cards::CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
                | crate::cards::CardEffect::AfterWorkerPairTakeOther { .. }
                | crate::cards::CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
                | crate::cards::CardEffect::AfterWorkerPairMoveFoodGainCattle { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::StartRoundPlayCardIfStoneHouse { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundExchangeForFoodAndPoints { .. } => {
                    EventKind::RoundStart
                }
                crate::cards::CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => {
                                    EventKind::RoundStart
                                }
                                // A076/B070/B089/B110/A096/B116/C103/E102 round-start and
                                // preparation-phase cards fire at the round-start dispatch
                                // (the accumulation refill is the end of the preparation
                                // phase, and it runs immediately before the dispatch).
                                crate::cards::CardEffect::StartRoundBuyCropsIfHarvestRound { .. }
                                | crate::cards::CardEffect::StartRoundGainIfStoneStock { .. }
                                | crate::cards::CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
                                | crate::cards::CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
                                | crate::cards::CardEffect::StartRoundBuildStableIfStoneHouse { .. }
                                | crate::cards::CardEffect::StartRoundChooseExchange { .. }
                                | crate::cards::CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
                                    EventKind::RoundStart
                                }
                                // A076 わら粘土: the work phase opens after the preparation
                                // phase and before the first worker placement.
                                crate::cards::CardEffect::WorkPhaseStartOptionalExchange { .. }
                                | crate::cards::CardEffect::WorkPhaseStartGain { .. }
                                | crate::cards::CardEffect::WorkPhaseStartGainPointsIfResources { .. }
                                | crate::cards::CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => {
                                    EventKind::WorkPhaseStart
                                }
                                crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker { .. }
                                | crate::cards::CardEffect::BeforeBakeOptionalExchange { .. } => {
                                    EventKind::BeforeBakeBread
                                }
                                crate::cards::CardEffect::BeforeBakeBreadOptionalExchange { .. } => {
                                    EventKind::BeforeBakeBread
                                }
                                crate::cards::CardEffect::AfterBakeBreadOptionalExchange { .. } => {
                                    EventKind::AfterBakeBread
                                }
                                // Paid in the canonical bake settlement, including granted bakes.
                                crate::cards::CardEffect::AfterBakeBreadGainIfAnimal { .. } => continue,
                // A065 is applied directly before the Sow payment; it is not
                // an after-worker event despite the legacy variant name.
                crate::cards::CardEffect::AfterSowGain { .. } => continue,
                crate::cards::CardEffect::AfterSowGainPerDistinctCrop { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterSowGainPerDistinctCropIncludingGrants { .. } => {
                    // A granted sow without a work space has its own dispatch.
                    self.event_index
                        .by_kind
                        .get_mut(&EventKind::AfterSow)
                        .unwrap()
                        .push(card_id);
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterWorkerBonusPoints { .. }
                | crate::cards::CardEffect::Passive {
                    rule: crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock,
                } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::Passive { .. }
                | crate::cards::CardEffect::Prerequisite { .. }
                | crate::cards::CardEffect::PlayCost { .. }
                | crate::cards::CardEffect::AdditionalPlayCostInRounds { .. } | crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                | crate::cards::CardEffect::EndGameBonus { .. }
                | crate::cards::CardEffect::AllPlayerEndGameBonus { .. }
                | crate::cards::CardEffect::HarvestFeedingGain { .. }
                | crate::cards::CardEffect::HarvestFeedingGainIfHouse { .. }
                | crate::cards::CardEffect::HarvestFeedingEndGainIfNoFood { .. }
                | crate::cards::CardEffect::HarvestFeedingOptionalExchange { .. }
                // E085 皮なめし職人 (Master Tanner): convert animal to food runs
                // at the engine's cooking-conversion sites
                // (`d_round_and_cooking_ops::e085_placement_allowance`); check
                // card becomes room is the live `Player::e085_counts_as_room`
                // condition inside `Player::housing_capacity`.
                | crate::cards::CardEffect::ConvertAnimalToFoodBoar
                | crate::cards::CardEffect::ConvertAnimalToFoodCattle
                | crate::cards::CardEffect::CheckCardBecomesRoom
                // E142 密輸業者 (Smuggler): harvest feeding exchange executed
                // plan-driven by `harvest::execute_harvest_feeding_exchanges`.
                | crate::cards::CardEffect::HarvestFeedingExchange
                | crate::cards::CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                    ..
                }
                | crate::cards::CardEffect::AnimalHolding { .. } => continue,
                crate::cards::CardEffect::OnPlayGainChoice { .. }
                | crate::cards::CardEffect::OnPlayPlowUpTo { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterWorkerPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterWorkerGainFromCard { .. }
                | crate::cards::CardEffect::AfterRenovationRestockCard { .. }
                | crate::cards::CardEffect::CardEmptyTrigger { .. }
                | crate::cards::CardEffect::CardThresholdTrigger { .. }
                | crate::cards::CardEffect::EndGameScoreFromCard { .. }
                | crate::cards::CardEffect::EndScoringGainVegetablesByCardSets
                | crate::cards::CardEffect::OnPlayOccupationGainAllFromCard { .. }
                | crate::cards::CardEffect::StartRoundGainFromCard { .. }
                | crate::cards::CardEffect::FeedingPhaseGainFromCard { .. }
                | crate::cards::CardEffect::AfterHarvestPlaceOnCard { .. }
                | crate::cards::CardEffect::OnPlayPlaceFieldTilesOnCard { .. }
                | crate::cards::CardEffect::AfterWorkerPlowExtraFromCard { .. }
                | crate::cards::CardEffect::OnPlayPlaceFencesOnCard { .. }
                | crate::cards::CardEffect::BuildFenceFreeFromCard { .. }
                | crate::cards::CardEffect::StartRoundCardChoice { .. }
                | crate::cards::CardEffect::AfterCardPlayGainFromCard { .. }
                | crate::cards::CardEffect::AfterMajorImprovementPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterAnyWorkerPlaceOnCard { .. }
                | crate::cards::CardEffect::MajorImprovementFreeFromCard { .. }
                | crate::cards::CardEffect::AfterRoomBuildPlaceOnCard { .. }
                | crate::cards::CardEffect::BeforeCookingImprovementMoveFromCard { .. }
                | crate::cards::CardEffect::AfterAnyImprovementPlaceOnCard { .. }
                | crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { .. }
                | crate::cards::CardEffect::FeedingPhaseGainPerCardCounter { .. }
                | crate::cards::CardEffect::GrowFamilyNoRoom
                | crate::cards::CardEffect::MoveAllCardCounterToSupply { .. }
                | crate::cards::CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                | crate::cards::CardEffect::BeforeBakeBreadGainPerAccumulationWorker { .. }
                | crate::cards::CardEffect::ReturningHomeGainIf { .. }
                | crate::cards::CardEffect::ReturningHomeCopyEffect { .. }
                | crate::cards::CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
                // A035 水泳教室: fired by the returning-home phase machinery,
                // not the generic event kinds.
                | crate::cards::CardEffect::ReturningHomeGainPointsPerNewbornFromSpace { .. }
                // A029 ビールベンチ: fired by the returning-home RoundEnd
                // machinery, not the generic event kinds.
                | crate::cards::CardEffect::ReturningHomeOptionalPayment { .. }
                | crate::cards::CardEffect::ReturningHomeOptionalFamilyGrowth { .. }
                // D107 釣鐘鋳造師: fired by the returning-home RoundEnd
                // machinery, not the generic event kinds.
                | crate::cards::CardEffect::ReturningHomeDiscardAllClayChoice { .. }
                // D018 蒸気鋤: fired by the AfterReturningHome machinery.
                | crate::cards::CardEffect::ReturningHomePaidFarmlandUse { .. }
                // D097 無心する学生: fired by the AfterReturningHome
                // machinery, not the generic event kinds.
                | crate::cards::CardEffect::HarvestStartFreeOccupation
                | crate::cards::CardEffect::Anytime(_) => continue,
                crate::cards::CardEffect::SpendResource { trigger, .. } => match trigger {
                    crate::cards::SpendResourceTrigger::AfterWorkerSpaces { .. } => {
                        EventKind::WorkerPlaced
                    }
                    crate::cards::SpendResourceTrigger::AfterBakeBread => EventKind::AfterBakeBread,
                    crate::cards::SpendResourceTrigger::HarvestStart
                    | crate::cards::SpendResourceTrigger::HarvestFieldPhase
                    | crate::cards::SpendResourceTrigger::HarvestFeeding => continue,
                },
                crate::cards::CardEffect::PlowField { trigger, .. } => match trigger {
                    crate::cards::PlowFieldTrigger::OnPlay
                    | crate::cards::PlowFieldTrigger::AfterMinorFromHand => EventKind::CardPlayed,
                    crate::cards::PlowFieldTrigger::AfterMajorImprovement => {
                        EventKind::ClayConstruction
                    }
                    crate::cards::PlowFieldTrigger::AfterWorkerSpaces { .. }
                    | crate::cards::PlowFieldTrigger::AfterWorkerSpacesIfUsed { .. }
                    | crate::cards::PlowFieldTrigger::BeforeUnconditionalSow
                    | crate::cards::PlowFieldTrigger::AfterAccumulatedAnimalsAccommodated => {
                        EventKind::WorkerPlaced
                    }
                },
                crate::cards::CardEffect::AfterImprovementGain { .. }
                | crate::cards::CardEffect::AfterImprovementChooseGain { .. } => {
                    EventKind::ClayConstruction
                }
                // D080 レンガハンマー: the owner's minor plays resolve inside
                // `dispatch_play`'s after-play scan (EventKind::CardPlayed) and
                // the owner's major builds at the engine's build sites, so the
                // generic phase scan never owns it (`conditions.rs` returns
                // false for the variant; a scan arm would double the stone).
                crate::cards::CardEffect::AfterImprovementGainIfPrintedCost { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::AfterFenceBuildStable { .. }
                | crate::cards::CardEffect::AfterFenceBuildExchange { .. }
                | crate::cards::CardEffect::AfterFencePlaceSheepOnLargePasture { .. }
                | crate::cards::CardEffect::AfterFenceNewPastureGain { .. }
                | crate::cards::CardEffect::AfterStableBuiltGainFood { .. }
                | crate::cards::CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. }
                | crate::cards::CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. }
                | crate::cards::CardEffect::AfterTurnMultipleStablesGainAnimal { .. }
                | crate::cards::CardEffect::AfterStableOrdinalGain { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::OnPlayGainByMajorImprovementsThresholds { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::HardCluster2Card { .. }
                | crate::cards::CardEffect::CardActionSpace { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::OnPlayGainPerRemainingRound { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OtherPlayerReactionCard { .. }
                | crate::cards::CardEffect::OtherPlayerInterruptCard { .. } => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::AfterOccupationPlayOrderReward { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::OnPlayGainBySpace { .. }
                | crate::cards::CardEffect::HarvestFinalBonusExchange { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestStartBuyAnimalPerPasture { .. }
                | crate::cards::CardEffect::BeforeFinalHarvestCollectAllBoardGoods => {
                    EventKind::Harvest
                }
                crate::cards::CardEffect::AfterClaySpacePlaceClayToPlow
                | crate::cards::CardEffect::AfterReedBankExchangeReedForVegetable
                | crate::cards::CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => {
                    EventKind::WorkerPlaced
                }
                crate::cards::CardEffect::HarvestFieldOptionalAddCrop { .. }
                | crate::cards::CardEffect::HarvestFieldBonusExchange { .. } => EventKind::Harvest,
                crate::cards::CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                    ..
                } => EventKind::CardPlayed,
                crate::cards::CardEffect::SkipNextHarvest
                | crate::cards::CardEffect::NextHarvestFamilyGrowthWithRoom
                | crate::cards::CardEffect::SowYieldDelta { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::ReplantLastCropAfterHarvest
                | crate::cards::CardEffect::StableFertilizerExtraHarvest => EventKind::Harvest,
                crate::cards::CardEffect::AfterWorkerOptionalMultiExchange { .. }
                | crate::cards::CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                    ..
                } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                    ..
                } => EventKind::WorkerPlaced,
                crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => {
                    EventKind::CardPlayed
                }
                crate::cards::CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => continue,
                // D126 畑の耕作者: the stack is created when the card is
                // played, so the event index treats it as a CardPlayed entry.
                // C081 資源拠点's multiset sibling behaves identically; its
                // take trigger lives on the dedicated after-worker scan, so
                // the registry needs no WorkerPlaced row for it.
                crate::cards::CardEffect::CardStackLoad { .. }
                | crate::cards::CardEffect::CardStackLoadMultiset { .. } => EventKind::CardPlayed,
                crate::cards::CardEffect::HarvestStartBasketCarrierPurchase { .. } => continue,
                // E140 荷馬車の運転手: an after-worker trigger on the owner's
                // own building-resource accumulation space use.
                crate::cards::CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => {
                    EventKind::WorkerPlaced
                }
                // B146 イリュージョニスト: the same spaces as E140.
                crate::cards::CardEffect::AfterWorkerOptionalDiscardForBuildingResource {
                    ..
                } => EventKind::WorkerPlaced,
                // E026 日時計: the end-of-work-phase sow offer fires at the
                // end of the work phase, once per allowed round (rounds 7
                // and 9 only).
                crate::cards::CardEffect::WorkPhaseEndOfferSow { .. } => {
                    EventKind::WorkPhaseEnd
                }
                #[cfg(test)]
                crate::cards::CardEffect::PendingProbe { .. } => continue,
            };
            self.event_index
                .by_kind
                .get_mut(&kind)
                .unwrap()
                .push(card_id);
        }

        Ok(self)
    }

    /// Validate all cards and build the immutable registry.
    pub fn freeze(self) -> Result<Arc<CardRegistry>, RegistryBuildError> {
        // Run structural validation on all cards (not player-count-dependent deck composition)
        self.validate_structure()?;

        // Check for duplicate definitions in the set
        let mut seen = BTreeSet::new();
        for card in &self.cards {
            if !seen.insert(card.external_id.clone()) {
                return Err(RegistryBuildError::DuplicateExternalId(
                    card.external_id.clone(),
                ));
            }
        }

        // Build final registry
        let registry = CardRegistry {
            cards: self.cards,
            external_to_id: self.external_to_id,
            id_to_index: self.id_to_index,
            event_index: self.event_index,
            rules_semantic_version: self.rules_semantic_version,
            digest: String::new(), // computed after
        };

        let digest = registry.compute_digest();
        Ok(Arc::new(CardRegistry { digest, ..registry }))
    }

    /// Structural validation: checks card definitions are well-formed without
    /// enforcing player-count-dependent deck composition (7 cards per kind per player).
    fn validate_structure(&self) -> Result<(), RegistryBuildError> {
        for card in &self.cards {
            if card.external_id.is_empty()
                || card.external_id.len() > 64
                || !card
                    .external_id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(RegistryBuildError::InvalidDefinition(format!(
                    "invalid card id: {}",
                    card.external_id
                )));
            }
            if !(-10..=20).contains(&card.points)
                || card
                    .cost
                    .iter()
                    .any(|(_, quantity)| *quantity == 0 || *quantity > 30)
                || card.effects.iter().any(|effect| {
                    let amount = match effect {
                        crate::cards::CardEffect::Anytime(spec) => {
                            return !spec.action.valid_exchange()
                        }
                        crate::cards::CardEffect::LazybonesReserveStables { spaces } => {
                            spaces.len() as u32
                        }
                        crate::cards::CardEffect::AfterWorkerGainBundle { spaces, goods } => {
                            if spaces.is_empty() || goods.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            goods.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                        }
                        crate::cards::CardEffect::AfterWorkerGainByOtherAccumulation { tiers } =>
                            tiers.iter().map(|rule| rule.reward_amount).max().unwrap_or(0),
                        crate::cards::CardEffect::OnPlayGainAnimal { .. } => 1,
                        crate::cards::CardEffect::AfterImprovementGainAnimalIfMajor { amount, .. }
                        | crate::cards::CardEffect::AfterBakeBreadGainIfAnimal { amount, .. } => *amount,
                        crate::cards::CardEffect::OnPlayGainChoice { .. } => 1,
                        crate::cards::CardEffect::HarvestBreedingOptionalBuy {
                            gain_amount, ..
                        } => *gain_amount,
                        crate::cards::CardEffect::AfterWorkerOptionalBuyBuildingResource {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterWorkerOptionalBuySpecificAnimal { food_cost, .. } => *food_cost,
                        // B139 森林科学者: the per-round gain is the larger of
                        // the two printed tiers (rounds 1-4 vs round 5+).
                        crate::cards::CardEffect::RoundEndGainIfBoardWoodEmpty {
                            food_rounds_1_4,
                            food_round_5_plus,
                        } => (*food_rounds_1_4).max(*food_round_5_plus),
                        // D079: one unit per counted field/vegetable bounds
                        // the sanity check (the CardSet::validate twin).
                        crate::cards::CardEffect::RoundEndGainFromVegetables { .. } => 1,
                        crate::cards::CardEffect::AfterWorkerOptionalBuyAnimalFromTable {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterAnimalMarketOptionalBuySameAnimal {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => 1,
                        // A113 異端教師: the placed under-crop vegetable
                        // grants no good by itself, so the resource-amount
                        // sanity check has nothing to measure and reports
                        // the neutral unit (same as A095/A115 above).
                        crate::cards::CardEffect::AfterWorkerSpaceAddUnderCrop => 1,
                        crate::cards::CardEffect::OnPlayGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerSpendPlowField { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerSpendAnimalExchange {
                            give_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainPerAnimal {
                            per: amount, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerPayToScheduleFood {
                            pay_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::BeforePayOccupationCostOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerOptionalDiscardForBuildingResource {
                            amount,
                        }
                        | crate::cards::CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                            amount,
                            ..
                        }
                        // D097 無心する学生: begging markers taken on play.
                        | crate::cards::CardEffect::OnPlayGainBegging { amount } => *amount,
                        crate::cards::CardEffect::OnPlayGainAmountEqualRound { .. } => 1,
                        crate::cards::CardEffect::EndGameBonus { .. }
                        | crate::cards::CardEffect::AllPlayerEndGameBonus { .. }
                        | crate::cards::CardEffect::Prerequisite { .. }
                        | crate::cards::CardEffect::PlayCost { .. }
                        | crate::cards::CardEffect::AdditionalPlayCostInRounds { .. } | crate::cards::CardEffect::PlayCostPerFamilyMember { .. }
                        | crate::cards::CardEffect::OnPlayPlowUpTo { .. }
                        | crate::cards::CardEffect::Passive { .. }
                        | crate::cards::CardEffect::PlaceClayOnUnusedFarmyard
                        | crate::cards::CardEffect::FreePlayRoundOneLaborStart
                        | crate::cards::CardEffect::OpenAirFarmer
                        | crate::cards::CardEffect::AfterWorkerScheduleFood { .. }
                        | crate::cards::CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                        | crate::cards::CardEffect::OnPlayFirstOccupationImprovementBonus
                        | crate::cards::CardEffect::OnPlayUnstartedStageBonus
                        | crate::cards::CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
                        | crate::cards::CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
                        | crate::cards::CardEffect::BeforeFinalHarvestTakeBoardBuildingResources
                        | crate::cards::CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
                        | crate::cards::CardEffect::StartRoundPlaceFoodAndPlayMinor { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
                        | crate::cards::CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
                        | crate::cards::CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
                        | crate::cards::CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
                        | crate::cards::CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
                        | crate::cards::CardEffect::AfterWorkerPairTakeOther { .. }
                        | crate::cards::CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
                        | crate::cards::CardEffect::AfterWorkerPairMoveFoodGainCattle { .. } => 1,
                        | crate::cards::CardEffect::OnPlayPayAnimal { .. }
                        | crate::cards::CardEffect::OnPlayGainPerCompletedRoundDiv { .. }
                        | crate::cards::CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { .. }
                        | crate::cards::CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
                        | crate::cards::CardEffect::HarvestFieldBonusExchange { .. }
                        | crate::cards::CardEffect::EndScoringGainVegetablesByCardSets
                        | crate::cards::CardEffect::HarvestFinalBonusExchange { .. } => 1,
                        | crate::cards::CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. } => 1,
                        | crate::cards::CardEffect::AfterWorkerOptionalMultiExchange { .. }
                        | crate::cards::CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                            ..
                        }
                        | crate::cards::CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                            ..
                        } => 1,
                                                // t_128d1f02 action-space trigger chapter: every tier row
                                                // grants one unit (or one animal), so the ceiling is 1.
                                                | crate::cards::CardEffect::AfterWorkerAnimalMarketAdjacentGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerOrdinalAccumulationGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerAccumulationCountGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainAnimalIfHomeEmpty { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainIfStockAtMost { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainPerMarketAnimal { .. }
                                                | crate::cards::CardEffect::AfterWorkerGainPerBakingImprovement { .. }
                                                // C081 資源拠点: one marker per qualifying
                                                // take; the on-play load carries the
                                                // printed 2 markers per kind.
                                                | crate::cards::CardEffect::AfterAnyTakeGainFromCardStack { .. } => 1,
                                                // t_45273004: fixed-amount before/after rows carry their
                                                // printed amount; choice rows are bounded option
                                                // lists reported as one unit.
                                                | crate::cards::CardEffect::BeforeWorkerGainIfRevealedInRounds { amount, .. }
                                                | crate::cards::CardEffect::BeforeWorkerGainIfAccumulatedWood { food: amount, .. }
                                                | crate::cards::CardEffect::StockProtectorFencing { wood: amount }
                                                | crate::cards::CardEffect::AfterWorkerGainIfRevealedInRounds { amount, .. }
                                                | crate::cards::CardEffect::BeforeWorkerGainIfMostRecentRoundCard { amount, .. }
                                                | crate::cards::CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { amount, .. } => *amount,
                                                crate::cards::CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                                                | crate::cards::CardEffect::AfterWorkerRoundGatedGain { .. }
                                                | crate::cards::CardEffect::AfterWorkerChoiceGain { .. }
                                                | crate::cards::CardEffect::AfterClaySpacePlaceClayToPlow
                                                | crate::cards::CardEffect::AfterReedBankExchangeReedForVegetable
                                                | crate::cards::CardEffect::BeforeFinalHarvestCollectAllBoardGoods
                                                | crate::cards::CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => 1,
                                                // End-of-work-phase offers
                                                // (E026) are actions: neutral
                                                // unit (PR #919 convention).
                                                crate::cards::CardEffect::WorkPhaseEndOfferSow { .. } => 1,
                                                #[cfg(test)]
                                                crate::cards::CardEffect::PendingProbe { .. } => 1,
                        | crate::cards::CardEffect::AnimalHolding { .. }
                        | crate::cards::CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. }
                        | crate::cards::CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => 1,
                        crate::cards::CardEffect::OnPlayGainPerStored { amount, .. }
| crate::cards::CardEffect::OnPlayGainIfHouse { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRoomCount { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRemainingRounds { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainEachWithAtLeast { amount, .. } => {
                            *amount
                        }
                        crate::cards::CardEffect::OnPlayGainByEmptyFields { tiers, .. }
                        | crate::cards::CardEffect::OnPlayGainByAnimalTiers { tiers, .. } => {
                            if tiers.is_empty() || tiers.iter().any(|(_, a)| *a == 0) {
                                0
                            } else {
                                tiers.iter().map(|(_, a)| *a).max().unwrap_or(0)
                            }
                        }
                        // On-play cumulative remaining-round tier table (A136
                        // 監督官): the largest row amount bounds the sanity
                        // check; empty tables and zero-amount rows report 0
                        // so the `amount == 0` bound rejects them (twin of
                        // the `CardSet::validate` arm).
                        crate::cards::CardEffect::OnPlayGainByRemainingRounds { rows, .. } => {
                            if rows.is_empty() || rows.iter().any(|(_, amount)| *amount == 0) {
                                0
                            } else {
                                rows.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                            }
                        }
                        crate::cards::CardEffect::StartRoundGain { amount, .. }
                        | crate::cards::CardEffect::StartRoundGainIfFoodAtLeastRound {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfNoMinorPlayed {
                            amount, ..
                        }
                        | crate::cards::CardEffect::HarvestFieldGainIfNoMinorPlayed {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayGainPerImprovementPlayed {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOccupationGainPerFoodCost {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterOccupationGain { amount, .. }
                        | crate::cards::CardEffect::HarvestFieldGain { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfUsed { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainPerNewAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainIfOwnsAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfFencesAtLeastRound { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast {
                            amount,
                            ..
                        } => *amount,
                        // E140: the food amount is read from the space use at
                        // resolution time, not fixed here; report the per
                        // resource multiplier so the sanity check still
                        // rejects a zero/absurd printed value.
                        crate::cards::CardEffect::AfterWorkerGainPerBuildingResourceTaken {
                            amount_per_resource,
                            ..
                        } => *amount_per_resource,
                        | crate::cards::CardEffect::AfterClayConstructionGain { amount, .. }
                        | crate::cards::CardEffect::AfterRoomBuildGain { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRenovationGain { amount, .. }
                                                                        // B168: the printed per-stabled-pasture
                                                                        // animal gain bounds the sanity check like
                                                                        // the other per-unit grants.
                                                                        | crate::cards::CardEffect::AfterRenovationGainPerStabledPasture {
                                                                            animals_per_pasture: amount,
                                                                        }
                                                                        | crate::cards::CardEffect::AfterRoomBuildPlaceOnRoundSpaces { amount, .. }
                                                                        | crate::cards::CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpaces { amount, .. }
                                                                        | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { amount, .. }
                                                                        | crate::cards::CardEffect::AfterHarvestBakeGain { amount }
                                                | crate::cards::CardEffect::OnPlayGainPerCount { amount, .. }
                                                | crate::cards::CardEffect::OnPlayGainIfHarvestsEqualOccupations { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestGain { amount, .. }
                                                | crate::cards::CardEffect::AfterHarvestGainIfAtLeast { amount, .. } => {
                                                    *amount
                                                }
                                                // C113 冬場の管理人: the purchased amount bounds the
                                                // gain; the paid food is a cost, not a grant.
                                                crate::cards::CardEffect::AfterHarvestOptionalExchange {
                                                    gain_amount,
                                                    ..
                                                } => {
                                                    *gain_amount
                                                }
                                                // B082 資産価値: each purchase option grants exactly one
                                                // building resource; the paid food is a cost, not a grant.
                                                crate::cards::CardEffect::AfterHarvestOptionalPurchase => 1,
                        // A041 キッチンスライサー: 一回の改良で二種の資源を得る。
                        // 両方の量が上限を超えるほど大きいことはないので、大きい量が上限となる。
                        crate::cards::CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                            (*wood).max(*vegetable)
                        }
                        crate::cards::CardEffect::AfterHarvestChooseGainIfAtLeast {
                            amount,
                            upgrade_amount,
                            ..
                        } => (*amount).max(*upgrade_amount),
                        // E099: bonus points are not a supply resource; the
                        // printed 1 point still participates in the sanity cap.
                        crate::cards::CardEffect::AfterHarvestGainPointsIfHouse {
                            points,
                            ..
                        } => *points,
                        crate::cards::CardEffect::HarvestFieldOptionalExchange {
                            gain_amount,
                            ..
                        } => *gain_amount,
                        crate::cards::CardEffect::OnPlayExchange { receive, .. } => {
                            // Each receive resource represents 1 unit; validate count
                            receive.len().max(1) as u32
                        }
                        // B016 builds a stable instead of granting goods; the
                        // resource-amount sanity check reports the neutral unit.
                        crate::cards::CardEffect::AfterRenovationBuildStable { .. }
                        | crate::cards::CardEffect::HarvestStartGainAnimalByFencedStables => 1,
                        crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                            amount,
                            ..
                        } => *amount,
                        crate::cards::CardEffect::BeforeBakeOptionalExchange {
                            gain_amount,
                            ..
                        } => *gain_amount,
                        // C084 / B053 / D064 / A070: non-harvest round-end
                        // effects (A070 moves a printed single vegetable).
                        crate::cards::CardEffect::SpecialBreed { .. }
                        | crate::cards::CardEffect::NonHarvestRoundEndChooseExchange { .. }
                        | crate::cards::CardEffect::NonHarvestRoundEndBakeBread
                        | crate::cards::CardEffect::NonHarvestRoundEndFoodDebt
                        | crate::cards::CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {
                            1
                        }
                        // A058 アスパラガスナイフ: the printed exchange grants
                        // 3 food; the 1 bonus point is not a supply resource.
                        crate::cards::CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => 3,
                        // B134: the food amount bounds the resource gain; the
                        // bonus points are not a supply resource.
                        crate::cards::CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                            food,
                            ..
                        } => *food,
                        crate::cards::CardEffect::AfterWorkerGainAnimal { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfRound { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainIfPlayerCount { amount, .. }
                        | crate::cards::CardEffect::AfterRoomBuildPerRoomFoodPoints { food: amount, .. }
                        | crate::cards::CardEffect::AfterAnyWoodRoomBuildGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerRenovationGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerRenovationToHouseGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerRoomBuildGain { amount, .. }
                        | crate::cards::CardEffect::OnPlayGainEachOtherPlayer { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerPigMarketGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerOthersGain { amount, .. }
                        | crate::cards::CardEffect::AfterOwnFamilyGrowthGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerFifthPersonGain { amount, .. }
                        | crate::cards::CardEffect::AfterOtherPlayerWorkerGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerWoodlandPairGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerQuarryGain { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerPigMarketGainAnimal { amount, .. }
                        | crate::cards::CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                            base_amount: amount, ..
                        }
                        | crate::cards::CardEffect::HarvestStartGainIfFields { amount, .. }
                        | crate::cards::CardEffect::HarvestStartGain { amount, .. }
                        | crate::cards::CardEffect::BeforeBakeBreadGainPerAccumulationWorker {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfFamilyAndRooms {
                            amount, ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfLessonsOccupants {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfAccumulationGrew {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfAccumulationAtLeast {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainIfNoHarvestAndAnimals {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterImprovementPlayedGain { amount, .. }
                        | crate::cards::CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                            amount, ..
                        }
                        // B054/B117/B160: fixed printed amounts (1) on the
                        // chapter-1 remaining-effect variants.
                        | crate::cards::CardEffect::AfterSowGainPerStable { amount, .. }
                        | crate::cards::CardEffect::AfterSowGainIfSownAtLeast { amount, .. }
                        | crate::cards::CardEffect::AfterSowExtraCropOnPastureAdjacent {
                            amount,
                        }
                        | crate::cards::CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::ReturningHomeGainIf { amount, .. }
                        | crate::cards::CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { amount, .. }
                        | crate::cards::CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
                            amount, ..
                        } => {
                            *amount
                        }
                        // A029 ビールベンチ: the printed payment, bonus point
                        // and per-player grant are each 1; the payment bounds
                        // the bounded quantity (twin of the `CardSet::validate`
                        // arm in cards/card_set.rs).
                        crate::cards::CardEffect::ReturningHomeOptionalPayment { cost, .. }
                        | crate::cards::CardEffect::ReturningHomePaidFarmlandUse { cost } => {
                            cost.values().copied().max().unwrap_or(1)
                        }
                        // D010 コウノトリの巣: the printed payment bounds
                        // the sanity check (twin of the kind-index `continue`
                        // arm above: the returning-home machinery owns it).
                        crate::cards::CardEffect::ReturningHomeOptionalFamilyGrowth {
                            food_cost,
                        } => *food_cost,
                        // D107 釣鐘鋳造師: the larger printed payout bounds
                        // the sanity check (twin of the `CardSet::validate`
                        // arm in cards/card_set.rs).
                        crate::cards::CardEffect::ReturningHomeDiscardAllClayChoice {
                            food_amount,
                            bonus_points,
                        } => (*food_amount).max(u32::try_from(*bonus_points).unwrap_or(0)),
                        // A035 水泳教室: the printed per-newborn points bound
                        // the gain; negative printed values are rejected by
                        // the same `== 0` bound below.
                        crate::cards::CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                            points_per_newborn,
                            ..
                        } => u32::try_from(*points_per_newborn).unwrap_or(0),
                        // C142: the owner's bundle total bounds the gain amount.
                        crate::cards::CardEffect::AfterWorkerOptionalBundleGain { owner_goods, .. } => {
                            owner_goods.iter().map(|(_, amount)| *amount).sum::<u32>()
                        }
                        // A137: one item moves from the paired space.
                        crate::cards::CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                            1
                        }
                        // A082: one building resource per qualifying use.
                        crate::cards::CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => {
                            1
                        }
                        crate::cards::CardEffect::OnPlayPlowField { fields, .. } => *fields,
                        crate::cards::CardEffect::OnPlayBuildPasture { .. } => 1,
                        // C135/E136: highest resource-tier amount (the optional
                        // fence half is non-resource metadata).
                        crate::cards::CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                            thresholds, ..
                        } => thresholds.iter().map(|(_, amt)| *amt).max().unwrap_or(0),
                        // The fee REPLACES the drawn occupation's own play
                        // cost (A003 ペーパーナイフ prints 「職業コストを払わず
                        // に出せる」 = fee 0), so it is not a grant amount:
                        // the bounded quantity is the one drawn occupation.
                        crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                            (*food_cost).max(1)
                        }
                        crate::cards::CardEffect::OnPlayGainByHandOccupationCount { .. } => 1,
                        // A006 納屋: every matching pair grants one unit, so
                        // the per-effect ceiling is 1.
                        crate::cards::CardEffect::OnPlayGainPerMatchingImprovement { .. }
                        | crate::cards::CardEffect::ReturningHomeCopyEffect { .. } => 1,
                        crate::cards::CardEffect::OnPlayExchangeGain {
                            give_amount,
                            receive_amount,
                            ..
                        } => (*give_amount).max(*receive_amount),
                        crate::cards::CardEffect::OnPlayGainOrExchangeAnimal {
                            gain_amount,
                            pay_amount,
                            ..
                        } => (*gain_amount).max(*pay_amount),
                        crate::cards::CardEffect::OnPlayDiscardGrainFieldForWood {
                            wood_per_grain,
                        } => *wood_per_grain,
                        crate::cards::CardEffect::OnPlayRebuildPasturesWithFreeFences {
                            free_fences,
                        } => u32::from(*free_fences),
                        crate::cards::CardEffect::OnPlayImmediateAction { .. } => 1,
                        crate::cards::CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations {
                            count,
                        } => u32::from(*count),
                        crate::cards::CardEffect::OnPlayAddGoodToSingleRemainingFields
                        | crate::cards::CardEffect::OnPlayPlowZigzagField
                        | crate::cards::CardEffect::OnPlayReturnWorkerFromSpace { .. } => 1,
                        crate::cards::CardEffect::OnPlayAddStoneToEmptyFields {
                            amount, ..
                        } => *amount,
                        crate::cards::CardEffect::OnPlayPayAlternativeCost { .. }
                        | crate::cards::CardEffect::OnPlaySowCrop { .. } => 1,
                        crate::cards::CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                        | crate::cards::CardEffect::OnPlayGainWoodPerAccumulationSpace => 6,
                        crate::cards::CardEffect::OnPlayExchangeAnimal { receive_amount, .. } => {
                            *receive_amount
                        }
                        crate::cards::CardEffect::OnPlayBuyAnimalWithFood { .. } => 1,
                        crate::cards::CardEffect::OnPlayExchangeUpTo { max_amount, .. } => {
                            *max_amount
                        }
                        crate::cards::CardEffect::OnPlayBarterBuildingResourcesForAnimals {
                            max_exchanges,
                        } => u32::from(*max_exchanges),
                        crate::cards::CardEffect::OnPlayChoiceGain { options } => {
                            options.iter().map(|o| o.amount).max().unwrap_or(1)
                        }
                        crate::cards::CardEffect::OnPlayEachPlayerChooseGain {
                            good_options,
                            animal_option,
                            owner_extra_amount,
                            ..
                        } => good_options
                            .iter()
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1)
                            .max(animal_option.map_or(1, |(_, amount)| amount))
                            .max(*owner_extra_amount),
                        crate::cards::CardEffect::OnPlayReturnStablesForGood {
                            amount_per_stable,
                            ..
                        } => *amount_per_stable,
                        // Zone-move metadata carries no gain amount.
                        crate::cards::CardEffect::PostPlayPassLeft => 1,
                        // A001/C002/E001: the on-play stable build carries its
                        // stable amount in the effect params.
                        crate::cards::CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        crate::cards::CardEffect::AfterOccupationBuildStableAtCounts {
                            counts,
                            ..
                        } => counts.len().max(1) as u32,
                        crate::cards::CardEffect::OnPlayBuildFireplace
                        | crate::cards::CardEffect::OnPlaySiteManagerPurchase
                        | crate::cards::CardEffect::OnPlayFurrows
                        | crate::cards::CardEffect::OnPlayCarriageTrip
                        | crate::cards::CardEffect::OnPlayRenovate { .. } => 1,
                        // A027: the fixed substitute-cost bundle bounds the sanity
                        // check (twin of `cards::CardSet::validate`'s match).
                        crate::cards::CardEffect::OnPlayBuildMajorImprovement { cost, .. } => {
                            cost.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                        }
                        // A140: the amount is read from the public
                        // accumulations at resolution time, not fixed here.
                        crate::cards::CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
                        // A152: the fee is validated by the returning-home resolver.
                        | crate::cards::CardEffect::ReturningHomePlayOccupationIfLessonsEmpty {
                            ..
                        }
                        // D097 無心する学生: the free-play offer is validated
                        // by the returning-home resolver.
                        | crate::cards::CardEffect::HarvestStartFreeOccupation
                        // Chapter 1 round-start cards: no direct resource amount to validate
                        | crate::cards::CardEffect::StartRoundPlowFieldIfHouse { .. }
                        | crate::cards::CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | crate::cards::CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                        | crate::cards::CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                        | crate::cards::CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                        | crate::cards::CardEffect::StartRoundPlaceFoodOnNextRoundSpaces {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterSowGain { amount, .. }
                        | crate::cards::CardEffect::AfterSowGainPerDistinctCrop { amount }
                        | crate::cards::CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount }
                        | crate::cards::CardEffect::AfterWorkerBonusPoints { amount, .. } => {
                            *amount
                        }
                        // A079: bundle total; C073: larger round-switch amount.
                        crate::cards::CardEffect::AfterSowGainIfVegetableSown { gains } => {
                            gains.iter().map(|(_, amount)| *amount).sum()
                        }
                        crate::cards::CardEffect::AfterSowGainWithRoundAlternative {
                            primary_amount,
                            alternate_amount,
                            ..
                        } => (*primary_amount).max(*alternate_amount),
                        // A019/A044/A047/B020/B045/D043: the payoff is per placed
                        // payload; a field tile pays no good (neutral unit).
                        crate::cards::CardEffect::OnPlayPlaceAlternatingPayloads {
                            first,
                            second,
                            ..
                        } => {
                            let amount = |payload: &crate::model::RoundSpacePayload| match payload {
                                crate::model::RoundSpacePayload::Good { amount, .. }
                                | crate::model::RoundSpacePayload::Animal { amount, .. } => *amount,
                                _ => 1,
                            };
                            amount(first).max(amount(second))
                        },
                        crate::cards::CardEffect::OnPlayScheduleNonWoodHouse { amount, .. } => *amount,
                        crate::cards::CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. }
                        | crate::cards::CardEffect::AfterRenovationPlaceOnRoundSpacesStacking {
                            payloads,
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                            payloads,
                            ..
                        } => {
                            payloads
                                .iter()
                                .map(|payload| match payload {
                                    crate::model::RoundSpacePayload::Good { amount, .. }
                                    | crate::model::RoundSpacePayload::Animal {
                                        amount, ..
                                    } => *amount,
                                    crate::model::RoundSpacePayload::FieldTile
                                    | crate::model::RoundSpacePayload::Stable
                                    | crate::model::RoundSpacePayload::Room
                                    | crate::model::RoundSpacePayload::Marker => 1,
                                })
                                .max()
                                .unwrap_or(1)
                        }
                        // E139: the placed food amount is the chosen round
                        // offset, at most 13 (round 1 -> round 14).
                        crate::cards::CardEffect::OnPlayPlaceFoodOnChosenFutureRound => 13,
                        crate::cards::CardEffect::StartRoundCollectOwnRoundSpace => 1,
                        // B076: the cancellation grants no good; the neutral
                        // unit applies like its round-start collection sibling.
                        crate::cards::CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => 1,
                        // B065: the materialized placement pays 1 grain per round.
                        crate::cards::CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => 1,
                        crate::cards::CardEffect::AfterRenovationInRounds {
                            goods, points, ..
                        }
                        | crate::cards::CardEffect::OnPlayGainInRounds { goods, points, .. }
                        | crate::cards::CardEffect::StartRoundGainInRounds {
                            goods, points, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainInRounds {
                            goods, points, ..
                        } => goods
                            .iter()
                            .map(|(_, a)| *a)
                            .max()
                            .unwrap_or(0)
                            .max(*points),
                        // B132: no good-amount to validate (points only)
                        crate::cards::CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        | crate::cards::CardEffect::HarvestFeedingGain { amount, .. } => *amount,
                        crate::cards::CardEffect::HarvestFeedingGainIfHouse {
                            clay_amount,
                            stone_amount,
                            ..
                        } => (*clay_amount).max(*stone_amount),
                        // D076 生活保護: post-feeding relief bundle
                        crate::cards::CardEffect::HarvestFeedingEndGainIfNoFood { gains } => {
                            if gains.is_empty() || gains.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                0
                            } else {
                                gains.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                            }
                        }
                        // E085 皮なめし職人 (Master Tanner): 1 food per conversion
                        crate::cards::CardEffect::ConvertAnimalToFoodBoar => 1,
                        crate::cards::CardEffect::ConvertAnimalToFoodCattle => 1,
                        // E085: card becomes room - no resource amount to validate (1 = valid non-zero sentinel)
                        crate::cards::CardEffect::CheckCardBecomesRoom => 1,
                        // E142 密輸業者 (Smuggler): up to 2 exchanges
                        crate::cards::CardEffect::HarvestFeedingExchange => 2,
                                                | crate::cards::CardEffect::HarvestFeedingOptionalExchange { options, .. } => {
                                                    options
                                                        .iter()
                                                        .map(|option| {
                                                            option.receive_food
                                                                + option.receive_points.max(0)
                                                                    as u32
                                                                + if option.receive_animal {
                                                                    1
                                                                } else {
                                                                    0
                                                                }
                                                        })
                                                        .max()
                                                        .unwrap_or(1)
                                                }
                        | crate::cards::CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                            amount, ..
                        } => *amount,
                        // A015/A018/A021/A023/A024 after_worker_space amounts
                        | crate::cards::CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => 1,
                        | crate::cards::CardEffect::AfterWorkerSpaceOptionalPlow { amount, .. } => {
                            *amount
                        }
                        | crate::cards::CardEffect::AfterWorkerSpacePlowFields { amount, .. } => {
                            *amount
                        }
                        | crate::cards::CardEffect::AfterWorkerSpaceFamilyGrowth {
                            food_amount,
                            ..
                        } => *food_amount,
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildStable {
                            wood_cost, ..
                        } => *wood_cost,
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
                            free_fence_segments,
                            ..
                        } => *free_fence_segments,
                        crate::cards::CardEffect::AfterWorkerSpaceBuildRooms {
                            reed_discount_per_room,
                            ..
                        } => *reed_discount_per_room,
                        // A072 石灰肥料: the printed unit is one crop per
                        // planted field per Quarry use, so the dynamic total
                        // is state-dependent and the per-unit 1 bounds the
                        // sanity check (twin of `cards::CardSet::validate`).
                        | crate::cards::CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | crate::cards::CardEffect::AfterWorkerSpaceBakeBread { .. }
                        | crate::cards::CardEffect::AfterOccupationBakeBread
                        | crate::cards::CardEffect::GrantActionAfterSpace { .. }
                        | crate::cards::CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
                        | crate::cards::CardEffect::AfterWorkerSpacePlaceStoneBuildFences {
                            ..
                        }
                        | crate::cards::CardEffect::AfterWorkerSpaceBuildFencesReplacement {
                            ..
                        }
                        // B027 工具箱: the post-turn workshop build grants no
                        // good by itself (the workshop's normal cost is paid
                        // by the canonical purchase), so the neutral unit
                        // applies.
                        | crate::cards::CardEffect::AfterTurnBuildWorkshopGrant => 1,
                        // D027 再教育: the post-renovation-turn swap grants no
                        // good by itself (it exchanges an owned major
                        // improvement against the market copy), so the
                        // neutral unit applies.
                        | crate::cards::CardEffect::AfterTurnRetrainingSwapOffer => 1,
                        // D074 王家の木材: the dynamic end-of-turn rebate has no
                        // printed per-event amount; the per-unit 1 bounds the
                        // sanity check (state-dependent, like D079).
                        | crate::cards::CardEffect::AfterTurnWoodPaidRefund { .. } => 1,
                        // A048 削り馬: exchanges 1 wood for 3 food after a
                        // wood deposit meeting the threshold.
                        | crate::cards::CardEffect::AfterWoodDepositThresholdExchange => 3,

                        // B028 林学教育: the printed return is exactly 2 wood.
                        crate::cards::CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => 2,
                                                // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
                        // C103/E102) and the work-phase-start card (A076): fixed printed
                        // amounts, so the sanity check reports them directly.
                        crate::cards::CardEffect::StartRoundGainIfStoneStock { amount, round14_amount, .. } => {
                            (*amount).max(*round14_amount)
                        }
                        | crate::cards::CardEffect::StartRoundGainIfStoneSpaceRevealed { amount, .. } => *amount,
                        | crate::cards::CardEffect::StartRoundGainIfReedBedReceivedReed { amount, .. } => *amount,
                        | crate::cards::CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => *wood_cost,
                        | crate::cards::CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => {
                            offers.iter().map(|o| o.gain_amount).max().unwrap_or(1)
                        }
                        | crate::cards::CardEffect::StartRoundChooseExchange { options } => options
                            .iter()
                            .flat_map(|o| o.receive.iter())
                            .map(|(_, amount)| *amount)
                            .max()
                            .unwrap_or(1),
                        | crate::cards::CardEffect::StartRoundBuyGoodForFamilyFood { .. } => 1,
                        | crate::cards::CardEffect::WorkPhaseStartOptionalExchange { give_amount, .. } => *give_amount,
                        | crate::cards::CardEffect::BeforeBakeBreadOptionalExchange { receive_amount, .. }
                        | crate::cards::CardEffect::AfterBakeBreadOptionalExchange { receive_amount, .. } => *receive_amount,
                        | crate::cards::CardEffect::WorkPhaseStartGain { amount, .. } => *amount,
                        | crate::cards::CardEffect::WorkPhaseStartGainPointsIfResources { points, .. } => *points,
                        | crate::cards::CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { take_amount, .. } => *take_amount,
                        crate::cards::CardEffect::OnPlayPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::AfterWorkerGainFromCard { amount, .. }
                        | crate::cards::CardEffect::AfterRenovationRestockCard {
                            refill_to: amount,
                            ..
                        }
                        | crate::cards::CardEffect::CardThresholdTrigger {
                            threshold: amount,
                            ..
                        }
                        | crate::cards::CardEffect::EndGameScoreFromCard {
                            points_per: amount,
                            ..
                        }
                        | crate::cards::CardEffect::StartRoundGainFromCard { amount, .. }
                        | crate::cards::CardEffect::AfterHarvestPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::OnPlayPlaceFieldTilesOnCard {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerPlowExtraFromCard {
                            max: amount,
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayPlaceFencesOnCard { amount, .. }
                        | crate::cards::CardEffect::BuildFenceFreeFromCard {
                            max: amount, ..
                        }
                        | crate::cards::CardEffect::StartRoundCardChoice {
                            food_move_amount: amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterCardPlayGainFromCard { amount, .. }
                        | crate::cards::CardEffect::AfterMajorImprovementPlaceOnCard {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterAnyWorkerPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::MajorImprovementFreeFromCard {
                            food_amount: amount,
                        }
                        | crate::cards::CardEffect::AfterRoomBuildPlaceOnCard { amount, .. }
                        | crate::cards::CardEffect::BeforeCookingImprovementMoveFromCard {
                            max: amount,
                        }
                        | crate::cards::CardEffect::AfterAnyImprovementPlaceOnCard {
                            amount, ..
                        }
                        | crate::cards::CardEffect::PlowField { amount, .. }
                        | crate::cards::CardEffect::AfterImprovementGain { amount, .. }
                        | crate::cards::CardEffect::AfterImprovementGainIfPrintedCost {
                            amount, ..
                        }
                        | crate::cards::CardEffect::AfterFenceBuildStable { amount, .. } => *amount,
                        // A131 工芸指南: the granted free occupation plays
                        // move no resource; the neutral unit bounds the
                        // sanity check (the CardSet::validate twin).
                        crate::cards::CardEffect::AfterCraftMajorImprovementPlayOccupations {
                            ..
                        } => 1,
                        crate::cards::CardEffect::AfterImprovementChooseGain { options } => {
                            options.iter().map(|(_, a)| *a).max().unwrap_or(0)
                        }
                        crate::cards::CardEffect::AfterFencePlaceSheepOnLargePasture {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterFenceNewPastureGain { amount, .. }
                        | crate::cards::CardEffect::AfterStableBuiltGainFood { amount, .. }
                        | crate::cards::CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { amount, .. }
                        | crate::cards::CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces {
                            amount,
                            ..
                        }
                        | crate::cards::CardEffect::AfterTurnMultipleStablesGainAnimal {
                            amount,
                            ..
                        } => *amount,
                        crate::cards::CardEffect::AfterFenceBuildExchange {
                            food_amount,
                            points,
                            ..
                        } => (*food_amount).saturating_add((*points).max(0) as u32),
                        crate::cards::CardEffect::AfterStableOrdinalGain { .. } => 1,
                        crate::cards::CardEffect::OnPlayGainByMajorImprovementsThresholds {
                            tiers,
                            ..
                        } => tiers.iter().map(|(_, a)| *a).max().unwrap_or(0),
                        crate::cards::CardEffect::HarvestFieldOptionalAddCrop { rule } => u32::from(rule.amount_per_field) * u32::from(rule.max_fields),
                        crate::cards::CardEffect::OtherPlayerReactionCard { .. } => 1,
                        crate::cards::CardEffect::SkipNextHarvest
                        | crate::cards::CardEffect::NextHarvestFamilyGrowthWithRoom
                        | crate::cards::CardEffect::ReplantLastCropAfterHarvest
                        | crate::cards::CardEffect::StableFertilizerExtraHarvest => 1,
                        crate::cards::CardEffect::SowYieldDelta { delta } => delta.unsigned_abs(),
                        crate::cards::CardEffect::OtherPlayerInterruptCard { .. } => 1,
                        crate::cards::CardEffect::HardCluster2Card { .. }
                        | crate::cards::CardEffect::CardActionSpace { .. } => 1,
                        crate::cards::CardEffect::OnPlayBuildFences => 1,
                        crate::cards::CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => 1,
                        crate::cards::CardEffect::OnPlayGainPerRemainingRound {
                            amount,
                            bonus_points,
                            ..
                        } => (*amount).max(*bonus_points),
                        crate::cards::CardEffect::AfterOccupationPlayOrderReward { rewards } => {
                            if rewards.is_empty()
                                || rewards.iter().any(|reward| match reward {
                                    crate::cards::OccupationOrderReward::Gain { amount, .. }
                                    | crate::cards::OccupationOrderReward::PlowField { amount } => {
                                        *amount == 0 || *amount > 30
                                    }
                                })
                            {
                                0
                            } else {
                                1
                            }
                        }
                        crate::cards::CardEffect::OnPlayGainBySpace {
                            on_space_amount,
                            other_amount,
                            ..
                        } => (*on_space_amount).max(*other_amount),
                        crate::cards::CardEffect::CardEmptyTrigger { .. }
                        | crate::cards::CardEffect::OnPlayOccupationGainAllFromCard { .. }
                        | crate::cards::CardEffect::FeedingPhaseGainFromCard { .. }
                        | crate::cards::CardEffect::FeedingPhaseGainPerCardCounter { .. }
                        | crate::cards::CardEffect::GrowFamilyNoRoom
                        | crate::cards::CardEffect::MoveAllCardCounterToSupply { .. }
                        | crate::cards::CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                        | crate::cards::CardEffect::BeforeHarvestDiscardFieldGrainForBoars {
                            ..
                        }
                        | crate::cards::CardEffect::HarvestStartBuyAnimalPerPasture { .. }
                        | crate::cards::CardEffect::HarvestStartBasketCarrierPurchase { .. }
                        | crate::cards::CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex
                        | crate::cards::CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. }
                        | crate::cards::CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                            ..
                        }
                        | crate::cards::CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { .. } => 1,
                        // A095 釣り師 grants an action, not goods: the
                        // resource-amount sanity check reports the neutral
                        // unit like the sibling after-worker space effects.
                        crate::cards::CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                            ..
                        }
                        // A115 森林官's granted sow grants no good either.
                        | crate::cards::CardEffect::AfterWorkerSpaceSowOneField { .. } => 1,
                        // D126 畑の耕作者: the effect places tokens on the card
                        // instead of granting them; the token count bounds the
                        // sanity check (the CardSet::validate twin). C081
                        // 資源拠点's multiset sibling behaves identically.
                        crate::cards::CardEffect::CardStackLoad { tokens }
                        | crate::cards::CardEffect::CardStackLoadMultiset { tokens } => {
                            tokens.len().max(1) as u32
                        }
                        // E146 転売人 gains the triggering improvement's
                        // printed cost, unknown at definition time; report
                        // the neutral unit like other dynamic gains.
                        crate::cards::CardEffect::AfterImprovementGainPrintedCost => 1,
                        crate::cards::CardEffect::SpendResource { options, .. } => options
                            .iter()
                            .map(|opt| {
                                let g = opt
                                    .gain_goods
                                    .iter()
                                    .map(|(_, a)| a.max_static_hint())
                                    .max()
                                    .unwrap_or(0);
                                let a = opt.gain_animal.map(|(_, n)| n).unwrap_or(0);
                                let p = u32::try_from(opt.gain_points.max(0)).unwrap_or(0);
                                g.max(a).max(p).max(1)
                            })
                            .max()
                            .unwrap_or(1),
                    };
                    amount == 0 || amount > 30
                })
                || card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::OnPlayGainPerStored { divisor: 0, .. }
                    ) || match effect {
                        crate::cards::CardEffect::Prerequisite {
                            rule: crate::cards::CardRequirement::RoundIn(filter),
                        }
                        | crate::cards::CardEffect::AfterRenovationInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::OnPlayGainInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::StartRoundGainInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::AfterWorkerGainInRounds {
                            rounds: filter, ..
                        }
                        | crate::cards::CardEffect::RoundEndGainFromVegetables {
                            rounds: filter,
                        } => filter.validate().is_err(),
                        _ => false,
                    } || matches!(
                        effect,
                        crate::cards::CardEffect::HarvestFieldGain {
                            rule: crate::cards::HarvestFieldRule::Animals { sheep_per: 0, .. }
                                | crate::cards::HarvestFieldRule::Animals { cattle_per: 0, .. },
                            ..
                        }
                    )
                })
            {
                return Err(RegistryBuildError::InvalidDefinition(format!(
                    "unsupported card cost, points, or effect: {}",
                    card.external_id
                )));
            }
        }
        Ok(())
    }

    /// Convert to legacy CardSet for validation/compat.
    #[allow(dead_code)]
    fn to_card_set(&self) -> CardSet {
        CardSet {
            definitions: self.cards.iter().map(|c| c.to_card_definition()).collect(),
        }
    }
}
