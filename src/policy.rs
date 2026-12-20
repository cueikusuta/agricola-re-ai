//! Replaceable AI and subaction detail policies. Only Observation is accepted.
use crate::decision_budget::{DecisionBudget, DecisionBudgetSpec, DecisionOutcome};
use crate::engine::{Action, AnimalPlan, BakeAllocation, Detail, Plant};
use crate::harvest::{HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::*;
use rand::{seq::SliceRandom, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::time::Instant;

pub trait SpacePolicy {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space>;

    /// Deadline-aware selection (#167 A).
    ///
    /// The default ignores the deadline: heuristic policies cost microseconds,
    /// so spending budget on them would not buy anything. Search policies
    /// (MCTS/PUCT) override this to consume the search window of a
    /// [`DecisionBudget`]. `deadline = None` must keep the historical, fully
    /// reproducible behaviour.
    fn select_with_deadline(
        &self,
        obs: &Observation,
        legal: &[Space],
        rng: &mut ChaCha8Rng,
        _deadline: Option<Instant>,
    ) -> Option<Space> {
        self.select(obs, legal, rng)
    }
}
pub trait DetailPolicy {
    fn produce(&self, obs: &Observation, space: Space) -> Option<Action>;

    /// Deadline-aware detail generation (#167 A). The deadline is the *whole
    /// decision* deadline, so a policy that can check it must leave the action
    /// legal when it gives up. No implementation can be preempted mid-call, so
    /// the caller still measures and records any overshoot.
    fn produce_with_deadline(
        &self,
        obs: &Observation,
        space: Space,
        _deadline: Option<Instant>,
    ) -> Option<Action> {
        self.produce(obs, space)
    }
}
pub struct RandomPolicy;
pub struct GreedyPolicy;
pub struct SimpleDetails;
impl SpacePolicy for RandomPolicy {
    fn select(&self, _: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        legal.choose(rng).copied()
    }
}
pub(crate) fn weight(obs: &Observation, space: Space) -> i32 {
    let p = &obs.public.players[obs.player_id];
    let r = obs.public.round;
    match space {
        Space::Forest
        | Space::Copse
        | Space::Grove
        | Space::Hollow
        | Space::TravelingPlayers
        | Space::ClayPit
        | Space::ReedBank
        | Space::WesternQuarry
        | Space::EasternQuarry
        | Space::Fishing
        | Space::MeetingPlace => {
            let stored = obs.public.accumulations.get(&space).copied().unwrap_or(0) as i32;
            let value = match space {
                Space::Forest | Space::Copse | Space::Grove => 3,
                Space::ReedBank => 4,
                Space::WesternQuarry | Space::EasternQuarry => 4,
                Space::Fishing | Space::MeetingPlace | Space::TravelingPlayers => 5,
                _ => 3,
            };
            stored * value
                + if space == Space::MeetingPlace && obs.public.start_player != obs.player_id {
                    3
                } else {
                    0
                }
        }
        Space::DayLaborer => {
            if p.supply.food < 4 {
                15
            } else {
                7
            }
        }
        Space::FarmExpansion => {
            if p.supply.reed >= 2 && p.supply.wood >= 5 && p.family == p.rooms() as u8 {
                70
            } else {
                9
            }
        }
        Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => 80 - 2 * r as i32,
        Space::FamilyGrowthNoRoom => 75,
        Space::Fencing => 14,
        Space::Farmland => {
            if p.supply.grain > 0 {
                19
            } else {
                12
            }
        }
        Space::GrainSeeds => {
            if p.supply.grain == 0 {
                23
            } else {
                11
            }
        }
        Space::VegetableSeeds => 25,
        Space::GrainUtilization | Space::Cultivation => 26,
        Space::MajorImprovement => {
            if p.improvements.iter().all(|i| !i.is_cooking()) {
                24
            } else {
                12
            }
        }
        Space::SheepMarket | Space::PigMarket | Space::CattleMarket => {
            obs.public
                .animal_accumulations
                .get(&space)
                .copied()
                .unwrap_or(0) as i32
                * 3
        }
        Space::AnimalMarket => 10,
        Space::ResourceMarket => 13,
        Space::HouseRedevelopment => {
            if r >= 11 {
                35
            } else {
                8
            }
        }
        Space::FarmRedevelopment => 35,
        Space::Lessons | Space::ExtraLessons => 16,
    }
}
impl SpacePolicy for GreedyPolicy {
    fn select(&self, obs: &Observation, legal: &[Space], rng: &mut ChaCha8Rng) -> Option<Space> {
        let max = legal.iter().map(|&s| weight(obs, s)).max()?;
        legal
            .iter()
            .copied()
            .filter(|&s| weight(obs, s) == max)
            .collect::<Vec<_>>()
            .choose(rng)
            .copied()
    }
}
fn empty_room_target(p: &Player) -> Option<usize> {
    (0..FARM_CELLS).find(|&i| {
        matches!(p.farm[i].tile, Tile::Empty)
            && !p.farm[i].stable
            && !crate::cards::future_site_locked(p, i)
            && neighbors(i)
                .iter()
                .any(|&j| matches!(p.farm[j].tile, Tile::Room))
    })
}
/// Preserve historical preference for open ground while allowing a fenced
/// pasture when no unfenced site remains (Lookout revised rules, p. 8).
fn stable_target(p: &Player) -> Option<usize> {
    (0..FARM_CELLS)
        .find(|&i| {
            matches!(p.farm[i].tile, Tile::Empty) && crate::engine::stable_site_available(p, i)
        })
        .or_else(|| {
            (0..FARM_CELLS).find(|&i| {
                matches!(p.farm[i].tile, Tile::Pasture { .. })
                    && crate::engine::stable_site_available(p, i)
            })
        })
}
fn empty_field_target(p: &Player) -> Option<usize> {
    (0..FARM_CELLS).find(|&i| {
        matches!(p.farm[i].tile, Tile::Empty)
            && !p.farm[i].stable
            && !crate::cards::future_site_locked(p, i)
            && (p.farm_fields() == 0
                || neighbors(i)
                    .iter()
                    .any(|&j| matches!(p.farm[j].tile, Tile::Field { .. })))
    })
}
fn small_pasture(p: &Player) -> Option<Vec<usize>> {
    crate::engine::single_cell_pasture(p).map(|i| vec![i])
}
fn plantings(p: &Player, new_field: Option<usize>) -> Vec<Plant> {
    let mut gr = p.supply.grain;
    let mut ve = p.supply.vegetable;
    let mut fields = (0..FARM_CELLS)
        .filter(|&i| matches!(p.farm[i].tile, Tile::Field { crop: None, .. }))
        .collect::<Vec<_>>();
    if let Some(i) = new_field {
        fields.push(i)
    }
    let mut result = vec![];
    for cell in fields {
        if gr > 0 && !p.vegetable_only_fields.contains(&cell) {
            result.push(Plant {
                cell,
                crop: Crop::Grain,
                extra: false,
            });
            gr -= 1
        } else if ve > 0 {
            result.push(Plant {
                cell,
                crop: Crop::Vegetable,
                extra: false,
            });
            ve -= 1
        }
    }
    result
}
fn animal_plan(p: &Player, animal: Animal, quantity: u32) -> AnimalPlan {
    let mut plan = AnimalPlan::discard_all(animal, 0);
    let mut remaining = quantity;
    if remaining > 0 && p.pet.is_none() {
        plan.pet = true;
        remaining -= 1;
    }
    for pasture in &p.pastures {
        if remaining == 0 {
            break;
        }
        if pasture.animal.is_none() || pasture.animal == Some(animal) {
            let free = p.pasture_capacity(pasture) - pasture.quantity;
            let add = remaining.min(free);
            if add > 0 {
                plan.to_pastures.push((pasture.id, add));
                remaining -= add
            }
        }
    }
    for (cell_index, cell) in p.farm.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if matches!(cell.tile, Tile::Empty) && cell.stable && cell.stable_animal.is_none() {
            plan.to_stables.push(cell_index);
            remaining -= 1
        }
    }
    // If none of the animals can be kept, a fire lets the player convert rather than lose them.
    if remaining > 0 && p.improvements.iter().any(|i| i.is_cooking()) {
        plan.cook = remaining;
        remaining = 0
    }
    plan.discard = remaining;
    plan
}
fn improvement_choice(obs: &Observation) -> Option<Improvement> {
    let payer = crate::cards::payer_before_improvement_cost(
        &obs.card_definitions,
        &obs.public.players[obs.player_id],
    )
    .ok()?;
    let p = payer.as_ref();
    let market = &obs.public.improvement_market;
    market
        .iter()
        .copied()
        .filter(|&i| {
            // Same discounted affordability the engine's can_buy uses, so a
            // legal MajorImprovement space always has a purchasable detail.
            crate::engine::affordable(p, i)
                || matches!(i, Improvement::Hearth4 | Improvement::Hearth5)
                    && p.improvements
                        .iter()
                        .any(|x| matches!(x, Improvement::Fireplace2 | Improvement::Fireplace3))
        })
        .max_by_key(|i| match i {
            Improvement::Hearth4 | Improvement::Hearth5 => 50,
            Improvement::Fireplace2 | Improvement::Fireplace3 => 45,
            Improvement::Well => 40,
            Improvement::ClayOven | Improvement::StoneOven => 35,
            _ => 20,
        })
}
/// Value weight for one on-play choice option (C007 刈り鋏): resolve a
/// per-animal option against the owner's current state and compare it with
/// the plain amount. Deterministic: the lower index wins ties.
fn choice_gain_value(
    set: &crate::cards::CardSet,
    player: &crate::model::Player,
    option: &crate::cards::ChoiceGainOption,
) -> i64 {
    if option
        .cost
        .iter()
        .any(|(good, amount)| player.supply.get(*good) < *amount)
    {
        return i64::MIN;
    }
    let count = match option.per_animal {
        Some(animal) => Some(player.animal_count(animal)),
        None => option.per_count.map(|kind| match kind {
            crate::cards::CountKind::Occupations => {
                crate::cards::occupation_count(set, player) as u32
            }
            crate::cards::CountKind::ClayRooms => crate::cards::clay_room_count(player) as u32,
            crate::cards::CountKind::Improvements => {
                crate::cards::improvement_count_in_front(set, player)
            }
            crate::cards::CountKind::FamilyMembers => player.family as u32,
            crate::cards::CountKind::MajorImprovementsBottomRow => {
                crate::cards::major_improvements_bottom_row(player) as u32
            }
            crate::cards::CountKind::SownFields => crate::cards::sown_field_count(player) as u32,
            crate::cards::CountKind::GrowingCropFields(crop) => {
                crate::cards::growing_crop_field_count(player, crop)
            }
            crate::cards::CountKind::Rooms => player.rooms() as u32,
        }),
    };
    let amount = count.map_or(option.amount, |count| option.amount.saturating_mul(count));
    let gain = card_good_value(option.good) * i64::from(amount);
    let cost: i64 = option
        .cost
        .iter()
        .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
        .sum();
    gain - cost
}

/// Index of the best on-play choice option for the owner.
/// Build a deterministic, legal round-space selection from the player's
/// observation. Selection policy lives here, outside the rules engine.
fn policy_card_field_sites(player: &Player, maximum: u8) -> Vec<usize> {
    let mut farm = player.clone();
    let mut cells = Vec::new();
    for _ in 0..maximum {
        let Some(cell) = (0..farm.farm.len())
            .find(|&cell| crate::engine::plow_at(&mut farm, cell, true).is_ok())
        else {
            break;
        };
        cells.push(cell);
    }
    cells
}

fn card_play_detail(
    obs: &Observation,
    space: Space,
    card_id: String,
    occupation: bool,
    fee: u32,
) -> Option<Detail> {
    use crate::cards::{CardEffect, RoundSpaceTargets};
    use crate::model::RoundSpacePayload;
    let card = obs
        .card_definitions
        .iter()
        .find(|card| card.id == card_id)?;
    let card_set = crate::cards::CardSet {
        definitions: obs.card_definitions.clone(),
    };
    let payer = crate::engine::placement_payer(
        &obs.card_definitions,
        &obs.public.players[obs.player_id],
        &obs.public,
        Some(space),
    );
    let player = payer.as_ref();
    if !occupation {
        if let Some(first_payload) = card.effects.iter().find_map(|effect| match effect {
            CardEffect::OnPlayPlaceAlternatingPayloads { first, .. } => Some(*first),
            _ => None,
        }) {
            return Some(Detail::PlayMinorRoundSpaceOrder {
                card_id,
                first_payload,
            });
        }
    }
    let mut supply = crate::cards::projected_card_supply(
        &obs.card_definitions,
        card,
        player,
        fee,
        crate::cards::CardPlayContext::for_seat(&obs.public, obs.player_id),
        None,
    )
    .ok()?;
    if !occupation {
        if let Some(maximum) = card.effects.iter().find_map(|effect| match effect {
            CardEffect::OnPlayPlowUpTo { maximum, .. } => Some(*maximum),
            _ => None,
        }) {
            let cells = policy_card_field_sites(player, maximum);
            return Some(Detail::PlayMinorWithPlow { card_id, cells });
        }
    }
    if !occupation {
        let mut projected = player.clone();
        projected.supply = supply.clone();
        for effect in &card.effects {
            let option = match effect {
                CardEffect::OnPlayChoiceGain { options } => {
                    choice_index(&card_set, &projected, options)
                }
                CardEffect::OnPlayReturnStablesForGood { max_stables, .. } => projected
                    .farm
                    .iter()
                    .filter(|cell| {
                        cell.stable
                            && !matches!(cell.tile, Tile::Pasture { .. })
                            && cell.stable_animal.is_none()
                    })
                    .count()
                    .min(*max_stables as usize),
                CardEffect::OnPlayPayAlternativeCost { options } => {
                    (0..options.len()).find(|&option| {
                        crate::cards::validate_minor_choice(card, &projected, option).is_ok()
                    })?
                }
                CardEffect::OnPlayBuyAnimalWithFood { options } => {
                    (0..=options.len()).rev().find(|&option| {
                        crate::cards::validate_minor_choice(card, &projected, option).is_ok()
                    })?
                }
                CardEffect::OnPlayExchangeUpTo { .. }
                | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => 0,
                _ => continue,
            };
            return Some(Detail::PlayMinorChoice { card_id, option });
        }
    }
    let mut selected = None;
    // E139 ウサギ飼い: the placed food amount grows with the chosen round's
    // offset, so the deterministic policy chooses the last round (14) for
    // the maximum amount. In round 14 there is no future round to choose
    // and the plain occupation detail resolves as a no-op.
    if occupation
        && obs.public.round < 14
        && card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayPlaceFoodOnChosenFutureRound))
    {
        selected = Some(vec![14]);
    }
    for effect in &card.effects {
        let CardEffect::OnPlayPlaceOnRoundSpaces {
            targets,
            payloads,
            from_supply,
            ..
        } = effect
        else {
            continue;
        };
        let (candidates, min, max) = match targets {
            RoundSpaceTargets::ChooseOffsets { offsets, min, max } => (
                offsets
                    .iter()
                    .filter_map(|o| obs.public.round.checked_add(*o))
                    .filter(|r| *r > obs.public.round && *r <= 14)
                    .collect::<Vec<_>>(),
                *min,
                *max,
            ),
            RoundSpaceTargets::ChooseConsecutive { min, max } => (
                ((u16::from(obs.public.round) + 1)..=14)
                    .map(|r| r as u8)
                    .collect(),
                *min,
                *max,
            ),
            RoundSpaceTargets::ChooseFutureOdd { min, max } => (
                ((u16::from(obs.public.round) + 1)..=14)
                    .filter(|r| r % 2 == 1)
                    .map(|r| r as u8)
                    .collect(),
                *min,
                *max,
            ),
            _ => continue,
        };
        if selected.is_some() {
            return None;
        }
        let mut rounds = Vec::new();
        let mut stables = player.stables_committed();
        for (index, round) in candidates.into_iter().take(usize::from(max)).enumerate() {
            let payload = if payloads.len() == 1 {
                payloads.first()
            } else {
                payloads.get(index)
            }?;
            if *from_supply {
                match payload {
                    RoundSpacePayload::Good { good, amount }
                        if supply.pay(*good, *amount).is_err() =>
                    {
                        break
                    }
                    RoundSpacePayload::Stable if stables >= 4 => break,
                    RoundSpacePayload::Stable => stables += 1,
                    _ => {}
                }
            }
            rounds.push(round);
        }
        if rounds.len() < usize::from(min)
            || targets
                .validate_selection(obs.public.round, &rounds)
                .is_err()
        {
            return None;
        }
        selected = Some(rounds);
    }
    Some(match (occupation, selected) {
        (true, Some(rounds)) => Detail::PlayOccupationWithRoundSpaces { card_id, rounds },
        (false, Some(rounds)) => Detail::PlayMinorWithRoundSpaces { card_id, rounds },
        (true, None) => {
            if let Some(options) = card.effects.iter().find_map(|effect| match effect {
                CardEffect::OnPlayChoiceGain { options } => Some(options.as_slice()),
                _ => None,
            }) {
                let mut projected = player.clone();
                projected.supply = supply.clone();
                return Some(Detail::PlayOccupationChoice {
                    card_id,
                    option: choice_index(&card_set, &projected, options),
                });
            }
            if let Some((max_round, goods)) = card.effects.iter().find_map(|e| match e {
                CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { max_round, goods } => {
                    Some((*max_round, goods))
                }
                _ => None,
            }) {
                if obs.public.round <= max_round && !goods.is_empty() {
                    let option = goods
                        .iter()
                        .enumerate()
                        .max_by_key(|(_, g)| player.supply.get(**g))
                        .map_or(0, |(idx, _)| idx);
                    return Some(Detail::PlayOccupationChoice { card_id, option });
                }
            }
            Detail::PlayOccupation { card_id }
        }
        (false, None) => Detail::PlayMinor { card_id },
    })
}

