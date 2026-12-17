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
                crate::cards::PassiveRule::BassinetFirstOccupied => {}
                // B151 小百姓: continuous rule, read live by the engine's
                // availability gates; nothing to accumulate on play.
                crate::cards::PassiveRule::IgnoreOccupationExceptMeetingPlace => {}
                // C129 Second Spouse: occupancy-sharing gate read live by
                // engine `passive_shared_space_allowed`; nothing to set on
                // play.
                crate::cards::PassiveRule::SecondSpouseUrgentWishForChildren => {}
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
                | crate::cards::PassiveRule::BeforeOccupationCost(_)
                | crate::cards::PassiveRule::BeforeImprovementCostGain { .. }
                | crate::cards::PassiveRule::ForbidOccupationPlay
                | crate::cards::PassiveRule::ConstructionReedForWood
                | crate::cards::PassiveRule::SpecialFoodFirstAccumulationLivestock => {}
                crate::cards::PassiveRule::HardworkingManPersonalSpace => {}
                crate::cards::PassiveRule::DeclineImprovementGrant(rule) => {
                    if !player
                        .special_ops
                        .decline_improvement_grants
                        .iter()
                        .any(|r| r.card_id == rule.card_id)
                    {
                        player
                            .special_ops
                            .decline_improvement_grants
                            .push(rule.clone());
                    }
                }
                crate::cards::PassiveRule::AlternativeAction(rule) => {
                    crate::alt_action_access::register_alternative_action_rule(
                        player,
                        rule.clone(),
                    );
                }
                crate::cards::PassiveRule::MajorAccess(rule) => {
                    crate::alt_action_access::register_major_access_rule(player, rule.clone());
                }
                crate::cards::PassiveRule::OccupationCostSubstitution(rule) => {
                    crate::alt_action_access::register_occupation_cost_substitution(
                        player,
                        rule.clone(),
                    );
                }
                crate::cards::PassiveRule::RenovationReedDiscount(n) => {
                    player.renovation_reed_discount += n
                }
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
                crate::cards::PassiveRule::SkimmerPlow => player.sow_yield_delta -= 1,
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
                }
                crate::cards::PassiveRule::CardHousingLatch => {
                    player.grant_card_housing(id);
                }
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
                | crate::cards::PassiveRule::ChimneySweep => {}
            },
            CardEffect::AnimalHolding { .. } | CardEffect::OnPlayGainAnimal { .. } => {}
            _ => {}
        }
    }
    // Move card from hand to played (caller does this via move_card now)
    hand.retain(|x| x != id);
    player.played_cards.push(id.to_string());
    Ok(())
}

// Legacy after_worker (worker completion).
pub fn after_worker_legacy(
    set: &CardSet,
    player: &mut Player,
    space: crate::model::Space,
) -> Result<(), String> {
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
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
            }
        }
    }
    Ok(())
}

// Legacy after_worker_if_used.
pub fn after_worker_if_used_legacy(
    set: &CardSet,
    player: &mut Player,
    space: crate::model::Space,
    used: &std::collections::BTreeSet<crate::model::Space>,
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
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
            }
        }
    }
    Ok(())
}

// Legacy start_round_rewards.
pub fn start_round_rewards_legacy(set: &CardSet, player: &mut Player) -> Result<(), String> {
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
                    let next = player
                        .supply
                        .get(*good)
                        .checked_add(*amount)
                        .ok_or("resource overflow")?;
                    player.supply.set(*good, next);
                }
            }
        }
    }
    Ok(())
}

// Legacy after_clay_construction.
pub fn after_clay_construction_legacy(
    set: &CardSet,
    previous: &Player,
    current: &mut Player,
) -> Result<(), String> {
    let qualifies = (previous.house == crate::model::House::Clay
        && current.rooms() > previous.rooms())
        || (previous.house == crate::model::House::Clay
            && current.house == crate::model::House::Stone);
    if !qualifies {
        return Ok(());
    }
    for id in current.played_cards.clone() {
        let card = set.definition(&id).ok_or("unknown played card")?;
        for effect in &card.effects {
            if let CardEffect::AfterClayConstructionGain { good, amount } = effect {
                let next = current
                    .supply
                    .get(*good)
                    .checked_add(*amount)
                    .ok_or("resource overflow")?;
                current.supply.set(*good, next);
            }
        }
    }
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
                        let has = |crop: Option<crate::model::Crop>| {
                            player.farm.iter().any(|cell| {
                                matches!(
                                    cell.tile,
                                    crate::model::Tile::Field {
                                        crop: found,
                                        ..
                                    } if found == crop
                                )
                            })
                        };
                        u32::from(
                            has(Some(crate::model::Crop::Grain))
                                && has(Some(crate::model::Crop::Vegetable))
                                && has(None),
                        )
                    }
                    crate::cards::HarvestFieldRule::VegetablesHarvested => {
                        // Same definition as cards::vegetable_yield: the
                        // dispatcher runs before crops are removed, so
                        // growing vegetable fields equal the vegetables
                        // this field phase will yield (one per field).
                        player
                            .farm
                            .iter()
                            .filter(|cell| {
                                matches!(
                                    cell.tile,
                                    crate::model::Tile::Field {
                                        crop: Some(crate::model::Crop::Vegetable),
                                        remaining: 1..,
                                    }
                                )
                            })
                            .count() as u32
                    }
                    crate::cards::HarvestFieldRule::HasWheatField => {
                        u32::from(player.farm.iter().any(|cell| {
                            matches!(
                                cell.tile,
                                crate::model::Tile::Field {
                                    crop: Some(crate::model::Crop::Grain),
                                    ..
                                }
                            )
                        }))
                    }
                    crate::cards::HarvestFieldRule::FieldCountThresholds {
                        thresholds,
                        amounts,
                    } => {
                        let fields = player
                            .farm
                            .iter()
                            .filter(|cell| matches!(cell.tile, crate::model::Tile::Field { .. }))
                            .count() as u32;
                        let mut best = 0;
                        for (threshold, gained) in thresholds.iter().zip(amounts.iter()) {
                            if fields >= *threshold {
                                best = *gained;
                            }
                        }
                        best
                    }
                    crate::cards::HarvestFieldRule::LastGrainTaken
                    | crate::cards::HarvestFieldRule::LastVegetableTaken => {
                        let crop = if rule == &crate::cards::HarvestFieldRule::LastGrainTaken {
                            crate::model::Crop::Grain
                        } else {
                            crate::model::Crop::Vegetable
                        };
                        player
                            .farm
                            .iter()
                            .filter(|cell| {
                                matches!(
                                    cell.tile,
                                    crate::model::Tile::Field {
                                        crop: Some(found),
                                        remaining: 1,
                                    } if found == crop
                                )
                            })
                            .count() as u32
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
                    // A112 大鎌使い: one step per growing grain field (mirrors the
                    // dispatcher handler and cards::harvest_field_rewards).
                    crate::cards::HarvestFieldRule::GrainFieldsGrowing => player
                        .farm
                        .iter()
                        .filter(|cell| {
                            matches!(
                                cell.tile,
                                crate::model::Tile::Field {
                                    crop: Some(crate::model::Crop::Grain),
                                    remaining: 1..,
                                }
                            )
                        })
                        .count()
                        as u32,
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
