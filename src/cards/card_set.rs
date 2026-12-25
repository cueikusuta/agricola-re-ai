//! `CardDefinition`, `CardSet`, `CardState`, and player-count effect projection.
//! Split from `src/cards/mod.rs` (Issue #2113) with no behavior changes.

use super::*;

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
    /// Canonical constructor for building a [`CardSet`] from card definitions.
    pub fn new(definitions: Vec<CardDefinition>) -> Self {
        Self { definitions }
    }

    /// Seal this [`CardSet`] into an immutable, O(1)-indexed [`IndexedCardSet`].
    pub fn into_indexed(self) -> IndexedCardSet {
        IndexedCardSet::new(self)
    }

    /// Build an immutable, O(1)-indexed [`IndexedCardSet`] by cloning definitions.
    pub fn to_indexed(&self) -> IndexedCardSet {
        IndexedCardSet::new(self.clone())
    }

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
        let mut ids = std::collections::HashSet::with_capacity(self.definitions.len());
        for card in &self.definitions {
            if card.id.is_empty()
                || card.id.len() > 64
                || !card
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                || !ids.insert(card.id.as_str())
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
                        CardEffect::LazybonesReserveStables { spaces } => spaces.len() as u32,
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
                        // A113 異端教師: the placed under-crop vegetable
                        // grants no good by itself, so the resource-amount
                        // sanity check has nothing to measure and reports
                        // the neutral unit (same as A095/A115 above).
                        CardEffect::AfterWorkerSpaceAddUnderCrop => 1,
                        CardEffect::OnPlayGain { amount, .. }
                        // D097 無心する学生: begging markers taken on play.
                        | CardEffect::OnPlayGainBegging { amount }
                        | CardEffect::AfterWorkerGain { amount, .. }
                        | CardEffect::AfterImprovementGainAnimalIfMajor { amount, .. }
                        | CardEffect::AfterBakeBreadGainIfAnimal { amount, .. }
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
                        | CardEffect::BeforePayOccupationCostOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount }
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
                        | CardEffect::HardCluster2Card { .. }
                        | CardEffect::CardActionSpace { .. }
                        | CardEffect::OnPlayBuildFences
                        | CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement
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
                        | CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
                        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
                        | CardEffect::BeforeFinalHarvestTakeBoardBuildingResources
                        | CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
                        | CardEffect::StartRoundPlaceFoodAndPlayMinor { .. }
                        | CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
                        | CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
                        | CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
                        | CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
                        | CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
                        | CardEffect::AfterWorkerPairTakeOther { .. }
                        | CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
                        | CardEffect::AfterWorkerPairMoveFoodGainCattle { .. }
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
                        | CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. }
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
                        // C081: the dedicated after-worker scan grants at most
                        // one token per good per action, so the per-kind
                        // threshold list bounds the ceiling.
                        CardEffect::AfterAnyTakeGainFromCardStack { thresholds } => {
                            thresholds.len() as u32
                        }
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
                        // End-of-work-phase offers (E026) are actions and
                        // report the neutral unit for the sanity check
                        // (PR #919 chapter convention).
                        CardEffect::WorkPhaseEndOfferSow { .. } => 1,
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
                        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { amount, .. }
                        | CardEffect::AfterOtherPlayerRenovationToHouseGain { amount, .. }
                        | CardEffect::AfterOtherPlayerRoomBuildGain { amount, .. }
                        | CardEffect::OnPlayGainEachOtherPlayer { amount, .. } => *amount,
                        CardEffect::OnPlayGainAmountEqualRound { .. } => 1,
                        CardEffect::AfterWorkerSpacePlowFields { amount, .. } => *amount,
                        // C090/C091/D090: the per-use optional plow reports
                        // its printed plow amount like A018; D112's sow
                        // grant is an extra action and reports the neutral
                        // unit for the sanity check.
                        CardEffect::AfterWorkerSpaceOptionalPlow { amount, .. } => *amount,
                        CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => 1,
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
                        // B015: the printed free fence segment bounds the
                        // validation check (a single printed segment).
                        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
                            free_fence_segments,
                            ..
                        } => *free_fence_segments,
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
                        // On-play cumulative remaining-round tier table (A136
                        // 監督官): the largest row amount bounds the sanity
                        // check; empty tables and zero-amount rows report 0
                        // so the `amount == 0` bound rejects them.
                        CardEffect::OnPlayGainByRemainingRounds { rows, .. } => {
                            if rows.is_empty() || rows.iter().any(|(_, amount)| *amount == 0) {
                                0
                            } else {
                                rows.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                            }
                        }
                        CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        CardEffect::AfterOccupationBuildStableAtCounts { counts, .. } => {
                            counts.len().max(1) as u32
                        }
                        // B025: the bake grant carries no good amount; the
                        // sanity bound reports the neutral unit.
                        CardEffect::AfterOccupationBakeBread => 1,
                        CardEffect::ConvertAnimalToFoodBoar
                        | CardEffect::ConvertAnimalToFoodCattle
                        | CardEffect::CheckCardBecomesRoom
                        | CardEffect::HarvestFeedingExchange => 1,
                        CardEffect::OnPlayBuildMajorImprovement { .. }
                        | CardEffect::OnPlayBuildFireplace
                        | CardEffect::OnPlaySiteManagerPurchase
                        | CardEffect::OnPlayFurrows
                        | CardEffect::OnPlayCarriageTrip
                        | CardEffect::OnPlayRenovate { .. } => 1,
                        // Issue #573: immediate on-play actions/exchanges/
                        // purchases/constructions are actions, not direct
                        // supply grants; the neutral unit applies (same
                        // convention as the other OnPlay action variants).
                        CardEffect::OnPlayImmediateAction { .. } => 1,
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
                        // B168: the printed per-stabled-pasture animal gain
                        // bounds the sanity check like the other per-unit
                        // grants.
                        CardEffect::AfterRenovationGainPerStabledPasture {
                            animals_per_pasture,
                        } => *animals_per_pasture,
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
                        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { amount, .. }
                        | CardEffect::ReturningHomeGainIf { amount, .. } => *amount,
                        // A035 水泳教室: the printed per-newborn points bound
                        // the gain; negative printed values are rejected by
                        // the same `== 0` bound below.
                        CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                            points_per_newborn,
                            ..
                        } => u32::try_from(*points_per_newborn).unwrap_or(0),
                        // A029 ビールベンチ: the printed payment, bonus point
                        // and per-player grant are each 1; the payment bounds
                        // the bounded quantity (twin of the registry builder's
                        // amount arm).
                        CardEffect::ReturningHomeOptionalPayment { cost, .. }
                        | CardEffect::ReturningHomePaidFarmlandUse { cost } => {
                            cost.values().copied().max().unwrap_or(1)
                        }
                        // D010 コウノトリの巣: the printed food payment bounds
                        // the sanity check (twin of the registry builder's
                        // amount arm).
                        CardEffect::ReturningHomeOptionalFamilyGrowth { food_cost } => {
                            *food_cost
                        }
                        // D107 釣鐘鋳造師: the larger printed payout (3 food
                        // vs 1 bonus point) bounds the sanity check (twin of
                        // the registry builder's amount arm).
                        CardEffect::ReturningHomeDiscardAllClayChoice {
                            food_amount,
                            bonus_points,
                        } => (*food_amount).max(u32::try_from(*bonus_points).unwrap_or(0)),
                        // B139 森林科学者: the per-round gain is the larger of
                        // the two printed tiers (rounds 1-4 vs round 5+).
                        CardEffect::RoundEndGainIfBoardWoodEmpty {
                            food_rounds_1_4,
                            food_round_5_plus,
                        } => (*food_rounds_1_4).max(*food_round_5_plus),
                        // D079: the printed unit is one good per counted
                        // field/vegetable, so the dynamic total is
                        // state-dependent and the per-unit 1 bounds the
                        // sanity check.
                        CardEffect::RoundEndGainFromVegetables { .. } => 1,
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
                        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { amount, .. } => *amount,
                        CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { amount, .. } => *amount,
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
                        | CardEffect::AfterAnyWorkerQuarryGain { amount, .. }
                        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { amount, .. }
                        | CardEffect::HarvestStartGainIfFields { amount, .. }
                        | CardEffect::HarvestStartGain { amount, .. }
                        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => 1,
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
                        CardEffect::OnPlayEachPlayerChooseGain {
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
                        // The fee REPLACES the drawn occupation's own play
                        // cost (A003 ペーパーナイフ prints 「職業コストを払わず
                        // に出せる」 = fee 0), so it is not a grant amount:
                        // the bounded quantity is the one drawn occupation.
                        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                            (*food_cost).max(1)
                        }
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
                        // A082: one building resource per qualifying use.
                        // Chapter 1 round-start cards: no direct resource amount to validate
                        CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
                        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
                        | CardEffect::AfterWorkerOptionalTakeBuildingResource { .. }
                        | CardEffect::StartRoundPlowFieldIfHouse { .. }
                        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | CardEffect::ReturningHomeCopyEffect { .. }
                        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
                        // D097 無心する学生: one free occupation play per
                        // harvest — the returning-home resolver validates the
                        // hand choice, so the per-effect ceiling is the unit.
                        | CardEffect::HarvestStartFreeOccupation
                        // C092 秋の母: the returning-home resolver validates
                        // the empty room and the payment, so the per-effect
                        // ceiling is the unit.
                        | CardEffect::HarvestStartOptionalFamilyGrowth { .. }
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
                        | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking {
                            payloads, ..
                        }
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
                        // B076: the cancellation grants no good; the neutral
                        // unit applies like its round-start collection sibling.
                        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => 1,
                        // B065: the materialized placement pays 1 grain per round.
                        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => 1,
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
                        | CardEffect::NonHarvestRoundEndFoodDebt
                        // A070: the move lifts a printed single vegetable.
                        | CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => 1,
                        // A058 アスパラガスナイフ: the printed exchange grants
                        // 3 food (the 1 bonus point is not a supply resource);
                        // the taken vegetable leaves a field, not the supply.
                        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => 3,
                        // A041 キッチンスライサー: two goods are granted per
                        // upgrade; the larger printed amount bounds the check.
                        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                            (*wood).max(*vegetable)
                        }
                        CardEffect::OnPlayPlowField { .. } => 1,
                        // B132: no good-amount to validate (points only)
                        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | CardEffect::AfterWorkerSpaceBakeBread { .. }
                        | CardEffect::GrantActionAfterSpace { .. }
                        | CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
                        | CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. } => 1,
                        // B026 耕地の垣根: the granted Build Fences action
                        // grants no good by itself (the fences' wood is paid
                        // by the canonical builder), so the neutral unit
                        // applies.
                        | CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. }
                        // B027 工具箱: the post-turn workshop build grants
                        // no good by itself (the workshop's normal cost is
                        // paid by the canonical purchase), so the neutral
                        // unit applies.
                        | CardEffect::AfterTurnBuildWorkshopGrant => 1,
                        // D027 再教育: the post-renovation-turn swap grants no
                        // good by itself (it exchanges an owned major
                        // improvement against the market copy), so the
                        // neutral unit applies.
                        | CardEffect::AfterTurnRetrainingSwapOffer => 1,
                        // A048 削り馬: exchanges 1 wood for 3 food after a
                        // wood deposit meeting the threshold.
                        | CardEffect::AfterWoodDepositThresholdExchange => 3,
                        // B028: the printed return is exactly 2 wood.
                        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => 2,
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
                        | CardEffect::AfterWorkerSpaceSowOneField { .. }
                        // A131 工芸指南: the granted free occupation plays
                        // move no resource either; the same neutral unit
                        // applies.
                        | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => 1,
                        // A072 石灰肥料: the printed unit is one crop per
                        // planted field per Quarry use, so the dynamic total
                        // is state-dependent and the per-unit 1 bounds the
                        // sanity check.
                        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => 1,
                        CardEffect::HarvestFeedingGain { amount, .. }
                        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { amount, .. }
                        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestFeedingGainIfHouse { clay_amount, stone_amount, .. } => (*clay_amount).max(*stone_amount),
                        CardEffect::HarvestFeedingEndGainIfNoFood { gains } => {
                            if gains.is_empty() || gains.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            gains.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                        }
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
                        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
                            take_amount,
                            ..
                        } => *take_amount,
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
                        | CardEffect::AfterImprovementGainIfPrintedCost { amount, .. }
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
                        | CardEffect::NextHarvestFamilyGrowthWithRoom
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
                        CardEffect::Anytime(spec) => return !spec.action.valid_exchange(),
                        // C113 冬場の管理人: the purchased amount bounds the
                        // gain; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalExchange { gain_amount, .. } => {
                            *gain_amount
                        }
                        // B082 資産価値: each purchase option grants exactly one
                        // building resource; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalPurchase => 1,
                        // CardStackLoad places tokens on the card instead of
                        // granting them; the token count bounds the sanity
                        // check the same way a grant amount would.
                        // E146 転売人: gains the triggering improvement's
                        // printed cost, unknown at definition time; report
                        // the neutral unit like other non-resource effects
                        // (0 would fail the sanity range below).
                        CardEffect::AfterImprovementGainPrintedCost => 1,
                        // check the same way a grant amount would. The
                        // multiset sibling (C081) behaves identically.
                        CardEffect::CardStackLoad { tokens }
                        | CardEffect::CardStackLoadMultiset { tokens } => {
                            tokens.len().max(1) as u32
                        }
                        CardEffect::SpendResource { options, .. } => options
                            .iter()
                            .map(|opt| {
                                let g = opt
                                    .gain_goods
                                    .iter()
                                    .map(|(_, amt)| amt.max_static_hint())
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
                    matches!(effect, CardEffect::OnPlayGainPerStored { divisor: 0, .. })
                        || match effect {
                            CardEffect::Prerequisite {
                                rule: CardRequirement::RoundIn(filter),
                            }
                            | CardEffect::AfterRenovationInRounds { rounds: filter, .. }
                            | CardEffect::OnPlayGainInRounds { rounds: filter, .. }
                            | CardEffect::StartRoundGainInRounds { rounds: filter, .. }
                            | CardEffect::AfterWorkerGainInRounds { rounds: filter, .. }
                            | CardEffect::RoundEndGainFromVegetables { rounds: filter } => {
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
                                | CardEffect::BeforePayOccupationCostOptionalExchange {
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
||||||| f072375ef
            if !(-10..=20).contains(&card.points)
                || card
                    .cost
                    .iter()
                    .any(|(_, quantity)| *quantity == 0 || *quantity > 30)
                || card.effects.iter().any(|effect| {
                    let amount = match effect {
                        CardEffect::LazybonesReserveStables { spaces } => spaces.len() as u32,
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
                        // A113 異端教師: the placed under-crop vegetable
                        // grants no good by itself, so the resource-amount
                        // sanity check has nothing to measure and reports
                        // the neutral unit (same as A095/A115 above).
                        CardEffect::AfterWorkerSpaceAddUnderCrop => 1,
                        CardEffect::OnPlayGain { amount, .. }
                        // D097 無心する学生: begging markers taken on play.
                        | CardEffect::OnPlayGainBegging { amount }
                        | CardEffect::AfterWorkerGain { amount, .. }
                        | CardEffect::AfterImprovementGainAnimalIfMajor { amount, .. }
                        | CardEffect::AfterBakeBreadGainIfAnimal { amount, .. }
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
                        | CardEffect::BeforePayOccupationCostOptionalExchange {
                            give_amount: amount,
                            ..
                        }
                        | CardEffect::AfterWorkerOptionalDiscardForBuildingResource { amount }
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
                        | CardEffect::HardCluster2Card { .. }
                        | CardEffect::CardActionSpace { .. }
                        | CardEffect::OnPlayBuildFences
                        | CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement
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
                        | CardEffect::OnPlayRegisterBoardSpaceOccPayment { .. }
                        | CardEffect::OnPlayAddAnimalToSpaceAndGainPerSpaceAnimal { .. }
                        | CardEffect::BeforeFinalHarvestTakeBoardBuildingResources
                        | CardEffect::WorkPhaseStartTakeBuildingMaterialFromRichSpace
                        | CardEffect::StartRoundPlaceFoodAndPlayMinor { .. }
                        | CardEffect::AfterWorkerSpaceReturnOrPlaceExchange { .. }
                        | CardEffect::AfterWorkerSpacePlaceOnOtherAndExtraWorker { .. }
                        | CardEffect::AfterWorkerSpacePlaceAndBuildFences { .. }
                        | CardEffect::AfterWorkerForestReturnToPlayFreeOcc { .. }
                        | CardEffect::AfterWorkerAnySpaceTakeBuildingMaterial { .. }
                        | CardEffect::AfterWorkerPairTakeOther { .. }
                        | CardEffect::AfterWorkerAnimalSpaceLeaveOne { .. }
                        | CardEffect::AfterWorkerPairMoveFoodGainCattle { .. }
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
                        | CardEffect::HarvestStartTakeUnbuiltFencesAndBuild { .. }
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
                        // C081: the dedicated after-worker scan grants at most
                        // one token per good per action, so the per-kind
                        // threshold list bounds the ceiling.
                        CardEffect::AfterAnyTakeGainFromCardStack { thresholds } => {
                            thresholds.len() as u32
                        }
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
                        // End-of-work-phase offers (E026) are actions and
                        // report the neutral unit for the sanity check
                        // (PR #919 chapter convention).
                        CardEffect::WorkPhaseEndOfferSow { .. } => 1,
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
                        | CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom { amount, .. }
                        | CardEffect::AfterOtherPlayerRenovationToHouseGain { amount, .. }
                        | CardEffect::AfterOtherPlayerRoomBuildGain { amount, .. }
                        | CardEffect::OnPlayGainEachOtherPlayer { amount, .. } => *amount,
                        CardEffect::OnPlayGainAmountEqualRound { .. } => 1,
                        CardEffect::AfterWorkerSpacePlowFields { amount, .. } => *amount,
                        // C090/C091/D090: the per-use optional plow reports
                        // its printed plow amount like A018; D112's sow
                        // grant is an extra action and reports the neutral
                        // unit for the sanity check.
                        CardEffect::AfterWorkerSpaceOptionalPlow { amount, .. } => *amount,
                        CardEffect::AfterWorkerSpaceGrantSowOnSpace { .. } => 1,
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
                        // B015: the printed free fence segment bounds the
                        // validation check (a single printed segment).
                        CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
                            free_fence_segments,
                            ..
                        } => *free_fence_segments,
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
                        // On-play cumulative remaining-round tier table (A136
                        // 監督官): the largest row amount bounds the sanity
                        // check; empty tables and zero-amount rows report 0
                        // so the `amount == 0` bound rejects them.
                        CardEffect::OnPlayGainByRemainingRounds { rows, .. } => {
                            if rows.is_empty() || rows.iter().any(|(_, amount)| *amount == 0) {
                                0
                            } else {
                                rows.iter().map(|(_, amount)| *amount).max().unwrap_or(0)
                            }
                        }
                        CardEffect::OnPlayBuildStable { amount, .. } => *amount,
                        CardEffect::AfterOccupationBuildStableAtCounts { counts, .. } => {
                            counts.len().max(1) as u32
                        }
                        // B025: the bake grant carries no good amount; the
                        // sanity bound reports the neutral unit.
                        CardEffect::AfterOccupationBakeBread => 1,
                        CardEffect::ConvertAnimalToFoodBoar
                        | CardEffect::ConvertAnimalToFoodCattle
                        | CardEffect::CheckCardBecomesRoom
                        | CardEffect::HarvestFeedingExchange => 1,
                        CardEffect::OnPlayBuildMajorImprovement { .. }
                        | CardEffect::OnPlayBuildFireplace
                        | CardEffect::OnPlaySiteManagerPurchase
                        | CardEffect::OnPlayFurrows
                        | CardEffect::OnPlayCarriageTrip
                        | CardEffect::OnPlayRenovate { .. } => 1,
                        // Issue #573: immediate on-play actions/exchanges/
                        // purchases/constructions are actions, not direct
                        // supply grants; the neutral unit applies (same
                        // convention as the other OnPlay action variants).
                        CardEffect::OnPlayImmediateAction { .. } => 1,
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
                        // B168: the printed per-stabled-pasture animal gain
                        // bounds the sanity check like the other per-unit
                        // grants.
                        CardEffect::AfterRenovationGainPerStabledPasture {
                            animals_per_pasture,
                        } => *animals_per_pasture,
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
                        | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied { amount, .. }
                        | CardEffect::ReturningHomeGainIf { amount, .. } => *amount,
                        // A035 水泳教室: the printed per-newborn points bound
                        // the gain; negative printed values are rejected by
                        // the same `== 0` bound below.
                        CardEffect::ReturningHomeGainPointsPerNewbornFromSpace {
                            points_per_newborn,
                            ..
                        } => u32::try_from(*points_per_newborn).unwrap_or(0),
                        // A029 ビールベンチ: the printed payment, bonus point
                        // and per-player grant are each 1; the payment bounds
                        // the bounded quantity (twin of the registry builder's
                        // amount arm).
                        CardEffect::ReturningHomeOptionalPayment { cost, .. }
                        | CardEffect::ReturningHomePaidFarmlandUse { cost } => {
                            cost.values().copied().max().unwrap_or(1)
                        }
                        // D010 コウノトリの巣: the printed food payment bounds
                        // the sanity check (twin of the registry builder's
                        // amount arm).
                        CardEffect::ReturningHomeOptionalFamilyGrowth { food_cost } => {
                            *food_cost
                        }
                        // D107 釣鐘鋳造師: the larger printed payout (3 food
                        // vs 1 bonus point) bounds the sanity check (twin of
                        // the registry builder's amount arm).
                        CardEffect::ReturningHomeDiscardAllClayChoice {
                            food_amount,
                            bonus_points,
                        } => (*food_amount).max(u32::try_from(*bonus_points).unwrap_or(0)),
                        // B139 森林科学者: the per-round gain is the larger of
                        // the two printed tiers (rounds 1-4 vs round 5+).
                        CardEffect::RoundEndGainIfBoardWoodEmpty {
                            food_rounds_1_4,
                            food_round_5_plus,
                        } => (*food_rounds_1_4).max(*food_round_5_plus),
                        // D079: the printed unit is one good per counted
                        // field/vegetable, so the dynamic total is
                        // state-dependent and the per-unit 1 bounds the
                        // sanity check.
                        CardEffect::RoundEndGainFromVegetables { .. } => 1,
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
                        CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { amount, .. } => *amount,
                        CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { amount, .. } => *amount,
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
                        | CardEffect::AfterAnyWorkerQuarryGain { amount, .. }
                        | CardEffect::AfterAnyWorkerPigMarketGainAnimal { amount, .. }
                        | CardEffect::HarvestStartGainIfFields { amount, .. }
                        | CardEffect::HarvestStartGain { amount, .. }
                        | CardEffect::BeforeBakeBreadGainPerAccumulationWorker { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => 1,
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
                        CardEffect::OnPlayEachPlayerChooseGain {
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
                        // The fee REPLACES the drawn occupation's own play
                        // cost (A003 ペーパーナイフ prints 「職業コストを払わず
                        // に出せる」 = fee 0), so it is not a grant amount:
                        // the bounded quantity is the one drawn occupation.
                        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                            (*food_cost).max(1)
                        }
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
                        // A082: one building resource per qualifying use.
                        // Chapter 1 round-start cards: no direct resource amount to validate
                        CardEffect::AfterWorkerGainOtherAccumulationFood { .. }
                        | CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. }
                        | CardEffect::AfterWorkerOptionalTakeBuildingResource { .. }
                        | CardEffect::StartRoundPlowFieldIfHouse { .. }
                        | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                        | CardEffect::ReturningHomeCopyEffect { .. }
                        | CardEffect::ReturningHomePlayOccupationIfLessonsEmpty { .. }
                        // D097 無心する学生: one free occupation play per
                        // harvest — the returning-home resolver validates the
                        // hand choice, so the per-effect ceiling is the unit.
                        | CardEffect::HarvestStartFreeOccupation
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
                        | CardEffect::AfterRenovationPlaceOnRoundSpacesStacking {
                            payloads, ..
                        }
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
                        // B076: the cancellation grants no good; the neutral
                        // unit applies like its round-start collection sibling.
                        CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => 1,
                        // B065: the materialized placement pays 1 grain per round.
                        CardEffect::OnPlayPlaceGrainByPaidMaterial { .. } => 1,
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
                        | CardEffect::NonHarvestRoundEndFoodDebt
                        // A070: the move lifts a printed single vegetable.
                        | CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => 1,
                        // A058 アスパラガスナイフ: the printed exchange grants
                        // 3 food (the 1 bonus point is not a supply resource);
                        // the taken vegetable leaves a field, not the supply.
                        CardEffect::NonHarvestRoundEndTakeVegetableFromFieldExchange => 3,
                        // A041 キッチンスライサー: two goods are granted per
                        // upgrade; the larger printed amount bounds the check.
                        CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                            (*wood).max(*vegetable)
                        }
                        CardEffect::OnPlayPlowField { .. } => 1,
                        // B132: no good-amount to validate (points only)
                        CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 1,
                        CardEffect::AfterWorkerSpaceImprovementAction { .. }
                        | CardEffect::AfterWorkerSpaceBakeBread { .. }
                        | CardEffect::GrantActionAfterSpace { .. }
                        | CardEffect::AfterWorkerGrantSowIfFarmyardSpacesConverted { .. }
                        | CardEffect::AfterWorkerSpacePlaceStoneBuildFences { .. } => 1,
                        // B026 耕地の垣根: the granted Build Fences action
                        // grants no good by itself (the fences' wood is paid
                        // by the canonical builder), so the neutral unit
                        // applies.
                        | CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. }
                        // B027 工具箱: the post-turn workshop build grants
                        // no good by itself (the workshop's normal cost is
                        // paid by the canonical purchase), so the neutral
                        // unit applies.
                        | CardEffect::AfterTurnBuildWorkshopGrant => 1,
                        // D027 再教育: the post-renovation-turn swap grants no
                        // good by itself (it exchanges an owned major
                        // improvement against the market copy), so the
                        // neutral unit applies.
                        | CardEffect::AfterTurnRetrainingSwapOffer => 1,
                        // A048 削り馬: exchanges 1 wood for 3 food after a
                        // wood deposit meeting the threshold.
                        | CardEffect::AfterWoodDepositThresholdExchange => 3,
                        // B028: the printed return is exactly 2 wood.
                        CardEffect::AfterWorkerSpacePlaceWoodPlayOccupation { .. } => 2,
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
                        | CardEffect::AfterWorkerSpaceSowOneField { .. }
                        // A131 工芸指南: the granted free occupation plays
                        // move no resource either; the same neutral unit
                        // applies.
                        | CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => 1,
                        // A072 石灰肥料: the printed unit is one crop per
                        // planted field per Quarry use, so the dynamic total
                        // is state-dependent and the per-unit 1 bounds the
                        // sanity check.
                        CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => 1,
                        CardEffect::HarvestFeedingGain { amount, .. }
                        | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { amount, .. }
                        | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { amount, .. } => {
                            *amount
                        }
                        CardEffect::HarvestFeedingGainIfHouse { clay_amount, stone_amount, .. } => (*clay_amount).max(*stone_amount),
                        CardEffect::HarvestFeedingEndGainIfNoFood { gains } => {
                            if gains.is_empty() || gains.iter().any(|(_, n)| *n == 0 || *n > 30) {
                                return true;
                            }
                            gains.iter().map(|(_, amount)| *amount).max().unwrap_or(1)
                        }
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
                        CardEffect::WorkPhaseStartTakeFromAccumulationThreshold {
                            take_amount,
                            ..
                        } => *take_amount,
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
                        | CardEffect::AfterImprovementGainIfPrintedCost { amount, .. }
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
                        | CardEffect::NextHarvestFamilyGrowthWithRoom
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
                        CardEffect::Anytime(spec) => return !spec.action.valid_exchange(),
                        // C113 冬場の管理人: the purchased amount bounds the
                        // gain; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalExchange { gain_amount, .. } => {
                            *gain_amount
                        }
                        // B082 資産価値: each purchase option grants exactly one
                        // building resource; the paid food is a cost, not a grant.
                        CardEffect::AfterHarvestOptionalPurchase => 1,
                        // CardStackLoad places tokens on the card instead of
                        // granting them; the token count bounds the sanity
                        // check the same way a grant amount would.
                        // E146 転売人: gains the triggering improvement's
                        // printed cost, unknown at definition time; report
                        // the neutral unit like other non-resource effects
                        // (0 would fail the sanity range below).
                        CardEffect::AfterImprovementGainPrintedCost => 1,
                        // check the same way a grant amount would. The
                        // multiset sibling (C081) behaves identically.
                        CardEffect::CardStackLoad { tokens }
                        | CardEffect::CardStackLoadMultiset { tokens } => {
                            tokens.len().max(1) as u32
                        }
                        CardEffect::SpendResource { options, .. } => options
                            .iter()
                            .map(|opt| {
                                let g = opt
                                    .gain_goods
                                    .iter()
                                    .map(|(_, amt)| amt.max_static_hint())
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
                    matches!(effect, CardEffect::OnPlayGainPerStored { divisor: 0, .. })
                        || match effect {
                            CardEffect::Prerequisite {
                                rule: CardRequirement::RoundIn(filter),
                            }
                            | CardEffect::AfterRenovationInRounds { rounds: filter, .. }
                            | CardEffect::OnPlayGainInRounds { rounds: filter, .. }
                            | CardEffect::StartRoundGainInRounds { rounds: filter, .. }
                            | CardEffect::AfterWorkerGainInRounds { rounds: filter, .. }
                            | CardEffect::RoundEndGainFromVegetables { rounds: filter } => {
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
                                | CardEffect::BeforePayOccupationCostOptionalExchange {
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
            if has_invalid_card_structure(card.points, &card.cost, &card.effects) {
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

/// Immutable, O(1)-indexed wrapper around a [`CardSet`].
///
/// Because the inner [`CardSet`] is owned privately with no mutable accessors
/// (and deliberately no `DerefMut`), `definitions` and the ID lookup index can
/// never diverge after construction. `PartialEq`, `Eq`, `Serialize`, and
/// `Deserialize` depend solely on the underlying [`CardSet`], preserving
/// `definitions` ordering and `LOG_VERSION=5` `state_hash` compatibility.
#[derive(Clone)]
pub struct IndexedCardSet {
    set: CardSet,
    by_id: std::collections::HashMap<Box<str>, usize>,
}

impl std::fmt::Debug for IndexedCardSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IndexedCardSet")
            .field("set", &self.set)
            .finish()
    }
}

impl IndexedCardSet {
    /// Seal a [`CardSet`] behind an immutable boundary and build its O(1) ID index.
    ///
    /// When an unvalidated set contains duplicate IDs, the first definition index
    /// wins, matching [`CardSet::definition`]'s linear first-match semantics.
    pub fn new(set: CardSet) -> Self {
        let mut by_id = std::collections::HashMap::with_capacity(set.definitions.len());
        for (idx, card) in set.definitions.iter().enumerate() {
            if !by_id.contains_key(card.id.as_str()) {
                by_id.insert(card.id.as_str().into(), idx);
            }
        }
        Self { set, by_id }
    }

    /// Convenience constructor directly from a vector of definitions.
    pub fn from_definitions(definitions: Vec<CardDefinition>) -> Self {
        Self::new(CardSet::new(definitions))
    }

    /// Read-only view of the underlying [`CardSet`].
    pub fn card_set(&self) -> &CardSet {
        &self.set
    }

    /// Consume this indexed wrapper and return the underlying [`CardSet`],
    /// dropping the index so stale lookups are impossible.
    pub fn into_card_set(self) -> CardSet {
        self.set
    }

    /// Read-only slice of all card definitions in their original order.
    pub fn definitions(&self) -> &[CardDefinition] {
        &self.set.definitions
    }

    /// O(1) lookup by card ID.
    pub fn definition(&self, id: &str) -> Option<&CardDefinition> {
        self.by_id.get(id).map(|&idx| &self.set.definitions[idx])
    }

    /// O(1) index lookup into [`Self::definitions`] by card ID.
    pub fn definition_index(&self, id: &str) -> Option<usize> {
        self.by_id.get(id).copied()
    }

    pub fn enabled(&self) -> bool {
        self.set.enabled()
    }

    pub fn content_hash(&self) -> String {
        self.set.content_hash()
    }

    pub fn validate(&self, players: usize) -> Result<(), String> {
        self.set.validate(players)
    }

    /// Project the underlying set for `players` and return a freshly indexed wrapper.
    pub fn projected_for_players(&self, players: usize) -> Result<Self, String> {
        self.set.projected_for_players(players).map(Self::new)
    }
}

impl Default for IndexedCardSet {
    fn default() -> Self {
        Self::new(CardSet::default())
    }
}

impl std::ops::Deref for IndexedCardSet {
    type Target = CardSet;

    fn deref(&self) -> &Self::Target {
        &self.set
    }
}

impl AsRef<CardSet> for IndexedCardSet {
    fn as_ref(&self) -> &CardSet {
        &self.set
    }
}

impl From<CardSet> for IndexedCardSet {
    fn from(set: CardSet) -> Self {
        Self::new(set)
    }
}

impl From<IndexedCardSet> for CardSet {
    fn from(indexed: IndexedCardSet) -> Self {
        indexed.into_card_set()
    }
}

impl PartialEq for IndexedCardSet {
    fn eq(&self, other: &Self) -> bool {
        self.set == other.set
    }
}

impl Eq for IndexedCardSet {}

impl PartialEq<CardSet> for IndexedCardSet {
    fn eq(&self, other: &CardSet) -> bool {
        self.set == *other
    }
}

impl PartialEq<IndexedCardSet> for CardSet {
    fn eq(&self, other: &IndexedCardSet) -> bool {
        *self == other.set
    }
}

impl Serialize for IndexedCardSet {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.set.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for IndexedCardSet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        CardSet::deserialize(deserializer).map(Self::new)
    }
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
        // MultiType cards never sit in a starting hand, but every implemented
        // card must still occupy exactly one zone (validate_location_invariant),
        // so the undistributed remainder starts as undealt.
        undealt.extend(
            set.definitions
                .iter()
                .filter(|c| c.kind == CardKind::MultiType)
                .map(|c| c.id.clone()),
        );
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
                            // MultiType cards never sit in a starting hand
                            // (from_hands counts only the two printed kinds).
                            CardKind::MultiType => "multi type",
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
        let mut remaining: std::collections::HashSet<&str> = set
            .definitions
            .iter()
            .map(|card| card.id.as_str())
            .collect();
        // Duplicate definitions used to fail the final count check, but an
        // unknown or repeated location must still take precedence.
        let duplicate_definitions = remaining.len() != set.definitions.len();
        for id in self
            .undealt
            .iter()
            .chain(self.hands.iter().flatten())
            .chain(players.iter().flat_map(|player| player.played_cards.iter()))
            .chain(self.discarded.values().flatten())
        {
            if !remaining.remove(id.as_str()) {
                return Err("card missing, duplicate or unknown".into());
            }
        }
        if duplicate_definitions || !remaining.is_empty() {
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

#[cfg(test)]
mod location_tests {
    use super::*;
    use crate::card_zones::{
        discard_from_hand, handle_post_play_destination, play_from_hand, CardMoveCtx,
    };

    // Pre-#3405 implementation, including the order of errors on malformed inputs.
    fn reference(state: &CardState, set: &CardSet, players: &[Player]) -> Result<(), String> {
        if state.hands.len() != players.len() {
            return Err("card hand count mismatch".into());
        }
        for (&seat, discarded) in &state.discarded {
            if discarded.is_empty() || players.get(seat).is_none_or(|p| !p.has_discarded_from_hand)
            {
                return Err("discard zone must belong to a player with discard history".into());
            }
        }
        let mut all = BTreeSet::new();
        for id in state
            .undealt
            .iter()
            .chain(state.hands.iter().flatten())
            .chain(players.iter().flat_map(|player| player.played_cards.iter()))
            .chain(state.discarded.values().flatten())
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

    #[track_caller]
    fn check(state: &CardState, set: &CardSet, players: &[Player], expected: Result<(), &str>) {
        let old = reference(state, set, players);
        assert_eq!(old, expected.map_err(str::to_owned));
        assert_eq!(state.validate_location_invariant(set, players), old);
    }

    fn card(id: &str, kind: CardKind) -> CardDefinition {
        CardDefinition {
            id: id.into(),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    #[test]
    fn empty_and_dealt_partitions_match_reference() {
        let mut set = CardSet::default();
        for i in 0..30 {
            set.definitions
                .push(card(&format!("occ{i}"), CardKind::Occupation));
            set.definitions
                .push(card(&format!("minor{i}"), CardKind::MinorImprovement));
        }
        set.definitions.push(card("multi", CardKind::MultiType));

        for seats in 2..=4 {
            let players: Vec<_> = (0..seats).map(|seat| Player::new(seat, 0)).collect();
            let empty = CardSet::default();
            check(
                &CardState::deal(&empty, 3405, seats),
                &empty,
                &players,
                Ok(()),
            );

            let state = CardState::deal(&set, 3405, seats);
            assert!(state.undealt.iter().any(|id| id == "multi"));
            check(&state, &set, &players, Ok(()));
            state.validate(&set, &players).unwrap();
        }
    }

    #[test]
    fn played_passed_and_discarded_cards_match_reference() {
        let set = CardSet {
            definitions: vec![
                pass_left(card("pass", CardKind::MinorImprovement)),
                card("discard", CardKind::Occupation),
            ],
        };
        let mut state = CardState::deal(&set, 3405, 3);
        let mut players: Vec<_> = (0..3).map(|seat| Player::new(seat, 0)).collect();
        let mut ctx = CardMoveCtx {
            cards: &mut state,
            players: &mut players,
            improvement_market: &mut Vec::new(),
        };
        play_from_hand(&mut ctx, 0, "pass").unwrap();
        check(ctx.cards, &set, ctx.players, Ok(()));
        handle_post_play_destination(&mut ctx, &set, 0, "pass", 3).unwrap();
        assert_eq!(ctx.cards.hands[1], ["pass"]);
        check(ctx.cards, &set, ctx.players, Ok(()));
        discard_from_hand(&mut ctx, 0, "discard").unwrap();
        check(ctx.cards, &set, ctx.players, Ok(()));
        ctx.cards.validate_in_game(&set, ctx.players).unwrap();

        let bad_history = Err("discard zone must belong to a player with discard history");
        ctx.players[0].has_discarded_from_hand = false;
        check(ctx.cards, &set, ctx.players, bad_history);
        ctx.players[0].has_discarded_from_hand = true;
        ctx.cards.discarded.insert(0, vec![]);
        check(ctx.cards, &set, ctx.players, bad_history);
        ctx.cards.discarded.clear();
        ctx.cards.discarded.insert(3, vec!["discard".into()]);
        check(ctx.cards, &set, ctx.players, bad_history);
        check(
            ctx.cards,
            &set,
            &ctx.players[..2],
            Err("card hand count mismatch"),
        );
    }

    #[test]
    fn missing_unknown_and_duplicate_ids_match_reference() {
        let players = [Player::new(0, 0), Player::new(1, 0)];
        let definition = card("known", CardKind::Occupation);
        let mut set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut state = CardState::deal(&set, 3405, 2);
        let missing = Err("card partition is missing an implemented card");
        let invalid = Err("card missing, duplicate or unknown");
        state.hands[0].clear();
        check(&state, &set, &players, missing);
        state.undealt.push("unknown".into());
        check(&state, &set, &players, invalid);
        state.hands[0].push("known".into());
        state.undealt[0] = "known".into();
        check(&state, &set, &players, invalid);

        // With duplicate definitions, one location per distinct ID is still
        // short of the original definition count. Zone errors win first.
        set.definitions.push(definition);
        check(&state, &set, &players, invalid);
        state.undealt[0] = "unknown".into();
        check(&state, &set, &players, invalid);
        state.undealt.clear();
        check(&state, &set, &players, missing);
    }
}

#[cfg(test)]
mod indexed_card_set_tests {
    use super::*;

    fn sample_def(id: &str, kind: CardKind, points: i32) -> CardDefinition {
        CardDefinition {
            id: id.to_string(),
            kind,
            cost: vec![],
            points,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        }
    }

    #[test]
    fn indexed_lookup_matches_linear_for_known_unknown_and_duplicate_ids() {
        let first_dup = sample_def("DUP1", CardKind::Occupation, 1);
        let second_dup = sample_def("DUP1", CardKind::MinorImprovement, 5);
        let unique = sample_def("UNIQ", CardKind::MinorImprovement, 2);
        let raw = CardSet::new(vec![first_dup.clone(), unique.clone(), second_dup]);
        let indexed = raw.to_indexed();

        assert_eq!(indexed.definition("DUP1"), raw.definition("DUP1"));
        assert_eq!(indexed.definition("DUP1"), Some(&first_dup));
        assert_eq!(indexed.definition_index("DUP1"), Some(0));
        assert_eq!(indexed.definition("UNIQ"), raw.definition("UNIQ"));
        assert_eq!(indexed.definition_index("UNIQ"), Some(1));
        assert_eq!(indexed.definition("MISSING"), None);
        assert_eq!(indexed.definition_index("MISSING"), None);
        assert_eq!(indexed.definitions(), raw.definitions.as_slice());

        // Deserializing JSON containing duplicate IDs also rebuilds the index
        // with first-match semantics.
        let dup_json = serde_json::to_string(&raw).expect("serialize duplicate card_set");
        let dup_loaded: IndexedCardSet =
            serde_json::from_str(&dup_json).expect("deserialize duplicate indexed card_set");
        assert_eq!(dup_loaded.definition("DUP1"), Some(&first_dup));
        assert_eq!(dup_loaded.definition_index("DUP1"), Some(0));
        assert_eq!(dup_loaded.definition("UNIQ"), Some(&unique));
        assert_eq!(dup_loaded.definition("MISSING"), None);
    }

    #[test]
    fn indexed_preserves_equality_order_serde_json_and_content_hash() {
        let a = sample_def("C002", CardKind::Occupation, 0);
        let b = sample_def("C001", CardKind::MinorImprovement, 3);
        let set_ab = CardSet::new(vec![a.clone(), b.clone()]);
        let set_ba = CardSet::new(vec![b, a]);

        let idx_ab = IndexedCardSet::new(set_ab.clone());
        let idx_ba = IndexedCardSet::new(set_ba.clone());

        assert_eq!(idx_ab, set_ab);
        assert_eq!(set_ab, idx_ab);
        assert_ne!(idx_ab, idx_ba);
        assert_eq!(idx_ab.content_hash(), set_ab.content_hash());

        let raw_json = serde_json::to_string(&set_ab).expect("raw card_set json");
        let idx_json = serde_json::to_string(&idx_ab).expect("indexed card_set json");
        assert_eq!(idx_json, raw_json);

        let roundtrip: IndexedCardSet =
            serde_json::from_str(&idx_json).expect("deserialize indexed card_set");
        assert_eq!(roundtrip, idx_ab);
        assert_eq!(roundtrip.definition("C002"), set_ab.definition("C002"));
        assert_eq!(roundtrip.definition("C001"), set_ab.definition("C001"));
        assert_eq!(roundtrip.definition("NOPE"), None);
    }

    #[test]
    fn indexed_projection_matches_card_set_projection_across_player_counts() {
        for players in 2..=4 {
            let base = crate::cards::card_set_for_game(players, true);
            let indexed_base = base.to_indexed();
            let expected = base.projected_for_players(players).expect("raw projection");
            let actual = indexed_base
                .projected_for_players(players)
                .expect("indexed projection");
            assert_eq!(actual, expected);
            assert_eq!(actual.content_hash(), expected.content_hash());
            for def in &expected.definitions {
                assert_eq!(actual.definition(&def.id), expected.definition(&def.id));
            }
            assert_eq!(actual.definition("NON_EXISTENT_ID"), None);
        }

        // Non-vacuous error parity: projecting a 2p-only set onto 3p must fail
        // with the exact same error message.
        let mut two_player_only = sample_def("ONLY2P", CardKind::Occupation, 0);
        two_player_only.effects.push(CardEffect::Prerequisite {
            rule: CardRequirement::MaximumPlayers(2),
        });
        two_player_only.effects.push(CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 1,
        });
        let raw_2p = CardSet::new(vec![two_player_only]);
        let expected_err = raw_2p
            .projected_for_players(3)
            .expect_err("2p-only card must reject 3p projection");
        let actual_err = raw_2p
            .to_indexed()
            .projected_for_players(3)
            .expect_err("indexed 2p-only card must reject 3p projection");
        assert_eq!(actual_err, expected_err);
    }

    #[test]
    fn indexed_game_state_hash_save_load_default_and_replace_non_staleness() {
        let config = crate::model::Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        };
        let card_set = crate::cards::verified_basic_card_set(2).expect("verified 2p pool");
        let mut game = crate::model::Game::with_cards(config, card_set).expect("game with cards");
        let hash_before = game.state_hash();
        let saved = game.save_json().expect("save json");
        let loaded = crate::model::Game::load_json(&saved).expect("load json");
        assert_eq!(loaded.state_hash(), hash_before);
        assert_eq!(loaded.card_set, game.card_set);
        for def in loaded.card_set.definitions() {
            assert_eq!(
                loaded.card_set.definition(&def.id),
                loaded.card_set.card_set().definition(&def.id)
            );
        }

        // Replacing card_set must invalidate CACHED_CARD_SET_JSON and match a
        // fresh game's state_hash with the same replacement set.
        let replacement = CardSet::new(vec![sample_def("FRESH1", CardKind::Occupation, 2)]);
        game.replace_card_set(replacement.clone());
        let hash_after = game.state_hash();
        assert_ne!(hash_after, hash_before);
        assert_eq!(
            game.card_set.definition("FRESH1").map(|c| c.points),
            Some(2)
        );
        let fresh_copy = game.clone();
        assert_eq!(fresh_copy.state_hash(), hash_after);

        // Omitting `card_set` from Game JSON (serde default path) must construct
        // an empty, valid Arc<IndexedCardSet>.
        let cardless = crate::model::Game::new(crate::model::Config::default());
        let mut val: serde_json::Value =
            serde_json::from_str(&cardless.save_json().expect("cardless save"))
                .expect("parse save json");
        let obj = val.as_object_mut().expect("game json object");
        obj.remove("card_set");
        if let Some(log) = obj.get_mut("log").and_then(|v| v.as_object_mut()) {
            log.remove("card_set");
        }
        let deserialized: crate::model::Game =
            serde_json::from_value(val).expect("deserialize Game with omitted card_set");
        assert!(!deserialized.card_set.enabled());
        assert_eq!(deserialized.card_set.definition("A001"), None);
    }
}