fn choice_index(
    set: &crate::cards::CardSet,
    player: &crate::model::Player,
    options: &[crate::cards::ChoiceGainOption],
) -> usize {
    let mut best = 0usize;
    let mut best_value = i64::MIN;
    for (i, option) in options.iter().enumerate() {
        let value = choice_gain_value(set, player, option);
        if i == 0 || value > best_value {
            best = i;
            best_value = value;
        }
    }
    best
}

impl DetailPolicy for SimpleDetails {
    fn produce(&self, obs: &Observation, space: Space) -> Option<Action> {
        let player = &obs.public.players[obs.player_id];
        let payer = if space == Space::Fencing {
            crate::engine::checked_placement_payer(
                &obs.card_definitions,
                player,
                &obs.public,
                Some(space),
            )?
        } else {
            crate::engine::placement_payer(&obs.card_definitions, player, &obs.public, Some(space))
        };
        let p = payer.as_ref();
        let play_context = crate::cards::CardPlayContext::for_seat(&obs.public, obs.player_id);
        let card_set = crate::cards::CardSet {
            definitions: obs.card_definitions.clone(),
        };
        let detail = match space {
            Space::Lessons | Space::ExtraLessons => {
                let count = p
                    .played_cards
                    .iter()
                    .filter(|id| {
                        obs.card_definitions
                            .iter()
                            .any(|c| c.id == **id && c.kind == crate::cards::CardKind::Occupation)
                    })
                    .count();
                let fee = if space == Space::Lessons {
                    u32::from(count > 0)
                } else if obs.public.players.len() == 3 || count >= 2 {
                    2
                } else {
                    1
                };
                let card_id = obs
                    .hand
                    .iter()
                    .find(|id| {
                        obs.card_definitions.iter().any(|card| {
                            card.id == **id
                                && card.kind == crate::cards::CardKind::Occupation
                                && crate::cards::can_play_in_context(
                                    &card_set,
                                    card,
                                    p,
                                    play_context,
                                    fee,
                                )
                        })
                    })?
                    .clone();
                card_play_detail(obs, space, card_id, true, fee)?
            }
            Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::DayLaborer
            | Space::GrainSeeds
            | Space::VegetableSeeds
            | Space::WesternQuarry
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers
            | Space::FamilyGrowthWithRoom
            | Space::ModestFamilyGrowth
            | Space::FamilyGrowthNoRoom => Detail::None,
            Space::MeetingPlace => match major_via_minor_buy(obs, p) {
                Some(action) => action.detail,
                None => Detail::None,
            },
            Space::ResourceMarket => {
                if obs.public.players.len() == 3 {
                    Detail::MarketChoice(Good::Stone)
                } else {
                    Detail::None
                }
            }
            Space::Farmland => {
                let pair = crate::engine::may_plow_two(p, &obs.card_definitions)
                    .then(|| crate::engine::skimmer_plow_pairs(p).next())
                    .flatten();
                if let Some(cells) = pair {
                    Detail::PlowTwo { cells }
                } else {
                    Detail::Plow {
                        cell: empty_field_target(p)?,
                    }
                }
            }
            Space::FarmExpansion => {
                let room = if crate::engine::can_build_room_with_reed_discount(p, 0) {
                    empty_room_target(p)
                } else {
                    None
                };
                if let Some(cell) = room {
                    Detail::Build {
                        rooms: vec![cell],
                        stables: vec![],
                    }
                } else if let Some(rooms) =
                    crate::engine::affordable_room_bundle(p, 0, Some(obs.public.round))
                {
                    Detail::Build {
                        rooms,
                        stables: vec![],
                    }
                } else if p.supply.wood >= 2
                    || (p.supply.clay >= 1 && p.played_cards.iter().any(|id| id == "C056"))
                {
                    Detail::Build {
                        rooms: vec![],
                        stables: vec![stable_target(p)?],
                    }
                } else {
                    return None;
                }
            }
            Space::Fencing => {
                if let Some(group) = small_pasture(p) {
                    Detail::Fence {
                        pastures: vec![group],
                    }
                } else if let Some(pastures) = crate::engine::split_candidate(p) {
                    Detail::Fence { pastures }
                } else if let Some((pastures, occupancy)) =
                    crate::engine::split_occupied_candidate(p)
                {
                    Detail::FenceDetailed {
                        pastures,
                        occupancy,
                    }
                } else {
                    let (pastures, occupancy) = crate::engine::general_split_candidate(p)?;
                    Detail::FenceDetailed {
                        pastures,
                        occupancy,
                    }
                }
            }
            Space::GrainUtilization => {
                let plant = plantings(p, None);
                // Baking is allocated by the replaceable detail policy, not
                // chosen by rule application. A default policy may still use
                // the oven(s) and then one cooking card.
                let unplanted_grain = p
                    .supply
                    .grain
                    .saturating_sub(plant.iter().filter(|x| x.crop == Crop::Grain).count() as u32);
                let mut remaining = if plant.is_empty() {
                    // B067 can make baking legal even with no grain in hand.
                    // Count only the acting player's visible accumulation workers,
                    // before they place the baking worker.
                    let workers = obs
                        .public
                        .space_occupant_owner
                        .iter()
                        .filter(|&(&space, &owner)| {
                            owner == obs.player_id
                                && space.is_accumulation_space(obs.public.players.len(), true)
                        })
                        .count() as u32;
                    let guaranteed_grain = p
                        .played_cards
                        .iter()
                        .filter_map(|id| card_set.definition(id))
                        .flat_map(|card| &card.effects)
                        .filter_map(|effect| match effect {
                            crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                                good: Good::Grain,
                                amount,
                            } => Some(amount.saturating_mul(workers)),
                            _ => None,
                        })
                        .fold(0u32, u32::saturating_add);
                    unplanted_grain.saturating_add(guaranteed_grain)
                } else {
                    0
                };
                let mut baking = Vec::new();
                for (improvement, cap) in [(Improvement::ClayOven, 1), (Improvement::StoneOven, 2)]
                {
                    if p.improvements.contains(&improvement) && remaining > 0 {
                        let grain = remaining.min(cap);
                        remaining -= grain;
                        baking.push(BakeAllocation { improvement, grain });
                    }
                }
                if remaining > 0 {
                    if let Some(improvement) = p
                        .improvements
                        .iter()
                        .copied()
                        .find(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5))
                        .or_else(|| {
                            p.improvements.iter().copied().find(|i| {
                                matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3)
                            })
                        })
                    {
                        baking.push(BakeAllocation {
                            improvement,
                            grain: remaining,
                        });
                    }
                }
                if plant.is_empty() && baking.is_empty() {
                    return None;
                }
                Detail::SowDetailed {
                    plantings: plant,
                    baking,
                }
            }
            Space::Cultivation => {
                let pair = crate::engine::may_plow_two(p, &obs.card_definitions)
                    .then(|| crate::engine::skimmer_plow_pairs(p).next())
                    .flatten();
                if let Some(cells) = pair {
                    let mut projected = p.clone();
                    for cell in cells {
                        crate::engine::plow_at(&mut projected, cell, true).ok()?;
                    }
                    Detail::CultivateTwo {
                        cells,
                        plantings: plantings(&projected, None),
                    }
                } else {
                    let cell = empty_field_target(p);
                    Detail::Cultivate {
                        plow: cell,
                        plantings: plantings(p, cell),
                    }
                }
            }
            Space::MajorImprovement => {
                if let Some(improvement) = improvement_choice(obs) {
                    Detail::Buy {
                        improvement,
                        instant_bake: 0,
                    }
                } else {
                    let card_id = obs
                        .hand
                        .iter()
                        .find(|id| {
                            obs.card_definitions.iter().any(|card| {
                                card.id == **id
                                    && card.kind == crate::cards::CardKind::MinorImprovement
                                    && crate::cards::can_play_in_context(
                                        &card_set,
                                        card,
                                        p,
                                        play_context,
                                        0,
                                    )
                            })
                        })?
                        .clone();
                    card_play_detail(obs, space, card_id, false, 0)?
                }
            }
            Space::HouseRedevelopment | Space::FarmRedevelopment => {
                let ordinary = Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                };
                if crate::engine::action_renovation_payment(p, None, None).is_some() {
                    ordinary
                } else {
                    crate::engine::action_renovation_payment(p, None, Some(&card_set))?;
                    Detail::WithConstructionPayment {
                        detail: Box::new(ordinary),
                        payment: crate::engine::ConstructionPayment::Renovation,
                    }
                }
            }
            Space::SheepMarket | Space::PigMarket | Space::CattleMarket => {
                let species = match space {
                    Space::SheepMarket => Animal::Sheep,
                    Space::PigMarket => Animal::Boar,
                    _ => Animal::Cattle,
                };
                let count = obs
                    .public
                    .animal_accumulations
                    .get(&space)
                    .copied()
                    .unwrap_or(0);
                Detail::Animals(animal_plan(p, species, count))
            }
            Space::AnimalMarket => Detail::Animals(animal_plan(p, Animal::Sheep, 1)),
        };
        Some(Action { space, detail })
    }
}

/// A card-aware detail policy for M7 search. Unlike SimpleDetails (which
/// takes the first playable card), this scores only the observing player's
/// known hand and makes a deterministic choice. It never reads hidden Game.
pub struct CardChoiceDetails;

fn card_good_value(good: Good) -> i64 {
    match good {
        Good::Food => 3,
        Good::Grain | Good::Vegetable => 4,
        Good::Wood | Good::Clay | Good::Reed | Good::Stone => 3,
    }
}

fn card_animal_value(animal: Animal) -> i64 {
    match animal {
        Animal::Sheep => 4,
        Animal::Boar => 5,
        Animal::Cattle => 6,
    }
}

