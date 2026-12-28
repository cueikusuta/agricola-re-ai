//! Prerequisite, passive, animal-holding, and generic resource-grant handlers.
//! Split from `src/card_events.rs` with no behavior changes.

use super::*;

#[cfg(test)]
pub(super) fn handle_pending_probe(
    _ctx: &mut DispatchContext<'_>,
    player: usize,
    card_id: &str,
    options: Vec<(Good, u32)>,
    trigger_data: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let is_clay_construction_window =
        trigger_data.space.is_none() && trigger_data.previous_player.is_some();
    if is_clay_construction_window {
        return Ok(EffectResult::Resolved);
    }
    let kind = crate::pending::PendingKind::ChooseGain {
        source_card: card_id.to_string(),
        options: options
            .into_iter()
            .map(|(good, amount)| crate::pending::GainOption { good, amount })
            .collect(),
    };
    // Handlers describe WHAT has to be decided; the engine stamps the decision
    // id and the pre-decision state hash when it actually pauses (it is the
    // only layer that knows them). Leaving them blank here keeps the handler
    // free of game-level bookkeeping.
    let decision = PendingDecision::new(
        0,
        player,
        kind,
        String::new(),
        serde_json::json!({ "card": card_id }),
    );
    Ok(EffectResult::Pending(Box::new(decision)))
}

