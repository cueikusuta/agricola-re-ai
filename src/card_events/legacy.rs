use super::*;
use crate::cards::CardSet;
use crate::model::Player;

// Legacy on-play gains and passives (called during cards::play).
// `kind`/`extra_food` are accepted to mirror the legacy `cards::play`
// signature used by the equivalence tests; the legacy effect loop never
// read them (cost payment happened before it in cards::play).
pub fn apply_on_play_effects_legacy(
    set: &CardSet,
    hand: &mut Vec<String>,
    player: &mut Player,
    id: &str,
    _kind: crate::cards::CardKind,
    _extra_food: u32,
) -> Result<(), String> {
    // This mirrors the original cards::play effect loop (Before phase effects)
    let card = set.definition(id).ok_or("unknown card")?;
    for effect in &card.effects {
        match effect {
            CardEffect::OnPlayGain { good, amount } => {
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("card resource overflow")?;
                player.supply.set(*good, next);
            }
            // D097 無心する学生: the begging marker is not a `Good`; the
            // legacy projection mirrors the live on-play projection
            // (`apply_on_play_with_receipts`) so AI card preference sees the
            // -3-point marker exactly once.
            CardEffect::OnPlayGainBegging { amount } => {
                player.begging = player.begging.saturating_add(*amount);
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
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(bonus)
                    .ok_or("resource overflow")?;
                player.supply.set(*good, next);
            }
            CardEffect::OnPlayGainIfHouse {
                house,
                rooms,
                good,
                amount,
            } if player.house == *house && player.rooms() == usize::from(*rooms) => {
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                player.supply.set(*good, next);
            }
            // B073 贈り物かご: only the table row whose room count matches
            // the owner exactly resolves; other rows grant nothing, so the
            // legacy path keeps parity with the dispatcher scan.
            CardEffect::OnPlayGainIfRoomCount {
                rooms,
                good,
                amount,
            } if player.rooms() == usize::from(*rooms) => {
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                player.supply.set(*good, next);
            }
            CardEffect::OnPlayGainByAnimalTiers {
                animal,
                good,
                tiers,
            } => {
                let amount = crate::cards::animal_threshold_gain(player, *animal, tiers);
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(amount)
                    .ok_or("resource overflow")?;
                player.supply.set(*good, next);
            }
            CardEffect::OnPlayGainByEmptyFields { good, tiers } => {
                let amount = crate::cards::resolve_threshold_tier(
                    crate::cards::empty_field_count(player),
                    tiers,
                );
                if amount > 0 {
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
            }
            CardEffect::OnPlayGainPerImprovementPlayed { good, amount } => {
                let count = crate::cards::improvement_count_in_front(set, player);
                let bonus = count
                    .checked_mul(*amount)
                    .ok_or("on-play card bonus overflow")?;
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(bonus)
                    .ok_or("resource overflow")?;
                player.supply.set(*good, next);
            }
            // A006 納屋: per-matching-improvement gain, mirrored from the
            // dispatcher handler so the legacy equivalence path grants the
            // same goods (owned pairs only, 1 unit each).
            CardEffect::OnPlayGainPerMatchingImprovement { pairs } => {
                for (improvement, good) in pairs {
                    if player.improvements.contains(improvement) {
                        let next = player
                            .supply
                            .get(*good)
                            .checked_add(1)
                            .ok_or("resource overflow")?;
                        player.supply.set(*good, next);
                    }
                }
            }
            CardEffect::Passive { rule } => match rule {
                crate::cards::PassiveRule::PastureCapacity(n) => player.pasture_capacity_bonus += n,
                crate::cards::PassiveRule::FutureBuildingSite => player.future_building_site = true,
                crate::cards::PassiveRule::FrameBuilderRoomAndRenovationSubstitution => {
                    player.frame_builder_substitution = true
                }
                crate::cards::PassiveRule::PalisadePerimeterFences => {
                    player.palisade_perimeter_fences = true
                }
                crate::cards::PassiveRule::FreeOuterEdgeFences => {
                    player.free_outer_edge_fences = true
                }
                crate::cards::PassiveRule::FreeFieldFencesOnce => {
                    player.free_field_fences_once = true
                }
                crate::cards::PassiveRule::TimberShingleMaker => player.timber_shingle_maker = true,
                crate::cards::PassiveRule::DisableOneStablePasture => {
                    player.must_have_empty_stable_pasture = true
                }
                crate::cards::PassiveRule::RequireEmptyPasture => {
                    player.must_have_empty_pasture = 1
                }
                crate::cards::PassiveRule::OrthogonalAdjacentWood => {
                    player.orthogonal_adjacent_wood = true
                }
                crate::cards::PassiveRule::ProhibitHandDiscard => {
                    player.prohibit_hand_discard = true
                }
                crate::cards::PassiveRule::TrackSheepAcquisition => {
                    // D036: tracking is done in engine.rs
                }
                crate::cards::PassiveRule::FenceWoodDiscount(n) => player.free_fence_wood += n,
                crate::cards::PassiveRule::ImprovementWoodDiscount(n) => {
                    player.improvement_wood_discount += n
                }
                crate::cards::PassiveRule::WoodenRoomCost(n) => player.wooden_room_cost = Some(*n),
                crate::cards::PassiveRule::RoomCost(n) => player.room_material_cost = Some(*n),
                crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
                    player.major_stone_discount_by_rooms = true
                }
                crate::cards::PassiveRule::StoneDiscount(n) => player.stone_cost_discount += n,
                crate::cards::PassiveRule::HousingSpace(n) => player.extra_housing += n,
                crate::cards::PassiveRule::FeedingDiscountPerPerson(n) => {
                    player.feeding_discount_per_person =
                        player.feeding_discount_per_person.saturating_add(*n)
                }
                crate::cards::PassiveRule::Swagman
                | crate::cards::PassiveRule::BassinetFirstOccupied
                | crate::cards::PassiveRule::LargeScaleFarmer
                | crate::cards::PassiveRule::JobContract
                | crate::cards::PassiveRule::BlockedFamilyGrowthUntilRound11 { .. } => {}
                // B151 小百姓: continuous rule, read live by the engine's
                // availability gates; nothing to accumulate on play.
                crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace => {}
                // C129 Second Spouse: occupancy-sharing gate read live by
                // engine `passive_shared_space_allowed`; nothing to set on
                // play.
                crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren => {}
                crate::cards::PassiveRule::ReuseRightNeighborLastSpace => {}
                crate::cards::PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound => {}
                // A026 Sleeping Corner / A085 Homekeeper / A087 Conservator:
                // flags are set here so Path 3 matches Path 1 and the engine path.
                crate::cards::PassiveRule::SleepingCornerWishForChildren => {
                    player.has_sleeping_corner = true;
                }
                crate::cards::PassiveRule::HomekeeperRoomCapacity => {
                    player.has_homekeeper = true;
                }
                crate::cards::PassiveRule::ConservatorWoodToStone => {
                    player.has_conservator = true;
                }
                crate::cards::PassiveRule::FirstRenovationStoneDiscount {
                    min_wooden_rooms,
                    discount,
                    direct_to_stone,
                } => {
                    let params = crate::model::FirstRenovationStoneDiscount {
                        min_wooden_rooms: *min_wooden_rooms,
                        discount: *discount,
                        direct_to_stone: *direct_to_stone,
                    };
                    player.first_renovation_stone = match player.first_renovation_stone {
                        None => Some(params),
                        Some(existing) => Some(crate::model::FirstRenovationStoneDiscount {
                            min_wooden_rooms: existing
                                .min_wooden_rooms
                                .min(params.min_wooden_rooms),
                            discount: existing.discount.saturating_add(params.discount),
                            direct_to_stone: existing.direct_to_stone || params.direct_to_stone,
                        }),
                    };
                }
                crate::cards::PassiveRule::AllowMajorViaMinor { .. }
                | crate::cards::PassiveRule::AllowMajorViaMinorScoped { .. }
                | crate::cards::PassiveRule::ScopedMajorDiscount { .. }
                | crate::cards::PassiveRule::OtherFieldGain(_)
                | crate::cards::PassiveRule::OwnFieldGain(_)
                | crate::cards::PassiveRule::ActionTiming(_)
                | crate::cards::PassiveRule::BeforeOccupationCost(_)
                | crate::cards::PassiveRule::BeforeOccupationCostCopyFoodCounter
                | crate::cards::PassiveRule::BeforeImprovementCostGain { .. }
                | crate::cards::PassiveRule::ForbidOccupationPlay
                | crate::cards::PassiveRule::IgnoreOccupationLessons
                | crate::cards::PassiveRule::IgnoreOccupationNeighborRound13
                | crate::cards::PassiveRule::IgnoreOccupationUrgentWishFirstPerson
                | crate::cards::PassiveRule::IgnoreOccupationWishForChildren
                | crate::cards::PassiveRule::IgnoreOccupationDayLaborerNonAccumulatingR1To9
                | crate::cards::PassiveRule::IgnoreOccupationStoneAndBuildingResource
                | crate::cards::PassiveRule::ConstructionReedForWood
                | crate::cards::PassiveRule::OrderedPlowPair
                | crate::cards::PassiveRule::CarpentersHammer
                | crate::cards::PassiveRule::MinorBakingSlot(_)
                | crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock => {}
                crate::cards::PassiveRule::HardworkingManPersonalSpace => {}
                // D021 男児希望: read live from the played card definitions by
                // the Meeting Place arm; the legacy projection writes nothing.
                crate::cards::PassiveRule::MinorActionFamilyGrowthSubstitute => {}
                crate::cards::PassiveRule::StoneRoomDiscount(n) => {
                    player.stone_room_cost_discount += n;
                }
                crate::cards::PassiveRule::RenovationReedDiscount(n) => {
                    player.renovation_reed_discount += n;
                }
                // E017 地ならし鋤: sown field stacks start lower (the same
                // rule `handle_passive` applies on the dispatcher path, so
                // both play routes agree).
                crate::cards::PassiveRule::SowFieldGoodsReduction { per_field } => {
                    player.sow_yield_delta =
                        player.sow_yield_delta.saturating_sub(*per_field as i32);
                }
                // C037 人工丘の集落: same latch the dispatcher path applies,
                // so both play routes agree.
                crate::cards::PassiveRule::FieldTileFoodCost(n) => {
                    player.field_tile_food_cost_per_tile =
                        player.field_tile_food_cost_per_tile.saturating_add(*n);
                }
                // C125 夜間労働者: the offer is created by the engine's
                // round-start path and read live through played-card scans.
                crate::cards::PassiveRule::BeforeWorkPhaseWorkerPlacement => {}
                crate::cards::PassiveRule::PastureWithoutStableBonus(n) => {
                    player.pasture_without_stable_bonus += n
                }
                crate::cards::PassiveRule::BuildStableAlternateCost { .. } => {}
                crate::cards::PassiveRule::LawnFertilizerSizeOne => {
                    player.lawn_fertilizer_size_one = true
                }
                crate::cards::PassiveRule::UnfencedStableBonus(n) => {
                    player.unfenced_stable_bonus += n
                }
                crate::cards::PassiveRule::PastureWithStableBonus(n) => {
                    player.pasture_with_stable_bonus += n
                }
                crate::cards::PassiveRule::ExtraSowCropPerField(n) => {
                    player.extra_sow_crop_per_field += n
                }
                crate::cards::PassiveRule::SheepBreedingRequirement(n) => {
                    player.sheep_breeding_requirement = Some(*n)
                }
                crate::cards::PassiveRule::SubstituteCost {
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
                crate::cards::PassiveRule::ForbidRenovation => {
                    player.renovation_forbidden = true;
                    crate::persistent_effects::register_action_prohibition(
                        player,
                        crate::persistent_effects::ActionProhibition::new(
                            id,
                            crate::persistent_effects::ActionProhibitionKind::ForbidRenovation,
                        ),
                    );
                }
                crate::cards::PassiveRule::CardHousingLatch => {
                    player.grant_card_housing(id);
                }
                // A127 間借り人: the temporary housing rule and its round-9
                // returning-home expiry are round-aware and registered by the
                // live `card_events::passive_handlers::handle_passive` route.
                crate::cards::PassiveRule::TemporaryHousing { .. } => {}
                crate::cards::PassiveRule::StrawThatchedRoof => {
                    crate::persistent_effects::register_cost_waiver(
                        player,
                        crate::persistent_effects::CostWaiverRule::c014_straw_thatched_roof(),
                    );
                }
                crate::cards::PassiveRule::HuntingTrophy => {
                    for rule in
                        crate::field_sow_occ_ops::SpaceScopedDiscountRule::d082_hunting_trophy()
                    {
                        crate::field_sow_occ_ops::register_space_scoped_discount(player, rule);
                    }
                }
                crate::cards::PassiveRule::WoodExpert => {
                    crate::field_sow_occ_ops::register_flexible_cost_substitution(
                        player,
                        crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::d117_wood_expert(),
                    );
                }
                crate::cards::PassiveRule::WorkingGloves => {
                    crate::alt_action_access::register_occupation_cost_substitution(
                        player,
                        crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves(),
                    );
                }
                crate::cards::PassiveRule::OneUnfencedStableCapacity3 => {
                    player.c089_stable_master = true;
                }
                crate::cards::PassiveRule::Millwright => {
                    for rule in
                        crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::d088_millwright()
                    {
                        crate::field_sow_occ_ops::register_flexible_cost_substitution(player, rule);
                    }
                }
                crate::cards::PassiveRule::CarpentersApprentice
                | crate::cards::PassiveRule::Bricklayer
                | crate::cards::PassiveRule::WoodenHutExtender
                | crate::cards::PassiveRule::ClayPlasterer
                | crate::cards::PassiveRule::ClaySupportsClayRoomCostOverride
                | crate::cards::PassiveRule::BunkBeds
                | crate::cards::PassiveRule::ForbidActionSpacesRevealedInRounds(_)
                | crate::cards::PassiveRule::ChimneySweep => {}
            },
            CardEffect::AnimalHolding { .. } | CardEffect::OnPlayGainAnimal { .. } => {}
            // A043: this is a post-worker scheduling effect, not an on-play
            // effect; the legacy play projection intentionally does nothing.
            CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces { .. } => {}
            // E108: post-fence-build scheduling, never an on-play grant.
            CardEffect::AfterFenceBuildPlaceFoodOnRoundSpaces { .. } => {}
            // A074: post-worker scheduling effect like A043, just with a
            // good parameter; the legacy play projection does nothing too.
            CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces { .. } => {}
            // B026 耕地の垣根: the optional Build Fences replacement is an
            // after-worker decision
            // (`PendingKind::AfterWorkerBuildFencesReplacement`), so the
            // legacy play projection intentionally does nothing here (the
            // legacy `cards::play` helper never re-scans after-worker
            // effects).
            CardEffect::AfterWorkerSpaceBuildFencesReplacement { .. } => {}
            // C168 動物捕り: the Day Laborer food replacement is an
            // after-worker optional decision (`after_worker_optional`
            // payload, `c168_day_laborer_animals` action), so the legacy
            // play projection intentionally does nothing here (the
            // legacy `cards::play` helper never re-scans after-worker
            // effects).
            CardEffect::AfterWorkerDayLaborerReplaceFoodWithAnimals { .. } => {}
            // B027 工具箱: the post-turn workshop build offer is an
            // after-worker decision
            // (`PendingKind::AfterTurnBuildWorkshop`), so the legacy play
            // projection intentionally does nothing here (the legacy
            // `cards::play` helper never re-scans after-worker effects).
            CardEffect::AfterTurnBuildWorkshopGrant => {}
            // C048 農園: the mandatory food grant belongs to the owner's
            // after-worker snapshot diff (the
            // `handle_after_turn_unused_farm_space_gain` path), so the
            // legacy play projection intentionally does nothing here (the
            // legacy `cards::play` helper never re-scans after-worker
            // effects). Listed explicitly so the legacy coverage guard
            // sees the variant's disposition.
            CardEffect::AfterTurnUnusedFarmSpaceGain { .. } => {}
            // B081 手引き車: the work-phase-start accumulation take is
            // resolved by the dedicated pass in
            // `dispatch_work_phase_start_with_accumulations`, not on play.
            CardEffect::WorkPhaseStartTakeFromAccumulationThreshold { .. } => {}
            // `SpendResource` never resolves inside the legacy on-play loop:
            // work-phase triggers pause through the dispatcher and harvest
            // triggers run plan-driven in src/harvest.rs. Listed explicitly so
            // the legacy coverage guard sees the variant's disposition.
            CardEffect::AfterImprovementGainPrintedCost => {}
            // E054 密輸品: the pay-1-building-resource-for-food offer is opened
            // by the dedicated minor-play hook and the clay-construction scan,
            // never as an on-play effect.
            CardEffect::AfterImprovementPayPrintedCostBuildingResourceForFood { .. } => {}
            CardEffect::SpendResource { .. } => {}
            // D153 裕福な男: the harvest-start bonus point is resolved by the
            // generic Harvest dispatcher scan
            // (`handle_harvest_start_gain_bonus_point_if_grain_fields_at_least_harvest_index`
            // in src/card_events/harvest.rs), never as an on-play effect; the
            // legacy play projection intentionally does nothing.
            CardEffect::HarvestStartGainBonusPointIfGrainFieldsAtLeastHarvestIndex => {}
            // C072 収穫祭計画: legacy parity with `cards::apply_on_play_effects`
            // — field-phase rewards and yields only (no market/hand here, so
            // the granted improvement action belongs to the production
            // `dispatch_play` scan).
            CardEffect::OnPlayRunFieldPhaseThenGrantMajorOrMinorImprovement => {
                harvest_field_rewards_legacy(set, player)?;
                crate::harvest::yield_field_phase_for_player(player, 0, set, None)?;
            }
            CardEffect::OnPlayRunFieldPhaseOnlyOwner => {
                harvest_field_rewards_legacy(set, player)?;
                crate::harvest::yield_field_phase_for_player(player, 0, set, None)?;
            }
            // C024 小麦畑のベッド: arm the one-shot next-harvest growth,
            // mirroring the dispatcher handler and
            // `apply_on_play_effects_at_round` so the legacy play
            // projection agrees; the harvest route consumes the flag.
            CardEffect::NextHarvestFamilyGrowthWithRoom => {
                player.c024_next_harvest_family_growth = true;
            }
            // D079: this scaled gain belongs to RoundEnd; playing the card
            // never grants it. Listed explicitly so the legacy coverage
            // guard sees the variant's disposition.
            CardEffect::RoundEndGainFromVegetables { .. } => {}
            // C075: the wood placement belongs to the round-end dispatcher,
            // never to playing the card.
            CardEffect::ReturningHomePlaceOnCard { .. } => {}
            // A072 石灰肥料: the field growth fires after the owner's own
            // Quarry use, never while playing the card; the legacy on-play
            // projection intentionally does nothing. Listed explicitly so
            // the legacy coverage guard sees the variant's disposition.
            CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { .. } => {}
            // A113 異端教師: the under-crop placement belongs to the
            // after-worker dispatch on Lesson use; playing the card never
            // places anything. Listed explicitly so the legacy coverage
            // guard sees the variant's disposition.
            CardEffect::AfterWorkerSpaceAddUnderCrop => {}
            // A070: this lift belongs to RoundEnd; playing the card never
            // moves anything. Listed explicitly so the legacy coverage
            // guard sees the variant's disposition.
            CardEffect::NonHarvestRoundEndMoveFieldVegetableToSupply => {}
            // A082: the optional take belongs to the after-worker dispatch;
            // playing the card never moves anything. Listed explicitly so
            // the legacy coverage guard sees the variant's disposition.
            CardEffect::AfterWorkerOptionalTakeBuildingResource { .. } => {}
            // A058 (NonHarvestRoundEndTakeVegetableFromFieldExchange) stays in
            // tests/test_legacy_effect_coverage.py UNHANDLED_ALLOWLIST: the
            // take-and-exchange belongs to the non-harvest round-end
            // dispatcher (`field_crop_ops` A058 helper); playing the card
            // never exchanges anything, so the legacy on-play projection
            // ignores it via the catch-all below. Do NOT add an explicit
            // no-op arm here: the coverage guard treats any `CardEffect::`
            // reference in this file as handled and would flag the allowlist
            // entry as stale.
            // B025: the bake grant belongs to dispatch_play's occupation-play
            // scan (PendingKind::BakeBread); playing the card itself never
            // bakes. Listed explicitly so the legacy coverage guard sees the
            // variant's disposition.
            CardEffect::AfterOccupationBakeBread => {}
            // E163 女パトロン: the mandatory building-resource choice belongs
            // to dispatch_play's after-occupation scan
            // (PendingKind::ChooseGain); playing the card itself grants
            // nothing. Listed explicitly so the legacy coverage guard sees
            // the variant's disposition.
            CardEffect::AfterOccupationChooseGain { .. } => {}
            CardEffect::OnPlayBakeBread => {}
            CardEffect::HarvestFeedingBakeBread => {}
            // A097: replacement offered by dispatch_before_work_step, never on play.
            CardEffect::BeforeBakeBreadReplaceWithFreeOccupation => {}
            // B076 天井: the cancellation belongs to the after-renovation
            // dispatch; playing the card never removes anything. Listed
            // explicitly so the legacy coverage guard sees the variant's
            // disposition.
            CardEffect::AfterRenovationCancelOwnRoundSpaceDeliveries => {}
            // Registration belongs to the live engine post-play hook; the
            // legacy on-play projection has no public occupancy state to update.
            CardEffect::CardActionSpace { .. } => {}
            // D097 無心する学生: the per-harvest free occupation play is
            // offered and answered through the returning-home machinery
            // (`returning_home::harvest_start_free_occupation_effects`),
            // never while playing the card. Listed explicitly so the legacy
            // coverage guard sees the variant's disposition.
            CardEffect::HarvestStartFreeOccupation => {}
            // C092 秋の母: the per-harvest paid family growth is offered and
            // answered through the returning-home machinery
            // (`returning_home::harvest_start_optional_family_growth_effects`),
            // never while playing the card. Listed explicitly so the legacy
            // coverage guard sees the variant's disposition.
            CardEffect::HarvestStartOptionalFamilyGrowth { .. } => {}
            // D076 生活保護 (Social Benefits): this post-feeding relief gain
            // fires immediately after each harvest's feeding phase when the
            // owner has no food (`src/harvest.rs`), never while playing the
            // card. Listed explicitly so the legacy coverage guard sees the
            // variant's disposition.
            CardEffect::HarvestFeedingEndGainIfNoFood { .. } => {}
            // A131 工芸指南: the up-to-2 free occupation plays belong to the
            // major-improvement purchase dispatch
            // (`PendingKind::AfterCraftImprovementPlayOccupation`); playing
            // the card never grants them. Listed explicitly so the legacy
            // coverage guard sees the variant's disposition.
            CardEffect::AfterCraftMajorImprovementPlayOccupations { .. } => {}
            // A048 削り馬 (Shaving Horse): fires after a wood deposit on the
            // owner's work turn via the after-worker snapshot diff, never
            // while playing the card. Listed explicitly so the legacy coverage
            // guard sees the variant's disposition.
            CardEffect::AfterWoodDepositThresholdExchange => {}
            // D093 羊調査員: the optional 1 sheep + 2 food recall belongs to
            // the owner's after-worker offer (`engine/card_hooks.rs`); playing
            // the card never pays or returns anyone. Listed explicitly so the
            // legacy coverage guard sees the variant's disposition.
            CardEffect::AfterWorkerOptionalReturnPlacedPersonHome { .. } => {}
            // C138 家畜餌やり: the Day Laborer choice belongs to the
            // after-worker dispatch; playing the card never gains or buys
            // anything. Listed explicitly so the legacy coverage guard sees
            // the variant's disposition.
            CardEffect::AfterWorkerDayLaborerChoice { .. } => {}
            // B087 日雇い農夫: the build-or-renovate choice belongs to the
            // after-worker dispatch; playing the card never builds or
            // renovates. Listed explicitly so the legacy coverage guard sees
            // the variant's disposition.
            CardEffect::AfterWorkerDayLaborerBuildOrRenovate { .. } => {}
            // A092 養父母: the optional 1-food same-round adoption belongs to
            // the owner's after-worker offer (`engine/card_hooks.rs`); playing
            // the card never pays or clears a newborn. Listed explicitly so
            // the legacy coverage guard sees the variant's disposition.
            CardEffect::AdoptNewbornPayToActSameRound { .. } => {}
            // D074 王家の木材 (Royal Wood): the end-of-turn wood rebate rides
            // the after-worker snapshot diff (like D027/A048), never while
            // playing the card. Listed explicitly so the legacy coverage
            // guard sees the variant's disposition.
            CardEffect::AfterTurnWoodPaidRefund { .. } => {}
            // B168 牧畜の達人: the animal grant belongs to the
            // after-renovation dispatch (resolve_build_and_card_hooks);
            // playing the card never gains an animal. Listed explicitly so
            // the legacy coverage guard sees the variant's disposition.
            CardEffect::AfterRenovationGainPerStabledPasture { .. } => {}
            // C097 種子研究者: the mandatory seed-pair 2-food gain and the
            // optional fee-0 occupation play both belong to the
            // returning-home machinery
            // (`returning_home::scheduled_gains` /
            // `seed_pair_free_occupation_effects`), never to the on-play
            // projection. Listed explicitly so the legacy coverage guard sees
            // the variant's disposition.
            CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied { .. } => {}
            // E126 収税官: the stone-house round-start choice belongs to
            // the round-start dispatch
            // (`handle_start_round_choose_gain_if_stone_house`), never to
            // the on-play projection. Listed explicitly so the legacy
            // coverage guard sees the variant's disposition.
            CardEffect::StartRoundChooseGainIfStoneHouse { .. } => {}
            CardEffect::ReturningHomeFreeFarmlandUseIfOwnerBothSpacesOccupied { .. } => {}
            CardEffect::ReturningHomeApiarySowOneField => {}
            // D102 厩の見本作り: the optional return-stable choice belongs
            // to the RoundEnd returning-home machinery
            // (`returning_home::scheduled_round_end_effects`), never to the
            // on-play projection. Listed explicitly so the legacy coverage
            // guard sees the variant's disposition.
            CardEffect::ReturningHomeReturnStableForMinorAction { .. } => {}
            // C159 漁師の友人: the round-start accumulation comparison belongs
            // to the round-start dispatch; playing the card never grants
            // anything. Listed explicitly so the legacy coverage guard sees
            // the variant's disposition.
            CardEffect::StartRoundGainAccumulationDifference { .. } => {}
            // A081 releases stored goods only through the round-start dispatcher.
            CardEffect::StartRoundMoveAllFromCardInRounds { .. }
            | CardEffect::BeforeWorkerSpaceBuildFences { .. } => {}
            // C157 資源分析者: the round-start cross-player stock comparison
            // belongs to the round-start dispatch; playing the card never
            // grants anything. Listed explicitly so the legacy coverage guard
            // sees the variant's disposition.
            CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll { .. } => {}
            // E143 炭鉱夫: the work-phase-end gain belongs to the
            // EventKind::WorkPhaseEnd dispatcher, never to the on-play
            // projection. Listed explicitly so the legacy coverage guard
            // sees the variant's disposition.
            CardEffect::EndOfWorkPhaseGainIfSpacesUnoccupied { .. } => {}
            CardEffect::EndOfWorkPhaseGainIfOwnerExactlyOneSpaceUnoccupiedByAnyone { .. } => {}
            _ => {}
        }
    }
    // Move card from hand to played (caller does this via move_card now)
    hand.retain(|x| x != id);
    player.played_cards.push(id.to_string());
    Ok(())
}

// Legacy harvest_field_rewards.
pub fn harvest_field_rewards_legacy(set: &CardSet, player: &mut Player) -> Result<(), String> {
    for id in player.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::HarvestFieldGain { rule, good, amount } = effect {
                let multiplier = match rule {
                    crate::cards::HarvestFieldRule::Animals {
                        sheep_per,
                        cattle_per,
                    } => (player.animal_count(crate::model::Animal::Sheep) / *sheep_per)
                        .checked_add(
                            player.animal_count(crate::model::Animal::Cattle) / *cattle_per,
                        )
                        .ok_or("harvest animal bonus overflow")?,
                    crate::cards::HarvestFieldRule::MixedFields => {
                        u32::from(crate::cards::has_mixed_fields(player))
                    }
                    crate::cards::HarvestFieldRule::VegetablesHarvested => {
                        crate::cards::vegetable_yield(player)
                    }
                    crate::cards::HarvestFieldRule::HasWheatField => {
                        u32::from(player.has_growing_wheat_field())
                    }
                    crate::cards::HarvestFieldRule::FieldCountThresholds {
                        thresholds,
                        amounts,
                    } => crate::cards::harvest_field_count_reward(player, thresholds, amounts),
                    crate::cards::HarvestFieldRule::LastGrainTaken
                    | crate::cards::HarvestFieldRule::LastVegetableTaken => {
                        let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                            crate::model::Crop::Grain
                        } else {
                            crate::model::Crop::Vegetable
                        };
                        player.fields_with_last_crop(crop)
                    }
                    crate::cards::HarvestFieldRule::Fixed => 1,
                    // D063 段地 (Lynchet): one step per harvested field
                    // tile orthogonally adjacent to the house (a room
                    // tile). Counted pre-harvest so exactly the fields
                    // that yield this phase count; empty/fallow fields
                    // never count even when they touch a room.
                    crate::cards::HarvestFieldRule::FieldsAdjacentToHouse => player
                        .farm
                        .iter()
                        .enumerate()
                        .filter(|&(cell, farm_cell)| {
                            let is_harvested_field = matches!(
                                farm_cell.tile,
                                crate::model::Tile::Field {
                                    crop: Some(_),
                                    remaining: 1
                                }
                            );
                            let adjacent_to_house =
                                crate::model::neighbors(cell).iter().any(|&neighbor| {
                                    matches!(
                                        player.farm.get(neighbor).map(|c| &c.tile),
                                        Some(crate::model::Tile::Room)
                                    )
                                });
                            is_harvested_field && adjacent_to_house
                        })
                        .count()
                        as u32,
                    crate::cards::HarvestFieldRule::GrainFieldsGrowing => {
                        crate::cards::grain_fields_growing(player)
                    }
                    // A104 木材収穫者: the dispatcher handler reads the public
                    // accumulation map; this legacy copy (kept for drift
                    // comparisons in tests) has no accumulation context and
                    // must not guess one — it grants nothing for the
                    // accumulation-count rules.
                    crate::cards::HarvestFieldRule::WoodAccumExactlyTwo
                    | crate::cards::HarvestFieldRule::WoodAccumThreeOrMore => 0,
                    crate::cards::HarvestFieldRule::CattleThresholds => {
                        match player.animal_count(crate::model::Animal::Cattle) {
                            0 => 0,
                            1..=2 => 1,
                            3..=4 => 2,
                            _ => 3,
                        }
                    }
                    // B039 機織り機 (Loom): same 1/4/7+ sheep -> 1/2/3
                    // food tiers as the dispatcher handler.
                    crate::cards::HarvestFieldRule::SheepThresholds => {
                        match player.animal_count(crate::model::Animal::Sheep) {
                            0 => 0,
                            1..=3 => 1,
                            4..=6 => 2,
                            _ => 3,
                        }
                    }
                };
                let gain = multiplier
                    .checked_mul(*amount)
                    .ok_or("harvest bonus overflow")?;
                let next = player
                    .supply
                    .get(*good)
                    .checked_add(gain)
                    .ok_or("resource overflow")?;
                player.supply.set(*good, next);
            }
        }
    }
    Ok(())
}