/// Score the card's actual immediate resource/point change after payments,
/// then add a bounded forecast for explicitly recurring or passive effects.
/// This avoids treating conditional on-play rewards as unconditional.
fn card_priority(
    set: &crate::cards::CardSet,
    card: &crate::cards::CardDefinition,
    player: &Player,
    fee: u32,
    context: crate::cards::CardPlayContext<'_>,
) -> Option<i64> {
    use crate::bureaucrat_scoring_ops::unstarted_rounds_remaining;
    use crate::cards::CardEffect;
    let round = context.round();
    let mut after = player.clone();
    let mut hand = vec![card.id.clone()];
    crate::cards::play_in_context(
        set, &mut hand, &mut after, &card.id, card.kind, context, fee,
    )
    .ok()?;
    let mut value = i64::from(after.card_points - player.card_points) * 6;
    for good in [
        Good::Food,
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Grain,
        Good::Vegetable,
    ] {
        value += card_good_value(good)
            * (i64::from(after.supply.get(good)) - i64::from(player.supply.get(good)));
    }
    let horizon = i64::from(15u8.saturating_sub(round)).min(5);
    for effect in &card.effects {
        value += match effect {
                // Exact gains and discounted costs were simulated above.
                                CardEffect::OnPlayGain { .. }
                                | CardEffect::OnPlayGainAnimal { .. }
                | CardEffect::OnPlayGainChoice { .. }
                                | CardEffect::OnPlayGainPerStored { .. }
                                | CardEffect::OnPlayGainIfHouse { .. }
                                | CardEffect::OnPlayGainIfHarvestsEqualOccupations { .. }
                                | CardEffect::OnPlayGainIfRoomCount { .. }
                                | CardEffect::OnPlayGainByEmptyFields { .. }
                                | CardEffect::OnPlayGainByAnimalTiers { .. }
                                | CardEffect::OnPlayGainIfRemainingRounds { .. }
                                | CardEffect::OnPlayGainPerImprovementPlayed { .. }
                                | CardEffect::OnPlayGainEachWithAtLeast { .. }
                                | CardEffect::OnPlayGainAmountEqualRound { .. }
                                | CardEffect::OnPlayGainIfRound { .. }
                                | CardEffect::OnPlayGainIfPlayerCount { .. }
                                // The single-player projection cannot update the opponents.
                                | CardEffect::OnPlayGainEachOtherPlayer { .. }
                                // This projection has no improvement market;
                                // do not pretend the paid Fireplace is a gain.
                                | CardEffect::OnPlayBuildFireplace
                                | CardEffect::OnPlaySiteManagerPurchase
                                // The headless default declines without choosing a crop.
                                | CardEffect::OnPlayFurrows
                                | CardEffect::OnPlayCarriageTrip
                                // A006 納屋: the owned-pair gains are simulated
                                // exactly by the cards::play projection above.
                                | CardEffect::OnPlayGainPerMatchingImprovement { .. }
                                | CardEffect::OnPlayScheduleNonWoodHouse { .. }
                                | CardEffect::Prerequisite { .. }
                                | CardEffect::PlayCost { .. }
                                | CardEffect::AdditionalPlayCostInRounds { .. } | CardEffect::PlayCostPerFamilyMember { .. }
                                | CardEffect::AfterAnimalAcquisitionBonusPoints { .. }
                                | CardEffect::AfterImprovementGainAnimalIfMajor { .. }
                                // This static estimate does not predict whether a player bakes.
                                | CardEffect::AfterBakeBreadGainIfAnimal { .. }
                                // t_45273004: conditional before/after-worker
                                // gains are not simulated by the projection
                                // (the round-card condition needs game state
                                // the value projection does not model).
                                | CardEffect::BeforeWorkerGainIfRevealedInRounds { .. }
                                | CardEffect::AfterWorkerGainIfPreHarvestRevealedCard { .. }
                                | CardEffect::BeforeWorkerGainIfMostRecentRoundCard { .. }
                                | CardEffect::BeforeWorkerChoiceAndGainIfMostRecentRoundCard { .. }
                                | CardEffect::AfterWorkerGainIfRevealedInRounds { .. }
                                | CardEffect::AfterWorkerRoundGatedGain { .. }
                                | CardEffect::AfterWorkerChoiceGain { .. }
                                // A027: the granted build is an immediate Before
                                // effect like its on-play siblings — value 0.
                                | CardEffect::OnPlayBuildMajorImprovement { .. } => 0,
                | CardEffect::PlaceClayOnUnusedFarmyard
                | CardEffect::FreePlayRoundOneLaborStart
                | CardEffect::AfterWorkerBonusPoints { .. }
                | CardEffect::OpenAirFarmer
                | CardEffect::AfterClaySpacePlaceClayToPlow
                | CardEffect::AfterReedBankExchangeReedForVegetable
                | CardEffect::BeforeFinalHarvestCollectAllBoardGoods
                | CardEffect::AfterGrainUtilizationPlaceFoodForBonusPoint => 0,
                CardEffect::BeforeWorkerGainIfAccumulatedWood { food, .. } => {
                    card_good_value(Good::Food) * i64::from(*food) * horizon
                }
                #[cfg(test)]
                // Test-only probe; never part of a real evaluated pool.
                CardEffect::PendingProbe { .. } => 0,
                CardEffect::AnimalHolding { .. } => {
                    // Bounded heuristic: one animal worth ~4 points per
                    // remaining round (scoring + breeding value).
                    horizon * 4
                }
                CardEffect::AfterWorkerGainBundle { spaces, goods } => {
                    goods.iter().map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                        .sum::<i64>() * (spaces.len() as i64) * horizon
                }
                CardEffect::AfterWorkerGain { good, amount, .. }
                | CardEffect::StartRoundGain { good, amount, .. }
                | CardEffect::StartRoundGainIfFoodAtLeastRound { good, amount, .. }
                // C116's wood-per-food-cost is occupation-cost dependent; the
                                // heuristic treats one grant per remaining round as an upper bound.
                                | CardEffect::AfterOccupationGainPerFoodCost { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                CardEffect::AfterWorkerGainIfOwnsAnimal { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // A068 アスパラガスの贈り物: the fence-count-vs-round
                                // condition depends on farm history the heuristic cannot
                                // read; value the gain optimistically at one grant per
                                // remaining round, mirroring the sibling conditional arm.
                                CardEffect::AfterWorkerGainIfFencesAtLeastRound {
                                    good,
                                    amount,
                                    ..
                                } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // A052: conditional on a standing pig-market accumulation;
                                // value at the same conditional discount as A140/E111.
                                CardEffect::AfterWorkerGainIfAnimalAccumulationAtLeast { good, amount, .. } => {
                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                }
                                                                // t_128d1f02 action-space trigger chapter: the pre-placement
                                                                // accumulation counts and worker ordinals these cards read are
                                                                // board state this heuristic cannot see, so value the largest
                                                                // tier row at the same conditional discount as A052.
                                                                CardEffect::AfterWorkerOrdinalAccumulationGain { tiers, .. } => {
                                                                    let best = tiers
                                                                        .iter()
                                                                        .map(|(_, row)| {
                                                                                                                                                    row.iter()
                                                                                .map(|(good, amount)| {
                                                                                    card_good_value(*good) * i64::from(*amount)
                                                                                })
                                                                                .sum::<i64>()
                                                                        })
                                                                        .max()
                                                                        .unwrap_or(0);
                                                                    best * horizon / 2
                                                                }
                                                                CardEffect::AfterWorkerAccumulationCountGain { tiers, .. } => {
                                                                    let best = tiers
                                                                        .iter()
                                                                        .map(|(_, row)| {
                                                                            row.iter()
                                                                                .map(|(good, amount)| {
                                                                                    card_good_value(*good) * i64::from(*amount)
                                                                                })
                                                                                .sum::<i64>()
                                                                        })
                                                                        .max()
                                                                        .unwrap_or(0);
                                                                    best * horizon / 2
                                                                }
                                                                CardEffect::AfterWorkerGainByOtherAccumulation { tiers } => {
                                                                    tiers.iter().map(|tier| card_good_value(tier.reward_good)
                                                                        * i64::from(tier.reward_amount))
                                                                        .max().unwrap_or(0) * horizon / 2
                                                                }
                                                                CardEffect::AfterWorkerUnusedAccumulationAtLeastGain { gains, .. }
                                                                | CardEffect::AfterWorkerGainIfStockAtMost { gains, .. } => {
                                                                    gains
                                                                        .iter()
                                                                        .map(|(good, amount)| {
                                                                            card_good_value(*good) * i64::from(*amount)
                                                                        })
                                                                        .sum::<i64>()
                                                                        * horizon
                                                                        / 2
                                                                }
                                                                // One animal at most, and only while the owner keeps
                                                                // none at home: value a quarter of the animal.
                                                                CardEffect::AfterWorkerAnimalMarketAdjacentGain { animal, .. }
                                                                | CardEffect::AfterWorkerGainAnimalIfHomeEmpty { animal, .. } => {
                                                                    card_animal_value(*animal) * horizon / 4
                                                                }
                                                                // Rarely fires at the cap: value a quarter of the
                                                                // cap's worth of food.
                                                                CardEffect::AfterWorkerGainPerMarketAnimal { good, cap, .. } => {
                                                                    card_good_value(*good) * i64::from(*cap) * horizon / 4
                                                                }
                                                                // Counting baking improvements the owner owns is
                                                                // outside this heuristic; assume one.
                                                                CardEffect::AfterWorkerGainPerBakingImprovement { good, amount, .. } => {
                                                                    card_good_value(*good) * i64::from(*amount) * horizon
                                                                }
                                // C068 書棚: fixed gain per occupation played; similar heuristic to
                                // PerFoodCost but without food-cost scaling.
                                | CardEffect::AfterOccupationGain { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // E089 厩大工: free stable at 2nd/3rd/5th/7th occupation.
                                CardEffect::AfterOccupationBuildStableAtCounts { counts, .. } => {
                                    i64::try_from(counts.len()).unwrap_or(1) * 18
                                }
                                CardEffect::AfterWorkerGainPerNewAnimal { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerSpaceIfOtherSpaceAccumulationGain {
                                    good,
                                    amount,
                                    ..
                                } => card_good_value(*good) * i64::from(*amount) * horizon / 3,
                                CardEffect::AfterWorkerGainIfUsed { good, amount, .. }
                                | CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
                                    good,
                                    amount,
                                }
                                | CardEffect::HarvestFieldGain { good, amount, .. }
                | CardEffect::AfterClayConstructionGain { good, amount }
                | CardEffect::BeforeBakeGainPerAccumulationWorker { good, amount }
                | CardEffect::BeforeBakeOptionalExchange {
                    gain_good: good,
                    gain_amount: amount,
                    ..
                }
                | CardEffect::AfterRoomBuildGain { good, amount, .. }
                | CardEffect::AfterSowGain { good, amount, .. }
                // D081 屋根梯子's printed stone follows the clay-bonus shape
                // (halved: at most two renovations per game, one stone each).
                | CardEffect::AfterRenovationGain { good, amount }
                // A120 レンガ大工: the renovation half of the round-space
                // placement family. Its scheduled clay arrives once per
                // round over the coming rounds (and only once per game), so
                // it is valued like D081's clay-bonus shape: a single
                // payload of `amount` at the recurring discount.
                | CardEffect::AfterRenovationPlaceOnRoundSpaces { good, amount, .. }
                | CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating { good, amount, .. }
                | CardEffect::AfterRoomBuildPlaceOnRoundSpaces { good, amount, .. }
                | CardEffect::AfterMajorImprovementPlaceOnRoundSpaces { good, amount, .. }
                // E111's halves fire only while the owner stays minor-free; the
                // heuristic accepts the conditional gain optimistically.
                | CardEffect::StartRoundGainIfNoMinorPlayed { good, amount, .. }
                                | CardEffect::HarvestFieldGainIfNoMinorPlayed { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                // B134 名家録の編纂者: the printed table pays food + bonus
                // points (3/2/1 by renovation round); value each unit like
                // food and halve like the other renovation follow-ups (at
                // most one stone renovation per game).
                CardEffect::AfterRenovationGainFoodAndPointsIfRoundInRange {
                    food,
                    points,
                    ..
                } => {
                    card_good_value(Good::Food) * i64::from(*food + *points) * horizon / 2
                }
                CardEffect::AfterSowGainPerDistinctCrop { amount }
                | CardEffect::AfterSowGainPerDistinctCropIncludingGrants { amount } => {
                    // Heuristic: ~1.5 distinct crops per sow action on average
                    card_good_value(Good::Food) * i64::from(*amount) * 3 / 2 * horizon / 2
                }
                // C084 ライ麦飼料 family (A084/C084/D167): one newborn
                // animal per non-harvest round that fires: average animal
                // value minus the grain paid each time, for the remaining
                // horizon (same shape as the other recurring-gain arms).
                CardEffect::SpecialBreed { grain, .. } => {
                    (card_animal_value(Animal::Boar)
                        - card_good_value(Good::Grain) * i64::from(*grain))
                        * horizon
                }
                CardEffect::NonHarvestRoundEndChooseExchange { options } => {
                    let best_gain = options
                        .iter()
                        .map(|(g, ga, r, ra)| {
                            card_good_value(*r) * i64::from(*ra)
                                - card_good_value(*g) * i64::from(*ga)
                        })
                        .max()
                        .unwrap_or(0)
                        .max(0);
                    best_gain * horizon / 2
                }
                CardEffect::NonHarvestRoundEndBakeBread => {
                    card_good_value(Good::Food) * horizon / 2
                }
                CardEffect::NonHarvestRoundEndFoodDebt => {
                    let installments = (round..15)
                        .take(horizon as usize)
                        .filter(|round| !crate::model::HARVEST_ROUNDS.contains(round))
                        .count() as i64;
                    -card_good_value(Good::Food) * installments
                }
                                // A140 ショベル運搬人: the food amount equals the OTHER
                                // accumulation's current clay count, which this heuristic
                                // cannot read; approximate with a typical mid-game
                                // accumulation (2 clay) at the same conditional discount.
                                CardEffect::AfterWorkerGainOtherAccumulationFood { good, .. } => {
                                    card_good_value(*good) * 2 * horizon / 2
                                }
                                CardEffect::AfterWorkerOptionalBundleGain { owner_goods, others_good, others_amount, .. } => {
                                    let owner_value: i64 = owner_goods
                                        .iter()
                                        .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                                        .sum();
                                    (owner_value + card_good_value(*others_good) * i64::from(*others_amount)) * horizon / 4
                                }
                                // A137 川辺の羊飼い: one optional item from the paired
                                // space (reed for Sheep Market use, sheep for Reed Bank
                                // use). The heuristic cannot know which side the owner
                                // will use, so value the cheaper half at the same
                                // conditional discount as the sibling optional family.
                                CardEffect::AfterWorkerOptionalTakeOtherAccumulation { .. } => {
                                    card_good_value(Good::Reed)
                                        .min(card_animal_value(Animal::Sheep))
                                        * horizon
                                        / 4
                                }
                CardEffect::OnPlayFirstOccupationImprovementBonus
                | CardEffect::OnPlayUnstartedStageBonus => {
                    (i64::from(after.bonus_points) - i64::from(player.bonus_points)) * 6
                }
                CardEffect::OnPlayPayAnimal { .. } => 0,
                CardEffect::OnPlayGainPerCompletedRoundDiv { amount, .. } => {
                    i64::from(*amount) * 8
                }
                CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { goods, .. } => {
                    i64::from(goods.iter().map(|g| player.supply.get(*g)).max().unwrap_or(0)) * 4
                }
                CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. } => 8,
                // OnPlayGainPerCount (ch3 OnPlayGainPerCount chapter): the exact
                // per-count quantity needs board state this heuristic does not
                // have, so use a per-kind typical count at play time.
                CardEffect::OnPlayGainPerCount {
                    count_kind,
                    good,
                    amount,
                    ..
                } => {
                    let avg_count: i64 = match count_kind {
                        crate::cards::CountKind::Occupations => 2, // ~2 occupations mid-game
                        crate::cards::CountKind::ClayRooms => 1, // ~1 clay room after upgrade
                        crate::cards::CountKind::Improvements => 3, // ~3 improvements (base + 2 minor)
                        crate::cards::CountKind::FamilyMembers => 3, // ~3 family members
                        crate::cards::CountKind::MajorImprovementsBottomRow => 1,
                        crate::cards::CountKind::SownFields => 2, // ~2 sown fields
                        crate::cards::CountKind::GrowingCropFields(_) => 1,
                        crate::cards::CountKind::Rooms => 2, // initial house / modest room count
                    };
                    card_good_value(*good) * i64::from(*amount) * avg_count
                }
                // Round-start / preparation-phase cards (B070/B110/A096/B116/B089/
                // C103/E102) and the work-phase-start card (A076): the printed
                // gains are small fixed amounts once per round, valued at the
                // same horizon as the other round-start family.
                CardEffect::StartRoundGainIfStoneStock {
                    good,
                    amount,
                    round14_good,
                    round14_amount,
                } => {
                    let typical_good_value = |g: &Good| card_good_value(*g);
                    typical_good_value(good).max(typical_good_value(round14_good))
                        * i64::from((*amount).max(*round14_amount))
                        * horizon
                        / 2
                }
                CardEffect::StartRoundGainIfStoneSpaceRevealed { good, amount }
                | CardEffect::StartRoundGainIfReedBedReceivedReed { good, amount } => {
                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                }
                CardEffect::StartRoundBuildStableIfStoneHouse { wood_cost } => {
                    // One stable per round costs 1 wood on the printed card, so
                    // the saved wood is the value of the ability.
                    card_good_value(Good::Wood) * i64::from(*wood_cost) * horizon / 4
                }
                CardEffect::StartRoundBuyCropsIfHarvestRound { offers } => offers
                    .iter()
                    .map(|offer| {
                        card_good_value(offer.gain_good) * i64::from(offer.gain_amount)
                            - card_good_value(Good::Food) * i64::from(offer.cost_food)
                    })
                    .max()
                    .unwrap_or(0)
                    * 3
                    / 2,
                CardEffect::StartRoundChooseExchange { options } => options
                    .iter()
                    .flat_map(|o| o.receive.iter())
                    .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                    .max()
                    .unwrap_or(0)
                    / 2,
                CardEffect::StartRoundBuyGoodForFamilyFood { .. } => {
                    card_good_value(Good::Wood) * horizon / 2
                }
                CardEffect::WorkPhaseStartOptionalExchange { receive, .. } => receive
                    .iter()
                    .map(|(good, amount)| card_good_value(*good) * i64::from(*amount))
                    .sum::<i64>()
                    .max(0)
                    / 2,
                // D066/C061 bake-bread exchanges: net value per use (receive
                // minus give, plus the printed bonus points), halved like
                // the work-phase-start optional exchange.
                CardEffect::BeforeBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                }
                | CardEffect::AfterBakeBreadOptionalExchange {
                    give,
                    give_amount,
                    receive,
                    receive_amount,
                    bonus_points,
                } => {
                    let gain = card_good_value(*receive) * i64::from(*receive_amount);
                    let cost = card_good_value(*give) * i64::from(*give_amount);
                    ((gain - cost) + i64::from(*bonus_points) * 4).max(0) / 2
                }
                CardEffect::WorkPhaseStartGain {
                    good,
                    amount,
                    house,
                    rooms,
                } => {
                    let base = card_good_value(*good) * i64::from(*amount) * horizon;
                    if house.is_some() || rooms.is_some() {
                        base / 2
                    } else {
                        base
                    }
                }
                CardEffect::WorkPhaseStartGainPointsIfResources { points, .. } => {
                    i64::from(*points) * 6 * horizon / 2
                }
                CardEffect::Passive { .. } => horizon * 5,
                // B016 解体ハンマー's free stable saves the printed 2 wood and
                // doubles one pasture's capacity; halved like the other
                // optional triggers (at most two renovations per game).
                CardEffect::AfterRenovationBuildStable { .. } => horizon * 6,
                                CardEffect::EndGameBonus { .. } => 12,
                                // E136 all-player "most pastures" comparison — the
                                // shared bonus can also go to opponents; scored like
                                // the owner-only end-game bonuses.
                                CardEffect::AllPlayerEndGameBonus { .. } => 12,
                                // C135/E136: highest unstarted-rounds resource tier;
                                // only positive `fence_spaces` add free-pasture value.
                                CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                                    good,
                                    thresholds,
                                    fence_spaces,
                                } => {
                                    let top = thresholds
                                        .iter()
                                        .map(|(_, amount)| *amount)
                                        .max()
                                        .unwrap_or(0);
                                    card_good_value(*good) * i64::from(top)
                                        + horizon * 3 * i64::from(*fence_spaces)
                                }
                                // A136 監督官: value the cumulative
                                // unstarted-rounds tier from the shared
                                // helpers (the hand-less `cards::play`
                                // projection has no round context).
                                CardEffect::OnPlayGainByRemainingRounds { good, rows } => {
                                    let amount = crate::cards::resolve_threshold_tier(
                                        usize::from(unstarted_rounds_remaining(round)),
                                        rows,
                                    );
                                    card_good_value(*good) * i64::from(amount)
                                }
                                CardEffect::AfterHarvestBakeGain { amount } => i64::from(*amount) * horizon,
                                                                CardEffect::AfterHarvestGain { good, amount, .. }
                                | CardEffect::AfterHarvestGainIfAtLeast { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // E099 無関心な親: conditional on the stone
                                // house; same optimistic half-weight as the
                                // sibling house/work-phase-gated point arms.
                                CardEffect::AfterHarvestGainPointsIfHouse { points, .. } => {
                                    i64::from(*points) * 6 * horizon / 2
                                }
                                // C066: the conditional choice grants the primary or the
                                // upgrade gain; value the better of the two at the same
                                // optimistic discount as the sibling after-harvest arms.
                                CardEffect::AfterHarvestChooseGainIfAtLeast {
                                    good,
                                    amount,
                                    upgrade_gain,
                                    upgrade_amount,
                                    ..
                                } => {
                                    let primary = card_good_value(*good) * i64::from(*amount);
                                    let upgrade = card_good_value(*upgrade_gain) * i64::from(*upgrade_amount);
                                    primary.max(upgrade) * horizon
                                }
                                // A118: the exchange is plan-driven and capped at 2 buys per
                                                                // harvest, so value one purchase per remaining harvest at a
                                                                // 50% discount (mirrors the sibling conditional arms).
                                                                CardEffect::HarvestFieldOptionalExchange { gain, gain_amount, .. } => {
                                                                                                                                    card_good_value(*gain) * i64::from(*gain_amount) * horizon / 2
                                                                                                                                }
                                                                // C113 冬場の管理人: the fixed-policy end-of-harvest
                                                                // purchase nets the gained good against the food paid,
                                                                // once per harvest when affordable; halved like the
                                                                // sibling optional exchanges.
                                                                CardEffect::AfterHarvestOptionalExchange {
                                                                    cost,
                                                                    cost_amount,
                                                                    gain,
                                                                    gain_amount,
                                                                } => {
                                                                    let net = card_good_value(*gain) * i64::from(*gain_amount)
                                                                        - card_good_value(*cost) * i64::from(*cost_amount);
                                                                    net.max(0) * horizon / 2
                                                                }
                                                                                                                                // OnPlayExchange (A036/D009): value the receive resources.
                                                                // A036: food -> points (1 point ≈ 1 food value).
                                                                // D009: sheep -> boar + cattle (1 boar + 1 cattle ≈ 2 sheep value).
                                                                CardEffect::OnPlayExchange { receive, .. } => {
                                                                    receive
                                                                        .iter()
                                                                        .map(|res| match res {
                                                                            crate::cards::ExchangeResource::Good(g) => card_good_value(*g),
                                                                            crate::cards::ExchangeResource::Animal(a) => card_animal_value(*a),
                                                                            crate::cards::ExchangeResource::Points => 1, // 1 point ≈ 1 food value
                                                                        })
                                                                        .sum::<i64>()
                                                                        * horizon
                                                                }
                                                                // harvest_feeding automatic gains (D012): fixed per-harvest grant
                                                                                                                                CardEffect::HarvestFeedingGain { good, amount, .. } => {
                                                                                                                                    let good_val = good.map(card_good_value).unwrap_or(0);
                                                                                                                                    good_val * i64::from(*amount) * horizon
                                                                                                                                }
        CardEffect::HarvestFeedingGainIfHouse { good, clay_amount, stone_amount } => {
            let amount = match player.house {
                House::Clay => *clay_amount,
                House::Stone => *stone_amount,
                House::Wood => 0,
            };
            card_good_value(*good) * i64::from(amount) * horizon
        }
                                                                                                                                // harvest_feeding optional exchanges (A062, C055, C059, C063, D062, D084): plan-driven, conditional
                                                                                                                                CardEffect::HarvestFeedingOptionalExchange { options, .. } => {
                                                                                                                                    let max_food = options.iter().map(|o| o.receive_food).max().unwrap_or(0);
                                                                                                                                    let max_points = options.iter().map(|o| o.receive_points).max().unwrap_or(0);
                                                                                                                                    let has_animal = options.iter().any(|o| o.receive_animal);
                                                                                                                                    let animal_val = if has_animal { card_animal_value(Animal::Sheep) } else { 0 };
                                                                                                                                    (card_good_value(Good::Food) * i64::from(max_food) + animal_val + i64::from(max_points)) * horizon / 2
                                                                                                                                }
                                                                                                                                // E083 牧人の笛: conditional per-harvest animal gain (needs an
                                                                                                                                // empty unfenced stable), so valued at half the animal worth.
                                                                                                                                CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable { animal, amount, .. } => {
                                                                                                                                    card_animal_value(*animal) * i64::from(*amount) * horizon / 2
                                                                                                                                }
                                                                                                                                // New variants for market followup cards (PR #393)
                                // New variants for market followup cards (PR #393)
                                // New variants for after_worker_space simple gain cards (B017, B047, B051, B060, B063)
                                CardEffect::AfterWorkerSpendPlowField { .. } => horizon * 4, // plowing is valuable
                                CardEffect::HarvestBreedingOptionalBuy { gain_good, gain_amount, .. } => {
                                    card_good_value(*gain_good) * i64::from(*gain_amount) * 2
                                }
                                CardEffect::AfterWorkerOptionalBuyBuildingResource { .. } => {
                                    horizon * 2
                                }
                                CardEffect::AfterWorkerOptionalBuySpecificAnimal { .. }
                                | CardEffect::AfterWorkerOptionalBuyAnimalFromTable { .. } => {
                                    horizon * 3
                                }
                                CardEffect::AfterAnimalMarketOptionalBuySameAnimal { .. } => {
                                    horizon * 2
                                }
                                CardEffect::AfterBuildRoomOptionalFamilyGrowth { .. } => {
                                    horizon * 5
                                }
                                CardEffect::AfterWorkerScheduleFood { rounds, .. } => {
                                    // Each use places 1 food on each of N future rounds
                                    card_good_value(Good::Food) * i64::from(*rounds) * horizon / 4
                                }
                                CardEffect::AfterWorkerGainPerAnimal { good, per, .. } => {
                                    // Approximate with 2 animals mid-game
                                    card_good_value(*good) * i64::from(*per) * 2 * horizon / 4
                                }
                                CardEffect::AfterWorkerOptionalFamilyGrowthForPenalty { .. } => {
                                    120 * horizon / 4
                                }
                                CardEffect::OnAnyPlayerBuildingResourceConverterPlayed => {
                                    (card_good_value(Good::Wood) + card_good_value(Good::Reed))
                                        * horizon
                                        / 4
                                }
                                CardEffect::AfterWorkerPayToScheduleFood { pay_good, pay_amount, rounds, .. } => {
                                    // Net value: food gained minus grain paid
                                    let food_value = card_good_value(Good::Food) * i64::from(*rounds);
                                    let pay_cost = card_good_value(*pay_good) * i64::from(*pay_amount);
                                    (food_value - pay_cost) * horizon / 4
                                }
                                CardEffect::AfterWorkerOptionalExchange { give, give_amount, receive, receive_amount, .. } => {
                                    // Net value per use
                                    let gain = card_good_value(*receive) * i64::from(*receive_amount);
                                    let cost = card_good_value(*give) * i64::from(*give_amount);
                                    (gain - cost) * horizon / 4
                                }
                                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                                    pay_good,
                                    pay_amount,
                                    animal,
                                    amount,
                                    ..
                                } => {
                                    // Net value per use: animal gained minus the
                                    // payment resource spent.
                                    (card_animal_value(*animal) * i64::from(*amount)
                                        - card_good_value(*pay_good) * i64::from(*pay_amount))
                                        * horizon
                                        / 4
                                }
                                // A164 柴刈り: net value per use; the paid wood
                                // returns to the accumulation space, so the
                                // exchange only defers spending it.
                                CardEffect::AfterWorkerSpendAnimalExchange { give, give_amount, animal, animal_amount, .. } => {
                                    let gain = card_animal_value(*animal) * i64::from(*animal_amount);
                                    let cost = card_good_value(*give) * i64::from(*give_amount);
                                    (gain - cost) * horizon / 4
                                }
                                CardEffect::StockProtectorFencing { wood } => card_good_value(Good::Wood) * i64::from(*wood) * horizon / 4,
                                CardEffect::AfterOwnFamilyGrowthGain { good, amount } => {
                                    card_good_value(*good)
                                        * i64::from(*amount)
                                        * i64::from(5u8.saturating_sub(after.family))
                                }
                                CardEffect::AfterOtherPlayerFifthPersonGain { good, amount } => card_good_value(*good) * i64::from(*amount),
                                CardEffect::AfterRoomBuildPerRoomFoodPoints { .. } => 0,
                                CardEffect::AfterAnyWoodRoomBuildGain { good, amount } | CardEffect::AfterOtherPlayerRenovationGain { good, amount } => card_good_value(*good) * i64::from(*amount) * horizon / 3,
                                CardEffect::AfterAnyWorkerGain { good, amount, .. }
                                | CardEffect::AfterAnyWorkerOthersGain { good, amount, .. }
                                | CardEffect::AfterOtherPlayerWorkerGain { good, amount, .. }
                                | CardEffect::AfterAnyWorkerWoodlandPairGain { good, amount, .. }
                                | CardEffect::AfterAnyWorkerPigMarketGain { good, amount } => {
                                    // Fires on any player's use of the space; approximate with per-round expectation
                                    card_good_value(*good) * i64::from(*amount) * horizon / 4
                                }
                                CardEffect::AfterAnyWorkerGainByCountIfNotActor {
                                    base_good,
                                    base_amount,
                                    ..
                                } => {
                                    // B143: fires on any player's use of Hollow;
                                    // value the base clay gain at per-round expectation.
                                    card_good_value(*base_good) * i64::from(*base_amount) * horizon / 4
                                }
                                CardEffect::HarvestStartGain { good, amount } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::HarvestStartGainAnimalByFencedStables => horizon * 3,
                                CardEffect::BeforeBakeBreadGainPerAccumulationWorker {
                                    good,
                                    amount,
                                } => card_good_value(*good) * i64::from(*amount) * horizon / 2,
                                CardEffect::HarvestStartGainIfFields { good, amount, .. } => {
                                                                    // Conditional on field count; optimistic half-weight
                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                }
                                                                                                                                // B-deck on-play chapter 1 (B002/B003/B005/B008/B009)
                                                                                                                                CardEffect::OnPlayBuildPasture { .. } => {
                                                                                                                                    // Free 1-space pasture: ~1-2 wood value + animal capacity
                                                                                                                                    horizon * 3
                                                                                                                                }
                                                                                                                                // E094 預言者: normal-cost fence grant — one
                                                                                                                                // cell's pasture value minus the wood paid for
                                                                                                                                // its new segments (half of the free grant).
                                                                                                                                CardEffect::OnPlayBuildFences => horizon * 2,
                                                                                                                                CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                                                                                                                                    // Draw occupation, play for food_cost or pass left.
                                                                                                                                    // Heuristic: ~1 occupation value - food_cost
                                                                                                                                    10 - i64::from(*food_cost)
                                                                                                                                }
                                                                                                                                CardEffect::OnPlayGainByHandOccupationCount { bands, .. } => {
                                                                                                                                    // Gain 1 resource based on hand occupation count.
                                                                                                                                    // Typical mid-game: 3-4 occupations -> stone (value ~2)
                                                                                                                                    card_good_value(bands[0].1) // first band's good as baseline
                                                                                                                                }
                                                                                                                                CardEffect::OnPlayExchangeGain {
                                                                                                                                    give,
                                                                                                                                    receive,
                                                                                                                                    give_amount,
                                                                                                                                    receive_amount,
                                                                                                                                    ..
                                                                                                                                } => {
                                                                                                                                    // Exchange give_amount of give for receive_amount of receive
                                                                                                                                    (card_good_value(*receive) * i64::from(*receive_amount))
                                                                                                                                        .saturating_sub(card_good_value(*give) * i64::from(*give_amount))
                                                                                                                                }
                                                                                                                                CardEffect::OnPlayGainOrExchangeAnimal {
                                                                                                                                    gain_good,
                                                                                                                                    gain_amount,
                                                                                                                                    pay_good,
                                                                                                                                    pay_amount,
                                                                                                                                    animal,
                                                                                                                                    ..
                                                                                                                                } => {
                                                                                                                                    // Gain gain_good or pay pay_good for animal
                                                                                                                                    // Heuristic: max of (gain value, animal value - pay cost)
                                                                                                                                    let gain_val = card_good_value(*gain_good) * i64::from(*gain_amount);
                                                                                                                                    let exchange_val = card_animal_value(*animal)
                                                                                                                                        .saturating_sub(card_good_value(*pay_good) * i64::from(*pay_amount));
                                                                                                                                    gain_val.max(exchange_val)
                                                                                                                                }
                                // A015/A018/A021/A023/A024 after_worker_space effects
                                CardEffect::AfterWorkerSpaceBuildStable { wood_cost, .. } => {
                                    // Build stable for reduced wood cost; value depends on board state
                                    i64::from(*wood_cost) * 3 * horizon / 4
                                }
                                CardEffect::AfterWorkerSpacePlowFields { amount, .. } => {
                                    // Plow fields; each field is worth ~3 food equivalent
                                    3 * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerSpaceFamilyGrowth { food_amount, .. } => {
                                    // Family growth (worth ~12) + food
                                    12 + card_good_value(Good::Food) * i64::from(*food_amount)
                                }
                                CardEffect::AfterWorkerSpaceImprovementAction { must_spend_stone, .. } => {
                                    // Improvement action with stone requirement
                                    if *must_spend_stone { horizon * 8 } else { horizon * 5 }
                                }
                                CardEffect::AfterWorkerSpaceBakeBread { .. } => {
                                    // Additional bake action; value depends on grain/improvements
                                    horizon * 6
                                }
                                // A095 釣り師: a granted "Major or Minor
                                // Improvement" action. It is worth an
                                // improvement the owner still has to pay for,
                                // so it is valued like the unconditional
                                // improvement action above (no stone
                                // requirement) rather than as a free gain.
                                CardEffect::AfterWorkerAccumulationAtMostGrantImprovementAction {
                                    ..
                                } => horizon * 5,
                                // A115 森林官: a granted one-field sow. The
                                // field's growth is worth a small conditional
                                // action grant, valued like the sibling
                                // granted-action estimate.
                                CardEffect::AfterWorkerSpaceSowOneField { .. } => horizon * 5,
                                CardEffect::AfterWorkerSpaceBuildRooms {
                                    reed_discount_per_room,
                                    ..
                                } => {
                                    // The extra room-building action is useful only when the
                                    // owner has room materials and an open site; value its reed
                                    // savings at a conditional, once-per-round estimate.
                                    card_good_value(Good::Reed)
                                        * i64::from(*reed_discount_per_room)
                                        * horizon
                                        / 2
                                }
                                // C083/C147 (main b876a46/f03d65b): animal gain variants from main.
                                CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast { good, amount, .. } => {
                                    // D065 麦ふるい: conditional on harvesting 2+ grain this
                                    // field phase; optimistic half-weight like the sibling
                                    // conditional arms.
                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::AfterWorkerGainAnimal { animal, amount, .. } => {
                                                                    card_animal_value(*animal) * i64::from(*amount) * horizon
                                                                }
                                                                // A002 移動耕作 / B068 マメ畑 / C017 新しい畑: a free field is
                                                                // worth roughly one field's scoring and crop potential.
                                                                CardEffect::OnPlayPlowField { fields, .. } => {
                                                                    card_good_value(Good::Food) * i64::from(*fields) * horizon / 2
                                                                }
                                // C006/C007 on-play effects: stone placement and choice gain
                                // are resolved at play time; heuristic assigns neutral value.
                                CardEffect::OnPlayChoiceGain { .. }
                                | CardEffect::OnPlayReturnStablesForGood { .. } => 0,
                                CardEffect::OnPlayRebuildPasturesWithFreeFences { .. }
                                | CardEffect::OnPlayAddGoodToSingleRemainingFields
                                | CardEffect::OnPlayPlowZigzagField
                                | CardEffect::OnPlayReturnWorkerFromSpace { .. }
                                | CardEffect::OnPlayDiscardGrainFieldForWood { .. }
                                | CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. } => 0,
                                CardEffect::OnPlayAddStoneToEmptyFields { .. }
                                | CardEffect::OnPlayPayAlternativeCost { .. }
                                | CardEffect::OnPlayGainWoodPerRoomPlusExtraIfRoomsExceedPeople
                                | CardEffect::OnPlayExchangeAnimal { .. }
                                | CardEffect::OnPlayGainWoodPerAccumulationSpace
                                | CardEffect::OnPlayBuyAnimalWithFood { .. }
                                | CardEffect::OnPlayExchangeUpTo { .. }
                                | CardEffect::OnPlaySowCrop { .. }
                                | CardEffect::OnPlayBarterBuildingResourcesForAnimals { .. } => 0,
                                // PostPlayPassLeft is a zone move with no valuation.
                                CardEffect::PostPlayPassLeft => 0,
                                CardEffect::AfterImprovementPlayedGain { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                // B049 天秤: the grant needs an occupation or improvement
                                // placement that rebalances the counts, so the same optimistic
                                // per-remaining-round estimate bounds it.
                                CardEffect::AfterPlacementGainIfImprovementsEqualOccupations {
                                    good,
                                    amount,
                                    ..
                                } => card_good_value(*good) * i64::from(*amount) * horizon,
                                // Chapter 1 round-start cards: complex conditional effects not evaluated by heuristic
                                CardEffect::StartRoundPlowFieldIfHouse { .. }
                                | CardEffect::StartRoundCopyUnusedRoundSpace { .. }
                                | CardEffect::StartRoundPlayOccupationIfLessonsUnderused { .. }
                                | CardEffect::StartRoundPlayCardIfStoneHouse { .. }
                                | CardEffect::StartRoundGainIfGoodsOnRoundSpaces { .. }
                                | CardEffect::StartRoundExchangeForFoodAndPoints { .. }
                                | CardEffect::StartRoundPlaceFoodOnNextRoundSpaces { .. } => 0,
                                CardEffect::HarvestFieldGainPointsIfFarmyardFull { .. } => 0,
                                // B114/A157/A049/C067: conditional round-start gains
                                // (B114 family+rooms, A157 Lessons occupants, A049
                                // accumulation grew, C067 non-harvest + pasture
                                // animals). Same optimistic per-remaining-round
                                // discount as the E111 conditional arm.
                                CardEffect::StartRoundGainIfFamilyAndRooms { good, amount, .. }
                                | CardEffect::StartRoundGainIfLessonsOccupants { good, amount, .. }
                                | CardEffect::StartRoundGainIfAccumulationGrew { good, amount, .. }
                                | CardEffect::StartRoundGainIfAccumulationAtLeast { good, amount, .. }
                                | CardEffect::StartRoundGainIfNoHarvestAndAnimals {
                                                                                                    good,
                                                                    amount,
                                                                    ..
                                                                } => card_good_value(*good) * i64::from(*amount) * horizon,
                                                                // A001/C002/E001: a free stable carries the same
                                                                                                // ongoing value as a built one (~2 wood saved +
                                                                                                // 2-animal capacity); E001's 3-stable "up to"
                                                                                                // counts each site.
                                                                                                CardEffect::OnPlayBuildStable { amount, .. } => {
                                                                                                    card_good_value(crate::model::Good::Wood)
                                                                                                        * i64::from(*amount)
                                                                                                        * 2
                                                                                                }
                                                                                                CardEffect::OnPlayRenovate { cost, .. } => match cost {
                                                                                                    crate::cards::RenovateCost::FreeBuildingResources => 18,
                                                                                                    crate::cards::RenovateCost::DiscountOneBuildingResource => 8,
                                                                                                    crate::cards::RenovateCost::Normal => 4,
                                                                                                },
                                                                                                // B-band ch01 remaining effects (B054/B117/B160)
                                                                                                // B054 肥料運搬車: one food per stable after each Sow;
                                                                                                // the heuristic cannot count sow actions, so value
                                                                                                // one gain per remaining round at a conditional
                                                                                                // half-weight like the sibling conditional arms.
                                                                                                CardEffect::AfterSowGainIfVegetableSown { gains } => {
                                    gains
                                        .iter()
                                        .map(|(good, amount)| {
                                            card_good_value(*good) * i64::from(*amount)
                                        })
                                        .sum::<i64>()
                                        * horizon
                                        / 2
                                }
                                CardEffect::AfterSowGainWithRoundAlternative {
                                    primary_good,
                                    primary_amount,
                                    ..
                                } => {
                                    card_good_value(*primary_good)
                                        * i64::from(*primary_amount)
                                        * horizon
                                        / 2
                                }
                                CardEffect::AfterSowGainPerStable { good, amount, .. } => {
                                                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                                                }
                                                                                                // E079: one stone per sow action at a conditional half-weight;
                                                                                                // E071: one extra crop token per pasture-adjacent sown field,
                                                                                                // valued like one conditional grain-equivalent gain.
                                                                                                CardEffect::AfterSowGainIfSownAtLeast { good, amount, .. } => {
                                                                                                    card_good_value(*good) * i64::from(*amount) * horizon / 2
                                                                                                }
                                                                                                CardEffect::AfterSowExtraCropOnPastureAdjacent { amount } => {
                                                                                                    i64::from(*amount) * horizon / 2
                                                                                                }
                                                                                                // B117 情報屋 / B160 飲み屋の亭主: conditional
                                                                                                // end-of-work-phase gains; value one grant per
                                                                                                // remaining round at the same conditional
                                                                                                // half-weight as the E111 conditional arm.
                                                                                                | CardEffect::AfterWorkPhaseGainIfResourceGreaterThan {
                                                                                                                                    gain,
                                                                                                                                    amount,
                                                                                                                                    ..
                                                                                                                                }
                                                                                                                                | CardEffect::EndOfWorkPhaseGainIfSpacesOccupied {
                                                                                                                                    good: gain,
                                                                                                                                    amount,
                                                                                                                                    ..
                                                                                                                                } => card_good_value(*gain) * i64::from(*amount) * horizon / 2,
                                CardEffect::EndOfWorkPhaseGainIfOwnerUsedSpaces { good, amount, .. } => card_good_value(*good) * i64::from(*amount) * horizon / 6,
                                CardEffect::ReturningHomeGainIf { good, amount, .. } => card_good_value(*good) * i64::from(*amount) * horizon / 6,
                                // B139 森林科学者: conditional return-home gain
                                // (board wood empty); value the larger printed
                                // tier per remaining round at the conditional
                                // half-weight like the B117/B160 arm above.
                                CardEffect::RoundEndGainIfBoardWoodEmpty { food_rounds_1_4, food_round_5_plus } => card_good_value(Good::Food) * i64::from((*food_rounds_1_4).max(*food_round_5_plus)) * horizon / 2,
                                // Round-space placement chapter
                                // (A019/A044/A047/B020/B045/D043): the scheduled
                                // goods arrive over the coming rounds, so each
                                // payload is valued at the per-remaining-round
                                // discount the sibling scheduled-food arm
                                // (`AfterWorkerScheduleFood`) uses. The field
                                // tiles are worth the same free field an
                                // `OnPlayPlowField` is worth, and the
                                // collection half of the pair grants nothing
                                // new (it is what pays the schedule).
                                CardEffect::OnPlayPlaceAlternatingPayloads {
                                    rounds,
                                    first,
                                    second,
                                } => {
                                    let payload_value = |payload: &RoundSpacePayload| match payload {
                                        RoundSpacePayload::Good { good, amount } => {
                                            card_good_value(*good) * i64::from(*amount)
                                        }
                                        RoundSpacePayload::Animal { animal, amount } => {
                                            card_animal_value(*animal) * i64::from(*amount)
                                        }
                                        _ => 0,
                                    };
                                    let first_count = u32::from(*rounds).div_ceil(2);
                                    let second_count = u32::from(*rounds) / 2;
                                    (payload_value(first) * i64::from(first_count)
                                        + payload_value(second) * i64::from(second_count))
                                        * horizon
                                        / 4
                                }
                                CardEffect::OnPlayPlaceOnRoundSpaces { payloads, .. }
                                | CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                                    payloads, ..
                                } => payloads
                                    .iter()
                                    .map(|payload| match payload {
                                        crate::model::RoundSpacePayload::Good { good, amount } => {
                                            card_good_value(*good) * i64::from(*amount) * horizon / 4
                                        }
                                        RoundSpacePayload::Animal { animal, amount } => {
                                            card_animal_value(*animal)
                                                * i64::from(*amount)
                                                * horizon
                                                / 4
                                        }
                                        crate::model::RoundSpacePayload::FieldTile => {
                                            card_good_value(Good::Food) * horizon / 2
                                        }
                                        // These are not unconditional grants;
                                        // their value depends on their future action.
                                        crate::model::RoundSpacePayload::Stable
                                        | crate::model::RoundSpacePayload::Room
                                        | crate::model::RoundSpacePayload::Marker => 0,
                                    })
                                    .sum(),
                                CardEffect::StartRoundCollectOwnRoundSpace => 0,
                                // A041 キッチンスライサー: 2 wood + 1 vegetable per
                                // fireplace -> hearth upgrade. The heuristic cannot
                                // count upgrades, so value one upgrade's bundle at
                                // the conditional half-weight the sibling
                                // conditional arms use.
                                CardEffect::AfterFireplaceUpgradeGain { wood, vegetable } => {
                                    (card_good_value(Good::Wood) * i64::from(*wood)
                                        + card_good_value(Good::Vegetable) * i64::from(*vegetable))
                                        * horizon
                                        / 2
                                }
                                CardEffect::AfterRenovationInRounds {
                                    rounds,
                                    goods,
                                    points,
                                    ..
                                } => {
                                    if rounds.rounds.iter().any(|&r| r >= round) {
                                        goods
                                            .iter()
                                            .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                            .sum::<i64>()
                                            + i64::from(*points) * 6
                                    } else {
                                        0
                                    }
                                }
                                CardEffect::OnPlayGainInRounds {
                                    rounds,
                                    goods,
                                    points,
                                } => {
                                    if rounds.matches(round) {
                                        goods
                                            .iter()
                                            .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                            .sum::<i64>()
                                            + i64::from(*points) * 6
                                    } else {
                                        0
                                    }
                                }
                                CardEffect::StartRoundGainInRounds {
                                    rounds,
                                    goods,
                                    points,
                                }
                                | CardEffect::AfterWorkerGainInRounds {
                                    rounds,
                                    goods,
                                    points,
                                    ..
                                } => {
                                    let remaining = rounds
                                        .rounds
                                        .iter()
                                        .filter(|&&r| r >= round)
                                        .count()
                                        as i64;
                                    let per_hit = goods
                                        .iter()
                                        .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                        .sum::<i64>()
                                        + i64::from(*points) * 6;
                                    per_hit * remaining
                                }
                                CardEffect::OnPlayPlaceOnCard { .. }
                                | CardEffect::AfterWorkerPlaceOnCard { .. }
                                | CardEffect::AfterWorkerGainFromCard { .. }
                                | CardEffect::AfterRenovationRestockCard { .. }
                                | CardEffect::CardEmptyTrigger { .. }
                                | CardEffect::CardThresholdTrigger { .. }
                                | CardEffect::EndGameScoreFromCard { .. }
                                | CardEffect::OnPlayOccupationGainAllFromCard { .. }
                                | CardEffect::StartRoundGainFromCard { .. }
                                | CardEffect::FeedingPhaseGainFromCard { .. }
                                | CardEffect::AfterHarvestPlaceOnCard { .. }
                                | CardEffect::OnPlayPlaceFieldTilesOnCard { .. }
                                | CardEffect::AfterWorkerPlowExtraFromCard { .. }
                                | CardEffect::OnPlayPlaceFencesOnCard { .. }
                                | CardEffect::BuildFenceFreeFromCard { .. }
                                | CardEffect::StartRoundCardChoice { .. }
                                | CardEffect::AfterCardPlayGainFromCard { .. }
                                | CardEffect::AfterMajorImprovementPlaceOnCard { .. }
                                | CardEffect::AfterAnyWorkerPlaceOnCard { .. }
                                | CardEffect::MajorImprovementFreeFromCard { .. }
                                | CardEffect::AfterRoomBuildPlaceOnCard { .. }
                                | CardEffect::BeforeCookingImprovementMoveFromCard { .. }
                                | CardEffect::AfterAnyImprovementPlaceOnCard { .. }
                                | CardEffect::FeedingPhaseGainPerCardCounter { .. }
                                | CardEffect::GrowFamilyNoRoom
                                | CardEffect::MoveAllCardCounterToSupply { .. }
                                | CardEffect::ExchangeCardCounterForBoarOnCard { .. }
                                | CardEffect::Anytime(_) => 0,
                                CardEffect::PlowField { amount, .. } => {
                                    card_good_value(Good::Food) * i64::from(*amount) * horizon / 2
                                }
                                CardEffect::BeforeHarvestDiscardFieldGrainForBoars { .. } => 0,
                                // D126 畑の耕作者: seven goods trickle in one per
                                // field harvest. The heuristic cannot count
                                // harvests, so value one building-resource good
                                // per remaining round at the conditional
                                // half-weight the sibling conditional arms use.
                                CardEffect::CardStackLoad { tokens } => {
                                    let per_good = tokens
                                        .iter()
                                        .filter_map(|token| match token {
                                            crate::card_stack::CardStackToken::Good(good) => {
                                                Some(card_good_value(*good))
                                            }
                                            _ => None,
                                        })
                                        .sum::<i64>()
                                        / tokens.len().max(1) as i64;
                                    per_good * horizon / 2
                                }
                                CardEffect::SpendResource { options, .. } => {
                                    let best_gain = options
                                        .iter()
                                        .map(|opt| {
                                            let goods_val: i64 = opt
                                                .gain_goods
                                                .iter()
                                                .map(|(g, a)| {
                                                    card_good_value(*g)
                                                        * i64::from(a.max_static_hint())
                                                })
                                                .sum();
                                            let animal_val = opt
                                                .gain_animal
                                                .map(|(a, n)| card_animal_value(a) * i64::from(n))
                                                .unwrap_or(0);
                                            let pts_val = i64::from(opt.gain_points) * 4;
                                            goods_val + animal_val + pts_val
                                        })
                                        .max()
                                        .unwrap_or(0);
                                    best_gain * horizon / 3
                                }
                                CardEffect::HarvestStartBasketCarrierPurchase { .. } => 0,
                                CardEffect::AfterImprovementGain { good, amount, .. } => {
                                    card_good_value(*good) * i64::from(*amount) * horizon
                                }
                                CardEffect::AfterImprovementChooseGain { options } => options
                                    .iter()
                                    .map(|(good, amount)| {
                                        card_good_value(*good) * i64::from(*amount)
                                    })
                                    .max()
                                    .unwrap_or(0)
                                    * horizon,
                                CardEffect::AfterFenceBuildStable { amount, wood_cost } => {
                                    let net = card_good_value(Good::Wood)
                                        * (2i64 - i64::from(*wood_cost)).max(0);
                                    net * i64::from(*amount) * horizon / 4
                                }
                                CardEffect::AfterFenceBuildExchange {
                                    wood_amount,
                                    fence_amount,
                                    food_amount,
                                    points,
                                } => {
                                    let gain = card_good_value(Good::Food)
                                        * i64::from(*food_amount)
                                        + i64::from(*points) * 6;
                                    let cost = card_good_value(Good::Wood)
                                        * i64::from(*wood_amount)
                                        + i64::from(*fence_amount) * 10;
                                    (gain - cost).max(0) * horizon / 4
                                }
                                CardEffect::AfterFencePlaceSheepOnLargePasture {
                                    amount,
                                    ..
                                } => card_animal_value(crate::model::Animal::Sheep) * i64::from(*amount),
                                CardEffect::AfterFenceNewPastureGain { good, amount } => {
                                    card_good_value(*good) * i64::from(*amount)
                                }
                                CardEffect::AfterStableBuiltGainFood { amount, .. } => {
                                    card_good_value(Good::Food) * i64::from(*amount) * 2
                                }
                                // A043 堆肥: food placed on future round
                                // spaces, gated on building a stable on the
                                // owner's own turn; value the covered rounds
                                // at the same conditional discount as the
                                // other stable-build effects.
                                CardEffect::AfterStableBuildPlaceFoodOnRoundSpaces {
                                    amount,
                                    rounds,
                                } => {
                                    card_good_value(Good::Food)
                                        * i64::from(*amount)
                                        * i64::from(*rounds)
                                        / 2
                                }
                                CardEffect::AfterTurnMultipleStablesGainAnimal {
                                    animal,
                                    amount,
                                    ..
                                } => card_animal_value(*animal) * i64::from(*amount),
                                CardEffect::AfterStableOrdinalGain { .. } => 6,
                                CardEffect::OtherPlayerReactionCard { .. } => 10,
                                CardEffect::OtherPlayerInterruptCard { .. } => 10,
                                CardEffect::OnPlayGainByMajorImprovementsThresholds {
                                    good,
                                    tiers,
                                } => {
                                    let max_amt =
                                        tiers.iter().map(|(_, a)| *a).max().unwrap_or(0);
                                    card_good_value(*good) * i64::from(max_amt) / 2
                                }
                                CardEffect::HardCluster2Card { .. } => 12,
                                CardEffect::OnPlayGainPerRemainingRound {
                                    good,
                                    amount,
                                    bonus_points,
                                } => {
                                    let remaining = i64::from(14u8.saturating_sub(round));
                                    remaining
                                        * (card_good_value(*good) * i64::from(*amount)
                                            + i64::from(*bonus_points) * 6)
                                }
                                CardEffect::AfterOccupationPlayOrderReward { rewards } => {
                                    let played_occ = crate::cards::occupation_count(set, player);
                                    let upcoming = rewards.get(played_occ..).unwrap_or(&[]);
                                    let total: i64 = upcoming
                                        .iter()
                                        .take(3)
                                        .map(|reward| match reward {
                                            crate::cards::OccupationOrderReward::Gain {
                                                good,
                                                amount,
                                            } => card_good_value(*good) * i64::from(*amount),
                                            crate::cards::OccupationOrderReward::PlowField {
                                                amount,
                                            } => card_good_value(Good::Food) * i64::from(*amount) * 2,
                                        })
                                        .sum();
                                    total * horizon.min(6) / 6
                                }
                                CardEffect::OnPlayGainBySpace {
                                    good, other_amount, ..
                                } => card_good_value(*good) * i64::from(*other_amount),
                                CardEffect::OnPlayPlowUpTo { maximum, .. } =>
                                    policy_card_field_sites(player, *maximum).len() as i64 * 9,
                                CardEffect::HarvestStartBuyAnimalPerPasture { .. } => 2,
                                CardEffect::AfterWorkerBuildRoomAndStableGainAnimalByHouse {
                                    ..
                                } => 2,
                                // E140 荷馬車の運転手: one round of food tied to
                                // how many building resources the owner takes, which
                                // this heuristic cannot read; valued like a small
                                // one-shot gain.
                                CardEffect::AfterWorkerGainPerBuildingResourceTaken { .. } => 4,
                                // No guaranteed gain: the owner needs standing crops and pays once.
                                CardEffect::HarvestFieldOptionalAddCrop { .. }
                                | CardEffect::HarvestFieldBonusExchange { .. } => 0,
                                CardEffect::OnPlayChooseAnimalDoubleIfRoundAtMost { max_round } => {
                                    on_play_animal_double_priority(player, round, *max_round)
                                }
                                CardEffect::SkipNextHarvest
                                | CardEffect::ReplantLastCropAfterHarvest
                                | CardEffect::StableFertilizerExtraHarvest
                                | CardEffect::SowYieldDelta { .. }
                                | CardEffect::HarvestFinalBonusExchange { .. } => 0,
                                CardEffect::OnPlayGainIfOnlyOwnerWithRooms { gains, .. } => {
                                    gains
                                        .iter()
                                        .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                        .sum::<i64>()
                                        / 2
                                }
                                // E139: the policy chooses round 14, so the
                                // food amount is the remaining-round count.
                                CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
                                    card_good_value(Good::Food)
                                        * i64::from(14u8.saturating_sub(round))
                                }
                                CardEffect::AfterWorkerOptionalMultiExchange {
                                    give,
                                    give_amount,
                                    gains,
                                    ..
                                } => {
                                    let gain_val: i64 = gains
                                        .iter()
                                        .map(|(g, a)| card_good_value(*g) * i64::from(*a))
                                        .sum();
                                    let cost_val = card_good_value(*give) * i64::from(*give_amount);
                                    (gain_val - cost_val).max(0) * horizon.min(4) / 4
                                }
                                CardEffect::AfterWorkerOptionalPayForFoodPerPersonAndGood {
                                    ..
                                } => 3,
                                CardEffect::AfterOccupationPlayOptionalPayForFoodPerOccupation {
                                    ..
                                } => 2,
                                CardEffect::EndScoringGainVegetablesByCardSets => {
                                    card_good_value(crate::model::Good::Vegetable)
                                }
                            };
    }
    Some(value)
}