pub(super) fn handle_prerequisite(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    rule: &crate::cards::CardRequirement,
    trigger: &PhaseTriggerData,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    // D025 魔女の踊り場 (Witch's Dance Floor) counts as a field, an occupation
    // AND a major improvement. The play-time validator
    // (`cards::play_cost::prerequisites_met_in_context`) tries all three roles
    // and accepts the play when any one of them covers the printed
    // prerequisite, but the role the owner used is recorded nowhere in the
    // state, so this post-play re-check cannot reproduce that reading.
    // Prerequisites counted from those three roles therefore defer to the
    // validator, which already ran before payment (the `MinimumGrainFields`
    // and `MinimumPlayers` deferral pattern). Without the deferral a legal
    // play — C006 石の畑 「職業1以上」 with D025 standing in for the played
    // occupation — was rejected here after the card had already been paid for
    // and moved, aborting the whole action (observed as a benchmark abort in
    // `--benchmark-cards ... --additional-action-space`).
    if p.played_cards.iter().any(|id| id == "D025")
        && matches!(
            rule,
            crate::cards::CardRequirement::MinimumOccupations(_)
                | crate::cards::CardRequirement::MaximumOccupations(_)
                | crate::cards::CardRequirement::MinimumFields(_)
                | crate::cards::CardRequirement::MinimumMajorImprovements(_)
        )
    {
        return Ok(EffectResult::Resolved);
    }
    let ok = match rule {
        crate::cards::CardRequirement::HasLShapedFields(_) => {
            crate::pass_left_special_ops::has_l_shaped_three_fields(p)
        }
        crate::cards::CardRequirement::MinimumGrainFields(min) => {
            // E025 豊作 harvests its grain fields in the on-play Before phase,
            // so this Replace-phase re-check runs on a board whose grain
            // fields may have just been emptied. The play-time validator
            // (`prerequisites_met_in_context`) already enforced the printed
            // prerequisite, so only cards without that on-play harvest are
            // checked again here.
            ctx.card_set.definition(card_id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::OnPlayRunFieldPhaseOnlyOwner
                    )
                })
            }) || crate::pass_left_special_ops::sown_grain_field_count(p) >= usize::from(*min)
        }
        crate::cards::CardRequirement::MinimumFences(min) => p.fences.len() >= usize::from(*min),
        crate::cards::CardRequirement::HasCookingImprovement => {
            crate::vocab_ext_ops::has_cooking_improvement(p)
        }
        // B022: at most the bound family members at play time (see types.rs).
        crate::cards::CardRequirement::MaximumFamilyMembers(max) => p.family <= *max,
        crate::cards::CardRequirement::MinimumOccupations(min) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            occ_count >= usize::from(*min)
        }
        crate::cards::CardRequirement::MaximumOccupations(max) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count();
            occ_count <= usize::from(*max)
        }
        crate::cards::CardRequirement::MinimumAnimals { animal, number } => {
            p.animal_count(*animal) >= *number
        }
        crate::cards::CardRequirement::AnimalCountLess { animal, number } => {
            p.animal_count(*animal) < *number
        }
        crate::cards::CardRequirement::MinimumCropFields { crop, number } => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            ..
                        } if found == *crop
                    )
                })
                .count()
                >= usize::from(*number)
        }
        crate::cards::CardRequirement::MinimumFieldsWithCrop { crop, number } => {
            crate::cards::declared_crop_fields_growing(p, *crop) >= u32::from(*number)
        }
        crate::cards::CardRequirement::MinimumImprovements(min) => {
            crate::cards::improvement_count_in_front(ctx.card_set, p) >= u32::from(*min)
        }
        crate::cards::CardRequirement::MinimumMajorImprovements(min) => {
            crate::multi_role_card_ops::major_improvement_count(&ctx.card_set.definitions, p)
                >= u32::from(*min)
        }
        crate::cards::CardRequirement::NoHandDiscard => !p.has_discarded_from_hand,
        crate::cards::CardRequirement::HouseIs(house) => p.house == *house,
        crate::cards::CardRequirement::ExactRoomCount(n) => p.rooms() == usize::from(*n),
        crate::cards::CardRequirement::MinimumSownFields(min) => {
            crate::cards::sown_field_count(p) >= usize::from(*min)
        }
        crate::cards::CardRequirement::MinimumRound(min) => ctx.round >= *min,
        crate::cards::CardRequirement::RoundIn(filter) => filter.matches(ctx.round),
        // Ownership of a board worker is checked before payment in the
        // canonical play validator. This post-placement dispatch has only
        // the global used spaces, which cannot establish who is there.
        crate::cards::CardRequirement::WorkerOnSpace(_) => true,
        crate::cards::CardRequirement::ExactFieldCount(n) => p.farm_fields() == usize::from(*n),
        crate::cards::CardRequirement::MaxGood { good, max } => p.supply.get(*good) <= *max,
        crate::cards::CardRequirement::MinimumFields(min) => p.fields() >= usize::from(*min),
        crate::cards::CardRequirement::MinimumUnusedFarmSpaces(min) => {
            crate::cards::unused_farm_spaces(p) >= usize::from(*min)
        }
        crate::cards::CardRequirement::MinimumPlayers(_) => true, // Validated at card set level
        crate::cards::CardRequirement::PastureCount(n) => p.pastures.len() >= usize::from(*n),
        crate::cards::CardRequirement::PastureCountAtLeastCompletedRounds => {
            crate::cards::pasture_spaces_cover_completed_rounds(p, ctx.round)
        }
        // A068 アスパラガスの贈り物: empty fields are plowed fields with no crop
        // and no C006 stone (a stone field counts as sown, not empty).
        crate::cards::CardRequirement::MinimumEmptyFields(min) => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(cell.tile, crate::model::Tile::Field { crop: None, .. })
                        && cell.field_stones == 0
                })
                .count()
                >= usize::from(*min)
        }
        crate::cards::CardRequirement::MaximumPlayers(_) => true, // Validated at card set level
        crate::cards::CardRequirement::ExactPastureCount(n) => p.pastures.len() == usize::from(*n),
        crate::cards::CardRequirement::MinimumStables(min) => {
            p.occupied_stables() >= usize::from(*min)
        }
        crate::cards::CardRequirement::HasImprovement(imp) => p.improvements.contains(imp),
        // B031 製陶所の敷地: 前提「製陶所またはその改良進歩」 — any one of
        // the listed improvements satisfies the OR (same semantics as
        // cards::play_cost::prerequisites_met_in_context).
        crate::cards::CardRequirement::HasImprovementAnyOf { improvements } => {
            improvements.iter().any(|imp| p.improvements.contains(imp))
        }
        crate::cards::CardRequirement::MinimumCardsInFront(min) => {
            let occ_count = p
                .played_cards
                .iter()
                .filter(|id| {
                    ctx.card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .count() as u32;
            occ_count + crate::cards::improvement_count_in_front(ctx.card_set, p) >= u32::from(*min)
        }
        crate::cards::CardRequirement::FarmyardAllUsed => p
            .farm
            .iter()
            .all(|cell| !matches!(cell.tile, Tile::Empty) || cell.stable),
        crate::cards::CardRequirement::ExactCropFields { crop, number } => {
            p.farm
                .iter()
                .filter(|cell| {
                    matches!(
                        cell.tile,
                        crate::model::Tile::Field {
                            crop: Some(found),
                            ..
                        } if found == *crop
                    )
                })
                .count()
                == usize::from(*number)
        }
        crate::cards::CardRequirement::HouseIsNot(house) => p.house != *house,
        // A027 窯置き場 「かまどと調理場両方」: BOTH halves must hold.
        crate::cards::CardRequirement::HasFireplaceAndCookingHearth => {
            let owns_fireplace = p.improvements.iter().any(|imp| {
                matches!(
                    imp,
                    crate::model::Improvement::Fireplace2 | crate::model::Improvement::Fireplace3
                )
            });
            let owns_hearth = p.improvements.iter().any(|imp| {
                matches!(
                    imp,
                    crate::model::Improvement::Hearth4 | crate::model::Improvement::Hearth5
                )
            });
            owns_fireplace && owns_hearth
        }
        crate::cards::CardRequirement::RemainingRoundsExceedUnusedFarmSpaces => {
            crate::cd_special_and_renovate_ops::can_play_sculpture(
                ctx.round,
                crate::cards::unused_farm_spaces(p) as u32,
            )
        }
        // A010 板張りの小屋 (Wooden Shed): printed 「大きい進歩」アクションで
        // だけ出せる. This arm runs ONLY in the play dispatcher's Replace
        // phase for the card being played, where `trigger.space` is the
        // space the play resolved on (`played_on_space`). Only the Major
        // Improvement action channel accepts the card; every other action
        // channel (Meeting Place, Family Growth follow-ups, …) rejects it.
        // A `None` space is a card-GRANTED improvement action (pending-resume
        // plays and card-granted action executors pass no played_on_space):
        // a granted "Major or Minor Improvement" action is still an
        // improvement action, so it stays playable (the same unattributable
        // reading B059 食料箱 documents for `played_on_space = None`).
        // B018 草地鍬 「ストックに建設資材1」: the D022 reading — a combined
        // wood/clay/reed/stone stock count. Judged at play time, before the
        // printed cost is paid: this Replace phase runs on the working clone
        // after the play transaction (printed cost payment + hand->played
        // zone move) was applied, so the printed cost's building materials
        // are added back to recover the play-time stock. Cards without a
        // printed building-material cost are unaffected.
        crate::cards::CardRequirement::MinimumBuildingMaterials(min) => {
            let printed: std::collections::BTreeMap<crate::model::Good, u32> = ctx
                .card_set
                .definition(card_id)
                .map(|card| {
                    card.cost
                        .iter()
                        .filter(|&(good, _)| {
                            crate::predicate_expr::BUILDING_RESOURCES.contains(good)
                        })
                        .copied()
                        .collect()
                })
                .unwrap_or_default();
            crate::predicate_expr::BUILDING_RESOURCES
                .iter()
                .map(|&good| p.supply.get(good) + printed.get(&good).copied().unwrap_or(0))
                .sum::<u32>()
                >= u32::from(*min)
        }
        // C081 資源拠点 「ストックに葦1と石材1」: per-good stock minimum,
        // judged against the live post-placement stock (the play validator
        // already rejected unaffordable plays before the card moved).
        crate::cards::CardRequirement::ResourceAtLeast { good, number } => {
            p.supply.get(*good) >= *number
        }
        crate::cards::CardRequirement::PlayViaMajorImprovementOnly => trigger
            .space
            .is_none_or(|space| space == crate::model::Space::MajorImprovement),
        // D021 男児希望: the ledger prerequisite 「家に人物がいない」 — a room
        // without a person (built rooms strictly exceed the family size). The
        // play transaction does not change either number, so the post-play
        // clone reads the same values the play-time validator saw.
        crate::cards::CardRequirement::HasEmptyRoom => p.rooms() > usize::from(p.family),
        // C032 張出便所: 「いずれかのプレイヤー（あなたを含む）が自分の前に
        // 出しているカードが5枚以上のとき、このカードを出すことができない」 —
        // a whole-table window. This Replace-phase dispatch sees only the card
        // owner, and the play transaction already rejected an illegal play
        // before payment in `play_validate_pay_with_plan` (the context there
        // carries the public table), so the arm defers like
        // `MinimumPlayers`/`MaximumPlayers` do.
        crate::cards::CardRequirement::MaxCardsInPlayAnyPlayer(_) => true,
        // C003 馬車旅行: the owner's unplaced-person count is judged before
        // payment in `play_validate_pay_with_plan` from the public quota and
        // placed counters. This post-placement dispatch sees only the card
        // owner, so it defers like `WorkerOnSpace` does.
        crate::cards::CardRequirement::HasUnplacedPerson => true,
    };

    if !ok {
        return Err(format!("prerequisite failed for card {card_id}: {rule:?}"));
    }
    Ok(EffectResult::Resolved)
}

