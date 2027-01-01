//! Replaceable AI and subaction detail policies. Only Observation is accepted.
use crate::decision_budget::{DecisionBudget, DecisionBudgetSpec, DecisionOutcome};
use crate::engine::{Action, AnimalPlan, BakeAllocation, Detail, Plant};
use crate::harvest::{HarvestDetailPolicy, SimpleHarvestDetails};
use crate::model::*;
use rand::{seq::SliceRandom, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::time::Instant;

mod budget;
mod card_choice;
#[cfg(test)]
mod d085_diagnostic;
#[cfg(test)]
mod tests;

pub use budget::*;
use card_choice::major_via_minor_buy;
pub use card_choice::CardChoiceDetails;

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
        Space::HardworkingMan => 20,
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
        Space::ForestClayGap => 42,
        Space::PioneeringSpirit => 30,
        Space::Chapel
        | Space::ForestInn
        | Space::Archway
        | Space::AlchemistsLab
        | Space::ElderBaker => 24,
        // C162 森林所有者: the owner collects 4 wood, a visitor 3 wood plus
        // 1 wood for the owner, so it ranks with the other card-hosted
        // wood sites.
        Space::Collector | Space::ForestOwner | Space::TreeInspector => 26,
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
pub(crate) fn small_pasture(p: &Player) -> Option<Vec<usize>> {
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
    fields.extend(
        p.pastures
            .iter()
            .filter(|pasture| p.can_sow_b072(pasture))
            .map(|pasture| pasture.cells[0]),
    );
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
    result.extend(
        crate::engine::wood_sow_cells(p)
            .take(p.supply.wood as usize)
            .filter_map(Plant::wood),
    );
    result.extend(
        crate::engine::stone_sow_cells(p)
            .take(p.supply.stone as usize)
            .filter_map(Plant::stone),
    );
    result
}
fn animal_plan(p: &Player, animal: Animal, quantity: u32) -> AnimalPlan {
    let mut plan = AnimalPlan::discard_all(animal, 0);
    let mut remaining = quantity;
    if remaining > 0 && p.pet.is_none() && !p.forbids_house_animals() {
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
    // C089 厩の親方: exactly one unfenced stable may exceed the base
    // capacity, so the plan may spend the raise on a single cell. `boosted`
    // is the cell that already uses it (committed state) or the first cell
    // this plan puts extra animals into; every other cell keeps the base
    // capacity, which keeps the generated plan legal.
    let mut boosted = p.c089_enhanced_stable_cell();
    for (cell_index, cell) in p.farm.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if matches!(cell.tile, Tile::Empty) && cell.stable {
            if cell.stable_animal.is_none() {
                plan.to_stables.push(cell_index);
                remaining -= 1
            } else if p.c089_stable_master && cell.stable_animal == Some(animal) {
                let capacity = match boosted {
                    Some(used) if used != cell_index => p.unfenced_stable_capacity(),
                    _ => p.unfenced_stable_cell_capacity(cell_index),
                };
                let free = capacity.saturating_sub(1 + cell.stable_extra);
                let take = free.min(remaining);
                if take > 0 {
                    boosted = Some(cell_index);
                }
                for _ in 0..take {
                    plan.to_stables.push(cell_index);
                }
                remaining -= take;
            }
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
pub(super) fn improvement_choice(obs: &Observation) -> Option<Improvement> {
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
    player: &crate::model::Player,
    option: &crate::cards::ChoiceGainOption,
) -> u32 {
    match option.per_animal {
        Some(animal) => option.amount.saturating_mul(player.animal_count(animal)),
        None => option.amount,
    }
}

/// Index of the best on-play choice option for the owner.
/// Build a deterministic, legal round-space selection from the player's
/// observation. Selection policy lives here, outside the rules engine.
pub(super) fn policy_card_field_sites(player: &Player, maximum: u8) -> Vec<usize> {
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

pub(super) fn card_play_detail(
    obs: &Observation,
    space: Space,
    card_id: String,
    occupation: bool,
    fee: u32,
) -> Option<Detail> {
    let payer = crate::engine::placement_payer(
        &obs.card_definitions,
        &obs.public.players[obs.player_id],
        &obs.public,
        Some(space),
    );
    let context =
        crate::cards::CardPlayContext::for_seat(&obs.card_definitions, &obs.public, obs.player_id);
    card_play_detail_with(
        obs,
        space,
        card_id,
        occupation,
        fee,
        payer.as_ref(),
        context,
    )
}

/// Same as card_play_detail with the already-resolved canonical placement
/// payer and CardPlayContext supplied by the caller. The result is identical
/// to the recomputing form; card-space candidate scoring reuses one
/// payer/context across the whole hand instead of rebuilding them for every
/// card.
pub(super) fn card_play_detail_with(
    obs: &Observation,
    space: Space,
    card_id: String,
    occupation: bool,
    fee: u32,
    player: &Player,
    context: crate::cards::CardPlayContext<'_>,
) -> Option<Detail> {
    use crate::cards::{CardEffect, RoundSpaceTargets};
    use crate::model::RoundSpacePayload;
    let card = obs
        .card_definitions
        .iter()
        .find(|card| card.id == card_id)?;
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
        context,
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
                CardEffect::OnPlayChoiceGain { options } => choice_index(&projected, options),
                CardEffect::OnPlayChoiceAndBonusGain { .. } => 0,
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
        (true, None) if card_id == "E125" => {
            // E125 requires an explicit resource even when all options tie.
            let option = card.effects.iter().find_map(|effect| match effect {
                CardEffect::OnPlayChoiceGain { options } if !options.is_empty() => {
                    Some(choice_index(player, options))
                }
                _ => None,
            })?;
            Detail::PlayOccupationChoice { card_id, option }
        }
        (true, None) if card_id == "B141" => {
            let option = crate::cards::B141_TIERS
                .iter()
                .rposition(|tier| tier.clay_cost() <= supply.get(Good::Clay))?;
            Detail::PlayOccupationChoice { card_id, option }
        }
        (true, None) if card_id == "B113" => {
            let option = match supply.get(Good::Food) {
                0 => 2,
                1 | 2 => 0,
                _ => 1,
            };
            Detail::PlayOccupationChoice { card_id, option }
        }
        (true, None) if card_id == "C085" => {
            use crate::cards::per_card_generated::c085::{C085_DECLINE_OPTION, C085_PAY_OPTION};
            let can_pay = matches!(
                player.house,
                crate::model::House::Clay | crate::model::House::Stone
            ) && supply.get(Good::Grain) >= 1
                && supply.get(Good::Food) >= 2;
            let option = if can_pay {
                C085_PAY_OPTION
            } else {
                C085_DECLINE_OPTION
            };
            Detail::PlayOccupationChoice { card_id, option }
        }
        (true, None) => {
            if let Some(options) = card.effects.iter().find_map(|effect| match effect {
                CardEffect::OnPlayChoiceGain { options } => Some(options),
                _ => None,
            }) {
                let option = choice_index(player, options);
                return Some(Detail::PlayOccupationChoice { card_id, option });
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
    player: &crate::model::Player,
    options: &[crate::cards::ChoiceGainOption],
) -> usize {
    let mut best = 0usize;
    let mut best_value = u32::MIN;
    for (i, option) in options.iter().enumerate() {
        let value = choice_gain_value(player, option);
        if i == 0 || value > best_value {
            best = i;
            best_value = value;
        }
    }
    best
}

impl SimpleDetails {
    /// Same as [`DetailPolicy::produce`], reusing a caller-owned `CardSet` when
    /// available so search rollouts and tactical evaluators never deep-clone
    /// `obs.card_definitions` per candidate space.
    pub(crate) fn produce_with_card_set(
        &self,
        obs: &Observation,
        space: Space,
        shared_card_set: Option<&crate::cards::CardSet>,
    ) -> Option<Action> {
        if space.is_card_action_space() {
            let card_id = space.card_action_space_id()?;
            if obs.public.used.contains(&space)
                || obs.public.space_occupants.get(&space).copied().unwrap_or(0) > 0
            {
                return None;
            }
            let board = crate::card_action_space_ops::BoardOccupancySnapshot {
                forest_occupied: obs.public.used.contains(&Space::Forest),
                clay_pit_occupied: obs.public.used.contains(&Space::ClayPit),
            };
            obs.public
                .card_action_spaces
                .can_use_space(
                    card_id,
                    obs.player_id,
                    &obs.public.players[obs.player_id].supply,
                    &board,
                )
                .ok()?;
            return Some(Action {
                space,
                detail: Detail::None,
            });
        }
        let player = &obs.public.players[obs.player_id];
        let payers = if space == Space::Fencing
            && crate::engine::pre_worker_most_recent_round_choice(
                &obs.card_definitions,
                player,
                &obs.public,
                space,
            )
            .is_none()
        {
            vec![crate::engine::checked_placement_payer(
                &obs.card_definitions,
                player,
                &obs.public,
                Some(space),
            )?]
        } else {
            crate::engine::candidate_placement_payers(
                &obs.card_definitions,
                player,
                &obs.public,
                space,
            )
        };
        for payer in payers {
            if let Some(action) =
                Self::produce_with_payer(obs, space, payer.as_ref(), shared_card_set)
            {
                return Some(action);
            }
        }
        None
    }
}

impl SimpleDetails {
    fn produce_with_payer(
        obs: &Observation,
        space: Space,
        p: &Player,
        shared_card_set: Option<&crate::cards::CardSet>,
    ) -> Option<Action> {
        let play_context = || {
            crate::cards::CardPlayContext::for_seat(
                &obs.card_definitions,
                &obs.public,
                obs.player_id,
            )
        };
        let mut owned_card_set: Option<crate::cards::CardSet> = None;
        fn resolve_card_set<'a>(
            shared_card_set: Option<&'a crate::cards::CardSet>,
            owned: &'a mut Option<crate::cards::CardSet>,
            obs: &Observation,
        ) -> &'a crate::cards::CardSet {
            if let Some(shared) = shared_card_set {
                debug_assert_eq!(shared.definitions, obs.card_definitions);
                shared
            } else {
                owned.get_or_insert_with(|| crate::cards::CardSet {
                    definitions: obs.card_definitions.clone(),
                })
            }
        }
        let detail = match space {
            Space::Lessons | Space::ExtraLessons => {
                if obs.hand.is_empty() {
                    return None;
                }
                let card_set = resolve_card_set(shared_card_set, &mut owned_card_set, obs);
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
                                    card_set,
                                    card,
                                    p,
                                    play_context(),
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
            | Space::HardworkingMan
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
            | Space::FamilyGrowthNoRoom
            | Space::ForestClayGap
            | Space::Chapel
            | Space::ForestInn
            | Space::Archway
            | Space::AlchemistsLab
            | Space::Collector
            | Space::ForestOwner
            | Space::TreeInspector
            | Space::ElderBaker => Detail::None,
            Space::PioneeringSpirit => {
                use crate::d023_pioneering_spirit_ops::PioneeringSpiritMode;
                match crate::d023_pioneering_spirit_ops::mode_for_round(obs.public.round) {
                    PioneeringSpiritMode::Renovate => {
                        let card_set = resolve_card_set(shared_card_set, &mut owned_card_set, obs);
                        crate::engine::work_renovation_quotes(p, card_set).first()?;
                        let ordinary = Detail::Renovate {
                            bonus_improvement: None,
                            instant_bake: 0,
                            pastures: vec![],
                        };
                        if crate::engine::action_renovation_payment(p, None, None).is_some() {
                            ordinary
                        } else {
                            // The only payable quote may be the explicit
                            // reed-for-wood tender (B145 柴結び,
                            // PassiveRule::ConstructionReedForWood). The
                            // engine's shared renovation path for this space
                            // accepts the wrapped detail (the
                            // ConstructionPayment arms already list
                            // `Space::PioneeringSpirit`), so mirror the
                            // House/Farm Redevelopment arms above instead of
                            // emitting a bare Renovate the engine would
                            // reject with "not enough resources for this
                            // renovation target or payment".
                            crate::engine::action_renovation_payment(p, None, Some(card_set))?;
                            Detail::WithConstructionPayment {
                                detail: Box::new(ordinary),
                                payment: crate::engine::ConstructionPayment::Renovation,
                            }
                        }
                    }
                    PioneeringSpiritMode::ChooseGain => Detail::MarketChoice(Good::Vegetable),
                    PioneeringSpiritMode::Inactive => return None,
                }
            }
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
                // C037 Dwelling Mound: a two-tile plow is only generated
                // when the owner can pay the mandatory food cost per tile.
                if p.supply.food < p.field_tile_food_cost_per_tile {
                    return None;
                }
                let pair = crate::engine::may_plow_two(p, &obs.card_definitions)
                    .then(|| crate::engine::skimmer_plow_pairs(p).next())
                    .flatten()
                    .filter(|_| p.supply.food >= p.field_tile_food_cost_per_tile.saturating_mul(2));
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
                // Held minor ovens use the same public typed source profiles.
                // Keep ordinary sowing precedence and legacy major-only policy.
                if plant.is_empty() && p.supply.grain > 0 {
                    use crate::baking_capability::{
                        owned_baking_sources, BakingSource, BakingSourceAllocation,
                    };
                    let mut sources = owned_baking_sources(&obs.card_definitions, p);
                    if sources
                        .iter()
                        .any(|source| matches!(source, BakingSource::Minor(_)))
                    {
                        sources.sort_by_key(|source| {
                            std::cmp::Reverse(
                                source.profile().map_or(0, |profile| profile.food_per_grain),
                            )
                        });
                        let mut left = p.supply.grain;
                        let mut baking = Vec::new();
                        for source in sources {
                            let grain = left.min(source.profile()?.max_grain);
                            if grain > 0 {
                                left -= grain;
                                baking.push(BakingSourceAllocation { source, grain });
                            }
                        }
                        if !baking.is_empty() {
                            return Some(Action {
                                space,
                                detail: Detail::BakeWithSources { baking },
                            });
                        }
                    }
                }
                // Baking is allocated by the replaceable detail policy, not
                // chosen by rule application. A default policy may still use
                // the oven(s) and then one cooking card.
                let grain_used = plant
                    .iter()
                    .filter(|x| !x.is_wood() && x.crop == Crop::Grain)
                    .count() as u32;
                let unplanted_grain = p.supply.grain.saturating_sub(grain_used);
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
                        .filter_map(|id| obs.card_definitions.iter().find(|c| c.id == *id))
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
                // C037 Dwelling Mound: two plowed tiles need twice the
                // mandatory food cost (the projected `plow_at` below also
                // enforces it); a single plow half is dropped when the
                // owner cannot pay for even one tile.
                let pair = crate::engine::may_plow_two(p, &obs.card_definitions)
                    .then(|| crate::engine::skimmer_plow_pairs(p).next())
                    .flatten()
                    .filter(|_| p.supply.food >= p.field_tile_food_cost_per_tile.saturating_mul(2));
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
                    let cell = empty_field_target(p)
                        .filter(|_| p.supply.food >= p.field_tile_food_cost_per_tile);
                    let sowings = plantings(p, cell);
                    if cell.is_none() && sowings.is_empty() {
                        // The engine's Cultivation legality also accepts
                        // card-field sow targets (`can_sow`'s E072 branch)
                        // that this farmyard-only generator cannot express.
                        // Emitting the empty detail would only die on the
                        // engine's "must cultivate" guard, so decline and let
                        // the automatic decision drop the space instead.
                        return None;
                    }
                    Detail::Cultivate {
                        plow: cell,
                        plantings: sowings,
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
                    if obs.hand.is_empty() {
                        return None;
                    }
                    let card_set = resolve_card_set(shared_card_set, &mut owned_card_set, obs);
                    let card_id = obs
                        .hand
                        .iter()
                        .find(|id| {
                            obs.card_definitions.iter().any(|card| {
                                card.id == **id
                                    && card.kind == crate::cards::CardKind::MinorImprovement
                                    && crate::cards::can_play_in_context(
                                        card_set,
                                        card,
                                        p,
                                        play_context(),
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
                    let card_set = resolve_card_set(shared_card_set, &mut owned_card_set, obs);
                    crate::engine::action_renovation_payment(p, None, Some(card_set))?;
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

impl DetailPolicy for SimpleDetails {
    fn produce(&self, obs: &Observation, space: Space) -> Option<Action> {
        self.produce_with_card_set(obs, space, None)
    }
}