/// E138 heuristic: value of the best species choice — animals that would
/// actually be placed (discards excluded) times the per-head card value.
/// Zero after `max_round` (playing then grants nothing) or with no animals.
fn on_play_animal_double_priority(player: &crate::model::Player, round: u8, max_round: u8) -> i64 {
    if round > max_round {
        return 0;
    }
    [
        crate::model::Animal::Sheep,
        crate::model::Animal::Boar,
        crate::model::Animal::Cattle,
    ]
    .iter()
    .map(|animal| {
        let kept = player.animal_count(*animal);
        if kept == 0 {
            return 0;
        }
        let plan = crate::card_events::auto_animal_plan(player, *animal, kept);
        i64::from(kept.saturating_sub(plan.discard)) * card_animal_value(*animal)
    })
    .max()
    .unwrap_or(0)
}

fn preferred_card(
    obs: &Observation,
    space: Space,
    kind: crate::cards::CardKind,
    fee: u32,
    after_family_growth: bool,
) -> Option<(String, i64)> {
    let payer = crate::engine::placement_payer(
        &obs.card_definitions,
        obs.public.players.get(obs.player_id)?,
        &obs.public,
        Some(space),
    );
    let player = payer.as_ref();
    let play_context = crate::cards::CardPlayContext::for_seat(&obs.public, obs.player_id);
    let set = crate::cards::CardSet {
        definitions: obs.card_definitions.clone(),
    };
    obs.hand
        .iter()
        .filter_map(|id| {
            let card = set.definition(id)?;
            let mut grown;
            let player = if after_family_growth
                && card
                    .effects
                    .iter()
                    .any(|e| matches!(e, crate::cards::CardEffect::PlayCostPerFamilyMember { .. }))
            {
                grown = player.clone();
                grown.family = grown.family.checked_add(1)?;
                &grown
            } else {
                player
            };
            if card.kind != kind
                || !crate::cards::can_play_in_context(&set, card, player, play_context, fee)
            {
                return None;
            }
            Some((id, card_priority(&set, card, player, fee, play_context)?))
        })
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(id, priority)| (id.clone(), priority))
}