pub(super) fn handle_passive(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    rule: &crate::cards::PassiveRule,
) -> Result<EffectResult, String> {
    let p = &mut ctx.player;
    match rule {
        crate::cards::PassiveRule::PastureCapacity(n) => p.pasture_capacity_bonus += n,
        crate::cards::PassiveRule::FenceWoodDiscount(n) => p.free_fence_wood += n,
        crate::cards::PassiveRule::ImprovementWoodDiscount(n) => p.improvement_wood_discount += n,
        crate::cards::PassiveRule::WoodenRoomCost(n) => p.wooden_room_cost = Some(*n),
        crate::cards::PassiveRule::RoomCost(n) => p.room_material_cost = Some(*n),
        crate::cards::PassiveRule::MajorStoneDiscountByRooms => {
            p.major_stone_discount_by_rooms = true
        }
        crate::cards::PassiveRule::StoneDiscount(n) => p.stone_cost_discount += n,
        crate::cards::PassiveRule::HousingSpace(n) => p.extra_housing += n,
        crate::cards::PassiveRule::FeedingDiscountPerPerson(n) => {
            p.feeding_discount_per_person = p.feeding_discount_per_person.saturating_add(*n)
        }
        crate::cards::PassiveRule::FutureBuildingSite => p.future_building_site = true,
        crate::cards::PassiveRule::FrameBuilderRoomAndRenovationSubstitution => {
            p.frame_builder_substitution = true
        }
        crate::cards::PassiveRule::PalisadePerimeterFences => p.palisade_perimeter_fences = true,
        crate::cards::PassiveRule::FreeOuterEdgeFences => p.free_outer_edge_fences = true,
        crate::cards::PassiveRule::FreeFieldFencesOnce => p.free_field_fences_once = true,
        crate::cards::PassiveRule::TimberShingleMaker => p.timber_shingle_maker = true,
        crate::cards::PassiveRule::DisableOneStablePasture => {
            p.must_have_empty_stable_pasture = true
        }
        crate::cards::PassiveRule::RequireEmptyPasture => p.must_have_empty_pasture = 1,
        crate::cards::PassiveRule::OrthogonalAdjacentWood => p.orthogonal_adjacent_wood = true,
        crate::cards::PassiveRule::ProhibitHandDiscard => p.prohibit_hand_discard = true,
        crate::cards::PassiveRule::TrackSheepAcquisition => {
            // D036: tracking is done in engine.rs when sheep are gained/converted
            // This passive just marks that the card is in play
        }
        // A025 Bassinet: per-round state (bassinet_first_occupied_used) is
        // reset at round start; nothing to do on play.
        crate::cards::PassiveRule::Swagman
        | crate::cards::PassiveRule::BassinetFirstOccupied
        | crate::cards::PassiveRule::LargeScaleFarmer
        | crate::cards::PassiveRule::JobContract
        | crate::cards::PassiveRule::BlockedFamilyGrowthUntilRound11 { .. } => {}
        // B151 小百姓: the occupancy rule is continuous state read live by
        // the engine's availability gates; nothing to accumulate on play.
        crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace => {}
        // C129 Second Spouse: occupancy-sharing gate read live by engine
        // `passive_shared_space_allowed`; nothing to set on play.
        crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren => {}
        crate::cards::PassiveRule::ReuseRightNeighborLastSpace => {}
        crate::cards::PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound => {}
        // A026 Sleeping Corner: flag is consulted by engine `legal_spaces` and
        // the apply gate.
        crate::cards::PassiveRule::SleepingCornerWishForChildren => {
            p.has_sleeping_corner = true;
        }
        // A085 Homekeeper: flag is consulted by `Player::homekeeper_extra_capacity`.
        crate::cards::PassiveRule::HomekeeperRoomCapacity => {
            p.has_homekeeper = true;
        }
        // A087 Conservator: flag is consulted by `next_house` / `can_renovate`.
        crate::cards::PassiveRule::ConservatorWoodToStone => {
            p.has_conservator = true;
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
            p.first_renovation_stone = match p.first_renovation_stone {
                None => Some(params),
                Some(existing) => Some(crate::model::FirstRenovationStoneDiscount {
                    min_wooden_rooms: existing.min_wooden_rooms.min(params.min_wooden_rooms),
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
        | crate::cards::PassiveRule::MinorBakingSlot(_)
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
        | crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock => {}
        crate::cards::PassiveRule::HardworkingManPersonalSpace => {}
        // D021 男児希望: the Meeting Place arm reads the permission live from
        // the played card definitions; no player state is written.
        crate::cards::PassiveRule::MinorActionFamilyGrowthSubstitute => {}
        crate::cards::PassiveRule::StoneRoomDiscount(n) => {
            p.stone_room_cost_discount += n;
        }
        // D081 屋根梯子: each renovation pays `n` less reed. The engine's
        // renovation gate and payment consult the accumulated field.
        crate::cards::PassiveRule::RenovationReedDiscount(n) => p.renovation_reed_discount += n,
        // C125 夜間労働者: the placement offer is created by the engine's
        // round-start path and read live through played-card scans.
        crate::cards::PassiveRule::BeforeWorkPhaseWorkerPlacement => {}
        // E017 地ならし鋤: sown field stacks start `per_field` goods lower.
        // Consulted by `engine::sow` through `Player::sow_yield_delta`; the
        // 1-good sowing payment is unchanged.
        crate::cards::PassiveRule::SowFieldGoodsReduction { per_field } => {
            p.sow_yield_delta = p.sow_yield_delta.saturating_sub(*per_field as i32);
        }
        // C037 人工丘の集落: each new field tile costs `n` food. Latched so
        // the player-only placement primitives can charge/gate without the
        // card definitions (the E017 pattern above).
        crate::cards::PassiveRule::FieldTileFoodCost(n) => {
            p.field_tile_food_cost_per_tile = p.field_tile_food_cost_per_tile.saturating_add(*n);
        }
        crate::cards::PassiveRule::PastureWithoutStableBonus(n) => {
            p.pasture_without_stable_bonus += n
        }
        crate::cards::PassiveRule::LawnFertilizerSizeOne => p.lawn_fertilizer_size_one = true,
        crate::cards::PassiveRule::UnfencedStableBonus(n) => p.unfenced_stable_bonus += n,
        crate::cards::PassiveRule::PastureWithStableBonus(n) => p.pasture_with_stable_bonus += n,
        crate::cards::PassiveRule::BuildStableAlternateCost { .. } => {}
        crate::cards::PassiveRule::ExtraSowCropPerField(n) => p.extra_sow_crop_per_field += n,
        crate::cards::PassiveRule::SheepBreedingRequirement(n) => {
            p.sheep_breeding_requirement = Some(*n)
        }
        crate::cards::PassiveRule::SubstituteCost {
            scope,
            material_from,
            material_to,
            max_per_action,
        } => p
            .cost_substitutions
            .push(crate::model::CostSubstitutionRule {
                scope: *scope,
                material_from: *material_from,
                material_to: *material_to,
                max_per_action: *max_per_action,
            }),
        crate::cards::PassiveRule::ForbidRenovation => {
            p.renovation_forbidden = true;
            crate::persistent_effects::register_action_prohibition(
                p,
                crate::persistent_effects::ActionProhibition::new(
                    card_id,
                    crate::persistent_effects::ActionProhibitionKind::ForbidRenovation,
                ),
            );
        }
        crate::cards::PassiveRule::CardHousingLatch => p.grant_card_housing(card_id),
        crate::cards::PassiveRule::TemporaryHousing { until_round } => {
            // A127 間借り人: the card houses 1 person only through the
            // `until_round` (round 9) returning-home phase. Playing it after
            // that deadline grants no housing and arms no expiry removal.
            if ctx.round <= *until_round {
                crate::persistent_effects::register_temporary_housing(
                    p,
                    crate::persistent_effects::TemporaryHousingRule::new(
                        card_id,
                        1,
                        *until_round,
                        true,
                    ),
                );
            }
        }
        crate::cards::PassiveRule::StrawThatchedRoof => {
            crate::persistent_effects::register_cost_waiver(
                p,
                crate::persistent_effects::CostWaiverRule::c014_straw_thatched_roof(),
            );
        }
        crate::cards::PassiveRule::HuntingTrophy => {
            for rule in crate::field_sow_occ_ops::SpaceScopedDiscountRule::d082_hunting_trophy() {
                crate::field_sow_occ_ops::register_space_scoped_discount(p, rule);
            }
        }
        crate::cards::PassiveRule::WoodExpert => {
            crate::field_sow_occ_ops::register_flexible_cost_substitution(
                p,
                crate::field_sow_occ_ops::FlexibleCostSubstitutionRule::d117_wood_expert(),
            );
        }
        crate::cards::PassiveRule::WorkingGloves => {
            crate::alt_action_access::register_occupation_cost_substitution(
                p,
                crate::alt_action_access::OccupationCostSubstitution::e060_working_gloves(),
            );
        }
        crate::cards::PassiveRule::OneUnfencedStableCapacity3 => {
            p.c089_stable_master = true;
        }
        crate::cards::PassiveRule::Millwright => {
            crate::field_sow_occ_ops::register_millwright_substitutions(p);
        }
        crate::cards::PassiveRule::CarpentersApprentice
        | crate::cards::PassiveRule::Bricklayer
        | crate::cards::PassiveRule::WoodenHutExtender
        | crate::cards::PassiveRule::ClayPlasterer
        | crate::cards::PassiveRule::ClaySupportsClayRoomCostOverride
        | crate::cards::PassiveRule::BunkBeds
        | crate::cards::PassiveRule::ForbidActionSpacesRevealedInRounds(_)
        | crate::cards::PassiveRule::ChimneySweep => {}
    }
    Ok(EffectResult::Resolved)
}

/// Register an animal-holding space when its card is played (Before phase),
/// mirroring `cards::apply_on_play_effects` so both dispatch paths agree.
/// Idempotent per card id, so a duplicated zone move cannot stack spaces.
pub(super) fn handle_animal_holding(
    ctx: &mut DispatchContext<'_>,
    _player: usize,
    card_id: &str,
    kind: &crate::card_animal_hold::SlotKind,
    capacity: &crate::card_animal_hold::SlotCapacity,
    unused_food_yield: bool,
) -> EffectResult {
    let mut holding = crate::card_animal_hold::CardAnimalHolding::new(card_id, *kind, *capacity);
    holding.unused_food_yield = unused_food_yield;
    crate::card_animal_hold::register(ctx.player, holding);
    EffectResult::Resolved
}

// Grant a fixed list of goods to the card owner, skipping zero rows.
pub(super) fn grant_goods(
    ctx: &mut DispatchContext<'_>,
    gains: &[(Good, u32)],
) -> Result<(), String> {
    let player = &mut ctx.player;
    for &(good, amount) in gains {
        if amount == 0 {
            continue;
        }
        let next = player
            .supply
            .get(good)
            .checked_add(amount)
            .ok_or("resource overflow")?;
        player.supply.set(good, next);
    }
    Ok(())
}

// Derive an explicit [`crate::engine::AnimalPlan`] that accounts for exactly
// `amount` animals of `animal`, honouring the same placement vocabulary the
// animal-market path uses: cattle-compatible pastures (id order), empty
// unfenced stables (cell order), the free pet slot, and discard for any
// overflow. Overflow discard is the official rule for animals with no room
// (2016 Lookout; 放棄 is one of the five legal destinations).
