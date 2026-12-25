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
            if crate::cards::has_invalid_card_structure(card.points, &card.cost, &card.effects) {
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