/// Deterministic major-improvement buy on MeetingPlace via played
/// `AllowMajorViaMinor` / `AllowMajorViaMinorScoped` passives, reusing the
/// same ranking as `improvement_choice` and consulting resolved prices
/// (overrides + scoped/global discounts).
fn major_via_minor_buy(obs: &Observation, p: &Player) -> Option<Action> {
    let market = &obs.public.improvement_market;
    let improvement = market
        .iter()
        .copied()
        .filter(|&i| {
            crate::cards::major_via_minor_allowed_for_defs(
                &obs.card_definitions,
                &p.played_cards,
                i,
            ) && crate::engine::affordable_with_cards(&obs.card_definitions, p, i, true)
        })
        .max_by_key(|&i| improvement_buy_value(i))?;
    Some(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement,
            instant_bake: 0,
        },
    })
}

fn improvement_buy_value(i: Improvement) -> i32 {
    match i {
        Improvement::Hearth4 | Improvement::Hearth5 => 50,
        Improvement::Fireplace2 | Improvement::Fireplace3 => 45,
        Improvement::Well => 40,
        Improvement::ClayOven | Improvement::StoneOven => 35,
        _ => 20,
    }
}

impl DetailPolicy for CardChoiceDetails {
    fn produce(&self, obs: &Observation, space: Space) -> Option<Action> {
        use crate::cards::CardKind;
        match space {
            Space::Lessons | Space::ExtraLessons => {
                let p = obs.public.players.get(obs.player_id)?;
                let played = p
                    .played_cards
                    .iter()
                    .filter(|id| {
                        obs.card_definitions
                            .iter()
                            .any(|card| card.id == **id && card.kind == CardKind::Occupation)
                    })
                    .count();
                let fee = if space == Space::Lessons {
                    u32::from(played > 0)
                } else if obs.public.players.len() == 3 || played >= 2 {
                    2
                } else {
                    1
                };
                let (card_id, _) = preferred_card(obs, space, CardKind::Occupation, fee, false)?;
                return Some(Action {
                    space,
                    detail: card_play_detail(obs, space, card_id, true, fee)?,
                });
            }
            Space::MeetingPlace => {
                // D026 / E024 passive: a played AllowMajorViaMinor card lets the
                // owner build a major improvement with this Minor Improvement
                // space.
                if let Some(action) = major_via_minor_buy(obs, &obs.public.players[obs.player_id]) {
                    return Some(action);
                }
                if let Some((card_id, priority)) =
                    preferred_card(obs, space, CardKind::MinorImprovement, 0, false)
                {
                    if priority >= 12 {
                        return Some(Action {
                            space,
                            detail: card_play_detail(obs, space, card_id, false, 0)?,
                        });
                    }
                }
            }
            Space::MajorImprovement => {
                if let Some((card_id, priority)) =
                    preferred_card(obs, space, CardKind::MinorImprovement, 0, false)
                {
                    if priority >= 12 {
                        return Some(Action {
                            space,
                            detail: card_play_detail(obs, space, card_id, false, 0)?,
                        });
                    }
                }
            }
            Space::FamilyGrowthWithRoom | Space::ModestFamilyGrowth => {
                if let Some((card_id, priority)) =
                    preferred_card(obs, space, CardKind::MinorImprovement, 0, true)
                {
                    if priority >= 12 {
                        let detail = match card_play_detail(obs, space, card_id.clone(), false, 0) {
                            Some(chosen @ Detail::PlayMinorWithPlow { .. }) => chosen,
                            Some(Detail::PlayMinorChoice { card_id, option })
                                if matches!(card_id.as_str(), "A064" | "C044") =>
                            {
                                Detail::PlayMinorChoice { card_id, option }
                            }
                            Some(Detail::PlayMinor { .. }) => Detail::GrowWithMinor { card_id },
                            _ => Detail::None,
                        };
                        return Some(Action { space, detail });
                    }
                }
            }
            _ => {}
        }
        SimpleDetails.produce(obs, space)
    }
}

pub fn play_to_end(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
) -> Result<(), String> {
    play_to_end_with_harvest_policy(game, space_policy, detail_policy, &SimpleHarvestDetails)
}
pub fn play_to_end_with_harvest_policy(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    harvest_policy: &dyn HarvestDetailPolicy,
) -> Result<(), String> {
    play_to_end_observed(game, space_policy, detail_policy, harvest_policy, |_, _| {})
}

/// Same loop as `play_to_end_with_harvest_policy`, but reports the wall-clock
/// duration of each *complete* decision (action-space selection plus detail
/// generation) to `on_decision` as `(acting_player, nanoseconds)`. The observer
/// never changes game state, choices, or RNG streams, so action-only replay
/// stays identical to the unobserved path.
pub fn play_to_end_observed(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    harvest_policy: &dyn HarvestDetailPolicy,
    mut on_decision: impl FnMut(usize, u64),
) -> Result<(), String> {
    play_to_end_with_budget(
        game,
        space_policy,
        detail_policy,
        harvest_policy,
        None,
        |outcome| on_decision(outcome.player, outcome.elapsed_ns),
    )
}

/// The guaranteed-legal automatic detail generation used as a fallback.
///
/// `SimpleDetails` returns one legal action for every available space, so a
/// decision never ends without a legal action even when the configured detail
/// policy declines or the budget is already spent.
pub fn fallback_detail(obs: &Observation, space: Space) -> Option<Action> {
    SimpleDetails.produce(obs, space)
}

/// Which seats a whole-decision budget applies to (#167 A review P1).
///
/// A wall-clock budget makes a decision machine-dependent, so applying it to a
/// seat that is not being measured silently changes the opponent's behaviour and
/// can even change a replay. Only the seat under evaluation may be budgeted;
/// every other seat keeps the clock-free, reproducible path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BudgetScope {
    /// No seat is budgeted (equivalent to no budget at all).
    NoSeats,
    /// Every seat is budgeted. Only for a game where the whole game, not one
    /// seat, is the thing being timed; never for a paired comparison.
    AllSeats,
    /// Only this seat is budgeted; all other seats keep their historical
    /// behaviour and determinism.
    FocusSeat(usize),
}

/// A resolved budget plus the seats it may apply to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetedDecisions {
    pub spec: DecisionBudgetSpec,
    pub scope: BudgetScope,
}

impl BudgetedDecisions {
    /// The evaluation shape: only the focus seat is time-budgeted.
    pub fn focus_only(spec: DecisionBudgetSpec, seat: usize) -> Self {
        Self {
            spec,
            scope: BudgetScope::FocusSeat(seat),
        }
    }

    pub fn all_seats(spec: DecisionBudgetSpec) -> Self {
        Self {
            spec,
            scope: BudgetScope::AllSeats,
        }
    }

    pub fn applies_to(&self, seat: usize) -> bool {
        match self.scope {
            BudgetScope::NoSeats => false,
            BudgetScope::AllSeats => true,
            BudgetScope::FocusSeat(focus) => focus == seat,
        }
    }
}

/// Play a game to the end under a **whole-decision** wall-clock budget (#167 A).
///
/// Unlike [`play_to_end_observed`], this bounds selection *and* detail
/// generation with one budget: the search receives
/// [`crate::decision_budget::DecisionBudget::search_deadline`] (the decision
/// deadline minus the detail reserve), and details receive the decision
/// deadline. When the budget is
/// already spent by the time details would start, or the detail policy declines,
/// the decision falls back to [`fallback_detail`] instead of failing the game.
///
/// The budget applies **only to the seats in `budget.scope`** (#167 A review
/// P1). Every other seat takes the pre-#167 path exactly: no clock, no fallback
/// substitution, and the same reproducible choices for a fixed RNG seed. A
/// paired comparison must therefore use [`BudgetedDecisions::focus_only`], never
/// [`BudgetedDecisions::all_seats`].
///
/// `decision_budget = None` keeps the historical behaviour for every seat.
/// `simulation-capped` evaluation must use `None` so replays stay identical.
///
/// Every decision is reported to `on_decision`, including the fallback flags and
/// the measured overshoot (budgeted seats only). The overshoot is a measurement:
/// a running function cannot be preempted, so no real-time guarantee is made.
pub fn play_to_end_with_budget(
    game: &mut Game,
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    harvest_policy: &dyn HarvestDetailPolicy,
    decision_budget: Option<BudgetedDecisions>,
    mut on_decision: impl FnMut(DecisionOutcome),
) -> Result<(), String> {
    for _ in 0..320 {
        if game.public.finished {
            return Ok(());
        }
        let acting = game.public.active_player;
        let obs = game.observation(acting)?;
        let legal = game.legal_spaces();
        if legal.is_empty() {
            return Err(format!(
                "no legal move in round {} for player {}",
                game.public.round, acting
            ));
        }
        // Deterministic per-decision RNG: the policy never advances the rule engine RNG.
        // This preserves action-only replay, and reveals neither hidden deck nor round RNG.
        let decision_index = game.log.events.len() as u64;
        let mut choice_rng = ChaCha8Rng::seed_from_u64(
            game.log.action_seed ^ decision_index.wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        // Only the seats in scope get a clock (#167 A review P1). Everyone else
        // takes the pre-#167 path, so an opponent's choices cannot drift with the
        // wall clock and a replay cannot change because a budget was configured.
        let seat_budget = decision_budget.filter(|budget| budget.applies_to(acting));
        let (action, outcome) = resolve_decision(
            &obs,
            &legal,
            space_policy,
            detail_policy,
            &mut choice_rng,
            seat_budget.map(|budget| budget.spec),
        )?;
        on_decision(outcome);
        let chosen = action.space;
        apply_policy_action(game, action, harvest_policy)
            .map_err(|e| format!("policy action {:?} failed: {}", chosen, e))?;
    }
    if game.public.finished {
        Ok(())
    } else {
        Err("move limit exceeded".into())
    }
}

/// C126 is a voluntary exchange, not permission to guess a human's answer.
/// The simulation policy takes the printed effects in order, retaining the
/// wood and clay and declining the optional stone. Use the same transactions
/// as a player so the log contains every choice and can be replayed.
pub(crate) fn apply_policy_action(
    game: &mut Game,
    action: Action,
    harvest_policy: &dyn HarvestDetailPolicy,
) -> Result<(), String> {
    use crate::pending::{PendingKind, PendingResolution, Transition};
    let actor = game.public.active_player;
    if action.space != Space::DayLaborer
        || !game.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "C126")
    {
        if !game.public.players[actor]
            .played_cards
            .iter()
            .any(|id| id == "E122")
        {
            return game.apply_with_harvest_policy(action, harvest_policy);
        }
        let mut first = game.clone();
        let original_error = match first.apply_with_harvest_policy(action.clone(), harvest_policy) {
            Ok(()) => {
                *game = first;
                return Ok(());
            }
            Err(error) => error,
        };
        // The strict path can commit one of its existing defaults and still
        // fail at a later pause. Retry from the original, not the trial.
        // Harvest resume uses the built-in details. Do not substitute these
        // for the caller's own feeding and breeding policy.
        if game.will_harvest_after_work() && !harvest_policy.permits_default_resume_harvest() {
            return Err(original_error);
        }
        let mut next = game.clone();
        let answer = match next.apply_with_plans(action, None, None, harvest_policy) {
            Ok(Transition::Paused(decision)) if decision.player == actor => {
                let PendingKind::ChooseGain {
                    source_card,
                    options,
                } = &decision.kind
                else {
                    return Err(original_error);
                };
                if source_card != "E122" {
                    return Err(original_error);
                }
                let supply = &next.public.players[actor].supply;
                options
                    .iter()
                    .filter(|choice| matches!(choice.good, Good::Wood | Good::Clay))
                    .min_by_key(|choice| (supply.get(choice.good), choice.good != Good::Wood))
                    .cloned()
            }
            _ => return Err(original_error),
        };
        let Some(chosen) = answer else {
            return Err(original_error);
        };
        return match next.resolve_pending_and_resume(PendingResolution::ChooseGain { chosen }) {
            Ok(Transition::Completed) => {
                *game = next;
                Ok(())
            }
            Ok(Transition::Paused(_)) => Err(original_error),
            Err(error) => Err(error),
        };
    }

    // Commit only if the entire action can be resolved without another
    // player's input. Interactive and strict one-shot APIs remain unchanged.
    let mut next = game.clone();
    let mut step = next.apply_with_plans(action, None, None, harvest_policy)?;
    for _ in 0..DEFAULT_EVENT_BUDGET {
        let Transition::Paused(ref decision) = step else {
            *game = next;
            return Ok(());
        };
        let answer = match &decision.kind {
            PendingKind::ChooseTriggerOrder { triggers, .. }
                if decision.player == actor && triggers.iter().any(|(id, _, _)| id == "C126") =>
            {
                PendingResolution::ChooseTriggerOrder {
                    chosen_order: (0..triggers.len()).collect(),
                }
            }
            PendingKind::Custom {
                source_card,
                payload,
            } if decision.player == actor
                && source_card == "C126"
                && payload["type"] == "after_worker_optional"
                && payload["action"] == "optional_exchange" =>
            {
                PendingResolution::Custom {
                    payload: serde_json::json!({ "confirmed": false }),
                }
            }
            _ => decision
                .headless_default_resolution()
                .ok_or("policy action needs a player decision")?,
        };
        step = next.resolve_pending_and_resume(answer)?;
    }
    Err("policy action did not converge".into())
}

/// Resolve exactly one decision under an optional whole-decision budget.
///
/// This is the single implementation of "select a space, then generate its
/// details, inside one wall-clock window". The play loop and the profiling
/// binary both call it, so a measurement can never come from a different code
/// path than the one that runs games.
///
/// Without a budget the historical contract is preserved: a refusing policy is
/// an error, and nothing is measured or substituted. With `Some(spec)` the
/// returned action is always legal even when the search or the detail policy
/// gives up.
pub fn resolve_decision(
    obs: &Observation,
    legal: &[Space],
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    rng: &mut ChaCha8Rng,
    decision_budget: Option<DecisionBudgetSpec>,
) -> Result<(Action, DecisionOutcome), String> {
    resolve_decision_with_clock(
        obs,
        legal,
        space_policy,
        detail_policy,
        rng,
        decision_budget.map(|spec| spec.resolve()),
    )
}

/// Use an already-started budget, including a caller's observation and
/// candidate preparation in the same clock. Clock-free callers are unchanged.
pub(crate) fn resolve_decision_with_clock(
    obs: &Observation,
    legal: &[Space],
    space_policy: &dyn SpacePolicy,
    detail_policy: &dyn DetailPolicy,
    rng: &mut ChaCha8Rng,
    budget: Option<DecisionBudget>,
) -> Result<(Action, DecisionOutcome), String> {
    let decision_start = Instant::now();
    // A manual D066 bake is a real action, but its optional exchange is not
    // a guaranteed source of grain for the automatic detail policy.
    let filtered;
    let legal = if legal.contains(&Space::GrainUtilization)
        && fallback_detail(obs, Space::GrainUtilization).is_none()
    {
        filtered = legal
            .iter()
            .copied()
            .filter(|space| *space != Space::GrainUtilization)
            .collect::<Vec<_>>();
        filtered.as_slice()
    } else {
        legal
    };
    if legal.is_empty() {
        return Err("no legal move".into());
    }
    let acting = obs.player_id;
    let selected = space_policy.select_with_deadline(
        obs,
        legal,
        rng,
        budget.map(|budget| budget.search_deadline()),
    );
    let selection_fallback = selected.is_none();
    let chosen = match selected {
        Some(space) => space,
        // Without a budget the historical contract stands: a policy that
        // refuses is an error, not something to paper over. With a budget the
        // decision must still end in a legal action, and `legal` is non-empty,
        // so the first legal space is the documented last resort (search
        // policies already return their own evaluated fallback before returning
        // `None`).
        None if budget.is_some() => legal[0],
        None => return Err("policy refused selection".into()),
    };
    let budget_exhausted_before_details = budget.map(|b| b.is_expired()).unwrap_or(false);
    let detail_start = Instant::now();
    let produced = if budget_exhausted_before_details {
        // The search used the whole budget: hand the decision to the cheap,
        // guaranteed-legal detail generator instead of letting a slow detail
        // policy run past the ceiling.
        None
    } else {
        detail_policy.produce_with_deadline(obs, chosen, budget.map(|budget| budget.deadline()))
    };
    let detail_fallback = produced.is_none();
    let detail_declined = detail_fallback && !budget_exhausted_before_details;
    let action = match produced {
        Some(action) => action,
        None if budget.is_some() => fallback_detail(obs, chosen)
            .ok_or_else(|| format!("no legal detail for {:?} for player {}", chosen, acting))?,
        None => return Err("detail policy declined".into()),
    };
    let detail_ns = detail_start.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
    let elapsed_ns = budget
        .map(|clock| clock.elapsed())
        .unwrap_or_else(|| decision_start.elapsed())
        .as_nanos()
        .min(u128::from(u64::MAX)) as u64;
    let budget_ms = budget.map(|budget| budget.limit_ms()).unwrap_or(0);
    let overshoot_ns = budget
        .map(|budget| {
            u64::try_from(budget.elapsed().saturating_sub(budget.limit()).as_nanos())
                .unwrap_or(u64::MAX)
        })
        .unwrap_or(0);
    Ok((
        action,
        DecisionOutcome {
            player: acting,
            budget_ms,
            elapsed_ns,
            overshoot_ns,
            detail_ns,
            selection_fallback,
            detail_fallback,
            detail_declined,
            budget_exhausted_before_details,
        },
    ))
}

#[cfg(test)]
mod card_choice_tests {
    use super::*;
    use crate::cards::{CardDefinition, CardEffect, CardKind};

    #[test]
    fn e122_cpu_records_its_own_gain_without_removing_the_human_choice() {
        use crate::model::Config;
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let set = crate::cards::card_set_for_game(2, true);
        let mut hands = vec![Vec::new(); 2];
        for (kind, chosen) in [
            (CardKind::Occupation, "E122"),
            (CardKind::MinorImprovement, "A016"),
        ] {
            let mut ids: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            let first = ids.iter().position(|id| id == chosen).unwrap();
            ids.swap(0, first);
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend_from_slice(&ids[seat * 7..(seat + 1) * 7]);
            }
        }
        let mut original = (0..100)
            .find_map(|seed| {
                let g = Game::with_cards_and_hands_with_start_player(
                    Config {
                        players: 2,
                        seed,
                        ..Config::default()
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap();
                g.public
                    .revealed
                    .contains(&crate::model::RoundCard::MajorImprovement)
                    .then_some(g)
            })
            .expect("seed revealing Major Improvement in R1");
        original
            .apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "E122".into(),
                },
            })
            .unwrap();
        original
            .apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A016".into(),
            },
        };
        let saved = original.save_json().unwrap();
        assert!(original.apply(action.clone()).is_err());
        assert_eq!(original.save_json().unwrap(), saved);

        let mut human = original.clone();
        let Transition::Paused(offer) = human.apply_with_decisions(action.clone()).unwrap() else {
            panic!("interactive E122 must pause")
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &offer.kind
        else {
            panic!("expected the printed gain choice")
        };
        assert_eq!(source_card, "E122");
        assert_eq!(options.len(), 2);
        let wood = options
            .iter()
            .find(|option| option.good == Good::Wood)
            .unwrap()
            .clone();
        let clay = options
            .iter()
            .find(|option| option.good == Good::Clay)
            .unwrap()
            .clone();
        let mut manual_clay = human.clone();
        manual_clay
            .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen: clay })
            .unwrap();
        assert_eq!(manual_clay.public.players[0].supply.clay, 2);

        human
            .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen: wood })
            .unwrap();
        apply_policy_action(&mut original, action, &crate::harvest::SimpleHarvestDetails).unwrap();
        let ai = original.save_json().unwrap();
        assert_eq!(human.save_json().unwrap(), ai);
        assert_eq!(Game::load_json(&ai).unwrap().save_json().unwrap(), ai);

        // From the same legal setup, let the other player take the start
        // marker in R3. The fixture E122 owner then works last in R4.
        let mut last = Game::load_json(&saved).unwrap();
        for space in [
            Space::GrainSeeds,
            Space::DayLaborer,
            Space::DayLaborer,
            Space::Fishing,
            Space::ClayPit,
            Space::ReedBank,
            Space::DayLaborer,
            Space::MeetingPlace,
            Space::ClayPit,
            Space::Fishing,
            Space::Fishing,
            Space::DayLaborer,
            Space::ReedBank,
        ] {
            last.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        let action = Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A016".into(),
            },
        };
        assert_eq!((last.public.round, last.public.active_player), (4, 0));
        assert!(last.will_harvest_after_work());
        let mut interactive = last.clone();
        let Transition::Paused(offer) = interactive.apply_with_decisions(action.clone()).unwrap()
        else {
            panic!("E122 still pauses on the final worker")
        };
        assert!(
            matches!(&offer.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122")
        );
        let saved = last.save_json().unwrap();
        struct CustomHarvest;
        impl HarvestDetailPolicy for CustomHarvest {
            fn plan_feeding(&self, _: &Observation) -> crate::harvest::FeedingPlan {
                panic!("an unsupported continuation must not invoke the custom policy")
            }
        }
        assert!(apply_policy_action(&mut last, action.clone(), &CustomHarvest).is_err());
        assert_eq!(last.save_json().unwrap(), saved);

        let PendingKind::ChooseGain { options, .. } = &offer.kind else {
            unreachable!();
        };
        let supply = &interactive.public.players[0].supply;
        let chosen = options
            .iter()
            .min_by_key(|choice| (supply.get(choice.good), choice.good != Good::Wood))
            .unwrap()
            .clone();
        assert!(matches!(
            interactive
                .resolve_pending_and_resume(PendingResolution::ChooseGain { chosen })
                .unwrap(),
            Transition::Completed
        ));
        apply_policy_action(&mut last, action, &crate::harvest::SimpleHarvestDetails).unwrap();
        assert_eq!(last.public.round, 5);
        let cpu_save = last.save_json().unwrap();
        assert_eq!(interactive.save_json().unwrap(), cpu_save);
        assert_eq!(
            Game::load_json(&cpu_save).unwrap().save_json().unwrap(),
            cpu_save
        );
    }

    #[test]
    fn card_choice_uses_best_affordable_known_card_not_first() {
        let game = crate::model::Game::new(crate::model::Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        for (id, food) in [("weak", 1), ("strong", 3)] {
            obs.card_definitions.push(CardDefinition {
                use_limit: None,
                id: id.into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: food,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            obs.hand.push(id.into());
        }
        let action = CardChoiceDetails.produce(&obs, Space::Lessons).unwrap();
        assert_eq!(
            action.detail,
            Detail::PlayOccupation {
                card_id: "strong".into()
            }
        );
        assert_eq!(
            SimpleDetails.produce(&obs, Space::Lessons).unwrap().detail,
            Detail::PlayOccupation {
                card_id: "weak".into()
            }
        );
    }

    #[test]
    fn card_choice_does_not_count_unmet_conditional_gains() {
        use crate::cards::{CardDefinition, CardEffect, CardKind};
        let game = crate::model::Game::new(crate::model::Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        obs.card_definitions = vec![
            CardDefinition {
                use_limit: None,
                id: "bait".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGainPerStored {
                    stored: Good::Wood,
                    divisor: 2,
                    good: Good::Food,
                    amount: 5,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "house_bait".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGainIfHouse {
                    house: House::Stone,
                    rooms: 2,
                    good: Good::Food,
                    amount: 5,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "sure_food".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ];
        obs.hand = vec!["bait".into(), "house_bait".into(), "sure_food".into()];
        let action = CardChoiceDetails.produce(&obs, Space::Lessons).unwrap();
        assert_eq!(
            action.detail,
            Detail::PlayOccupation {
                card_id: "sure_food".into()
            }
        );
    }

    #[test]
    fn no_hand_means_no_occupation_and_meeting_place_fallback() {
        let game = Game::new(Config::default());
        let obs = game.observation(game.public.active_player).unwrap();
        assert!(CardChoiceDetails.produce(&obs, Space::Lessons).is_none());
        assert_eq!(
            CardChoiceDetails
                .produce(&obs, Space::MeetingPlace)
                .unwrap()
                .detail,
            Detail::None
        );
    }

    #[test]
    fn round_space_detail_uses_the_same_discounted_cost_as_card_play() {
        use crate::cards::{
            CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
        };
        use crate::model::{RoundSpaceAction, RoundSpacePayload};
        let game = Game::new(Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        obs.public.players[obs.player_id].supply.wood = 0;
        obs.public.players[obs.player_id].improvement_wood_discount = 1;
        let mut card = CardDefinition {
            id: "discount-fixture".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![],
        };
        obs.card_definitions.push(card.clone());
        assert!(matches!(
            card_play_detail(&obs, Space::MeetingPlace, card.id.clone(), false, 0),
            Some(Detail::PlayMinor { .. })
        ));
        card.effects.push(CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::ChooseOffsets {
                offsets: vec![3],
                min: 1,
                max: 1,
            },
            payloads: vec![RoundSpacePayload::Stable],
            action: Some(RoundSpaceAction::BuildStable),
            from_supply: true,
        });
        obs.card_definitions[0] = card.clone();
        assert!(
            matches!(card_play_detail(&obs, Space::MeetingPlace, card.id, false, 0), Some(Detail::PlayMinorWithRoundSpaces { rounds, .. }) if rounds == [4])
        );
    }

    #[test]
    fn simple_details_can_choose_existing_pasture_if_no_open_stable_site() {
        let game = Game::new(Config::default());
        let mut obs = game.observation(game.public.active_player).unwrap();
        let p = &mut obs.public.players[obs.player_id];
        p.supply.wood = 2;
        for cell in &mut p.farm {
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
        }
        // This observation isolates policy target selection. The rule engine
        // validates real farm topology independently on action application.
        p.farm[14].tile = Tile::Pasture { id: 0 };
        let decision = SimpleDetails.produce(&obs, Space::FarmExpansion).unwrap();
        assert_eq!(
            decision.detail,
            Detail::Build {
                rooms: vec![],
                stables: vec![14],
            }
        );
    }

    #[test]
    fn simple_details_uses_c056_clay_for_an_affordable_stable() {
        let set = crate::cards::card_set_for_game(2, true);
        let mut game = Game::with_cards(Config::default(), set).unwrap();
        let seat = game.public.active_player;
        let player = &mut game.public.players[seat];
        player.played_cards.push("C056".into());
        player.supply.wood = 1;
        player.supply.clay = 1;
        assert!(game.legal_spaces().contains(&Space::FarmExpansion));
        let observation = game.observation(seat).unwrap();
        let decision = SimpleDetails
            .produce(&observation, Space::FarmExpansion)
            .expect("C056 makes a clay stable affordable");
        assert!(
            matches!(decision.detail, Detail::Build { ref rooms, ref stables }
            if rooms.is_empty() && stables.len() == 1)
        );
        game.apply(decision).unwrap();
        assert_eq!(game.public.players[seat].supply.clay, 0);
        assert_eq!(game.public.players[seat].supply.wood, 1);
    }

    #[test]
    fn decision_observer_does_not_change_the_game() {
        let mut plain = Game::new(Config {
            players: 4,
            seed: 71,
            additional_action_space_enabled: false,
        });
        let mut observed = plain.clone();
        play_to_end(&mut plain, &GreedyPolicy, &SimpleDetails).unwrap();
        let mut max_ns = 0u64;
        let mut decisions = 0usize;
        play_to_end_observed(
            &mut observed,
            &GreedyPolicy,
            &SimpleDetails,
            &SimpleHarvestDetails,
            |_, ns| {
                max_ns = max_ns.max(ns);
                decisions += 1;
            },
        )
        .unwrap();
        assert_eq!(plain.state_hash(), observed.state_hash());
        assert!(decisions > 0);
        assert!(max_ns > 0, "whole-decision timing must be recorded");
    }
}
