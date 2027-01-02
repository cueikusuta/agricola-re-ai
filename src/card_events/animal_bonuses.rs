//! Animal placement, acquisition bonus, and breeding-phase grant handlers.
//! Split from `src/card_events.rs` with no behavior changes.

use super::*;

pub(crate) fn auto_animal_plan(
    p: &Player,
    animal: Animal,
    amount: u32,
) -> crate::engine::AnimalPlan {
    let mut plan = crate::engine::AnimalPlan {
        animal,
        to_pastures: vec![],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: 0,
        to_cards: vec![],
    };
    let mut remaining = amount;
    // 1. Pastures that already hold this species (or are empty), up to capacity.
    for past in &p.pastures {
        if remaining == 0 {
            break;
        }
        if past.animal.is_some() && past.animal != Some(animal) {
            continue;
        }
        let free = p.pasture_capacity(past).saturating_sub(past.quantity);
        if free > 0 {
            let take = free.min(remaining);
            plan.to_pastures.push((past.id, take));
            remaining -= take;
        }
    }
    // 2. Unfenced stables, by cell index. A stable already holding this
    // species may take more up to its cell capacity (E012); the C089-chosen
    // stable holds up to 3 of one type. Empty stables take the first animal.
    // C089 厩の親方: the raise applies to one unfenced stable only, so the
    // automatic plan spends it on a single cell and keeps every other cell at
    // the base capacity (`place_animals` rejects two enhanced stables).
    let mut boosted = p.c089_enhanced_stable_cell();
    for (i, cell) in p.farm.iter().enumerate() {
        if remaining == 0 {
            break;
        }
        if !cell.stable || !matches!(cell.tile, Tile::Empty) {
            continue;
        }
        if p.c089_stable_master && cell.stable_animal == Some(animal) {
            let capacity = match boosted {
                Some(used) if used != i => p.unfenced_stable_capacity(),
                _ => p.unfenced_stable_cell_capacity(i),
            };
            let free = capacity.saturating_sub(1 + cell.stable_extra);
            let take = free.min(remaining);
            if take > 0 {
                boosted = Some(i);
                // Repeat entries for the same cell are merged by
                // `place_animals` (each entry is one extra animal).
                for _ in 0..take {
                    plan.to_stables.push(i);
                }
                remaining -= take;
            }
        } else if cell.stable_animal.is_none() {
            plan.to_stables.push(i);
            remaining -= 1;
        }
    }
    // 3. The pet slot keeps one animal that would otherwise be lost.
    if remaining > 0 && p.pet.is_none() && !p.forbids_house_animals() {
        plan.pet = true;
        remaining -= 1;
    }
    // 4. Overflow is discarded.
    plan.discard = remaining;
    plan
}

// B003 密造酒 (Moonshine) play/pass decision for the deterministic engine
// path. `Auto` pays the printed play cost when affordable and otherwise
// passes the drawn occupation to the left neighbour; `Pay`/`Pass` force one
// branch (used by the spec test contract, which drives both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoonshineDecision {
    Auto,
    Pay,
    Pass,
}

// A153 豚持ち / B154 羊持ち: dedicated acquisition scan.
//
// The spec trigger is `after_animal_acquisition` — the bonus evaluates when
// an animal acquisition *completes*: the animal markets / accumulation spaces
// (`engine::execute_work`), card-granted placement (`engine::place_animals`
// via the on-play and pending-resolution paths), and breeding births
// (`harvest::harvest`). Those routes share no single event site, so each calls
// this scan directly after the placement it owns, instead of routing through
// the generic event scan (which would also fire on non-acquisition actions and
// would miss births entirely).
pub fn award_animal_acquisition_bonuses(
    card_set: &CardSet,
    player: &mut Player,
) -> Result<(), String> {
    award_animal_acquisition_bonuses_with_definitions(&card_set.definitions, player)
}

pub(crate) fn award_animal_acquisition_bonuses_with_definitions(
    definitions: &[crate::cards::CardDefinition],
    player: &mut Player,
) -> Result<(), String> {
    let played = player.played_cards.clone();
    for card_id in &played {
        let Some(card) = definitions.iter().find(|card| card.id == *card_id) else {
            continue;
        };
        for effect in &card.effects {
            let CardEffect::AfterAnimalAcquisitionBonusPoints {
                animal,
                threshold,
                points,
                food,
            } = effect
            else {
                continue;
            };
            award_animal_acquisition_bonus_point(
                player, card_id, *animal, *threshold, *points, *food,
            )?;
        }
    }
    Ok(())
}

/// Build the E138 `ChooseAnimalDouble` pending decision when playing
/// `card_id` in `round` is on/before `max_round` and the owner already
/// keeps at least one animal of some species. Counts use
/// `Player::animal_count`, which includes pastured + unfenced-stable +
/// pet + card-held animals (e.g. C148 holdings), matching the printed
/// "animals you already have" wording. Returns `None` when the effect
/// does not fire (round after `max_round`, or zero animals of every
/// species), in which case no decision is queued and 0 animals are gained.
pub(crate) fn build_choose_animal_double_decision(
    player: &Player,
    owner: usize,
    card_id: &str,
    round: u8,
    max_round: u8,
) -> Option<crate::pending::PendingDecision> {
    if round > max_round {
        return None;
    }
    let options: Vec<(crate::model::Animal, u32)> = [
        crate::model::Animal::Sheep,
        crate::model::Animal::Boar,
        crate::model::Animal::Cattle,
    ]
    .iter()
    .filter_map(|animal| {
        let count = player.animal_count(*animal);
        (count > 0).then_some((*animal, count))
    })
    .collect();
    if options.is_empty() {
        return None;
    }
    Some(crate::pending::PendingDecision {
        id: 0,
        player: owner,
        kind: crate::pending::PendingKind::ChooseAnimalDouble {
            source_card: card_id.to_owned(),
            options,
        },
        state_hash_before: String::new(),
        context: serde_json::json!({
            "source_card": card_id,
            "species_options": ["sheep", "boar", "cattle"],
            "round_at_most": max_round,
        }),
        continuation: crate::pending::Continuation::None,
    })
}
// E083 牧人の笛 (Shepherd's Whistle), breeding-phase-start half — the
/// condition check.
///
/// At the start of the breeding phase of each harvest (after feeding, before
/// births), for each player who owns a card carrying
/// [`CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable`], judge
/// the printed condition — "at least one unfenced stable without an animal"
/// (a stable on a `Tile::Empty` cell with no `stable_animal`) — from the live
/// farm state, and return the `(player, animal, amount)` grants to apply.
///
/// The grants are returned rather than applied here so the engine can place
/// the gained animals AFTER the pre-computed breeding plan applies its births
/// (see [`apply_breeding_phase_start_grants`]): placing them before births
/// could exceed a pasture/stable capacity the breeding plan already targets,
/// and the breeding plan is fixed by the time the harvest step runs. The
/// condition is still judged at breeding-phase-start (before births), which is
/// the printed timing.
pub fn breeding_phase_start_grants(
    card_set: &CardSet,
    players: &[Player],
) -> Vec<(usize, Animal, u32)> {
    if !card_set.enabled() {
        return Vec::new();
    }
    let mut grants = Vec::new();
    for (index, player) in players.iter().enumerate() {
        // A player owns at most one copy of any card; collect the first
        // matching effect (the printed card carries exactly one).
        let mut found: Option<(Animal, u32)> = None;
        for id in &player.played_cards {
            let Some(card) = card_set.definition(id) else {
                continue;
            };
            for effect in &card.effects {
                if let CardEffect::BreedingPhaseStartGainAnimalIfUnfencedEmptyStable {
                    animal,
                    amount,
                } = effect
                {
                    found = Some((*animal, *amount));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let Some((animal, amount)) = found else {
            continue;
        };
        // Condition: at least one unfenced stable (a stable on an Empty cell,
        // i.e. NOT inside a fenced pasture) without an animal in it.
        let mut has_empty_unfenced_stable = false;
        for cell in &player.farm {
            if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none() {
                has_empty_unfenced_stable = true;
                break;
            }
        }
        if has_empty_unfenced_stable {
            grants.push((index, animal, amount));
        }
    }
    grants
}

/// E083 牧人の笛, breeding-phase-start half — the placement.
///
/// Applies the grants returned by [`breeding_phase_start_grants`] by placing
/// each gained animal following normal animal-acquisition priority (the same
/// order as a breeding birth: a pasture of the species with spare capacity,
/// then an empty pasture with spare capacity, then an empty unfenced stable,
/// then the pet slot, then discard). Called by the engine's harvest step
/// AFTER the breeding plan applies its births and BEFORE
/// `award_animal_acquisition_bonuses`, so A153/B154 threshold bonuses see the
/// gained animal too.
pub fn apply_breeding_phase_start_grants(
    players: &mut [Player],
    grants: &[(usize, Animal, u32)],
) -> Result<(), String> {
    for &(index, animal, amount) in grants {
        let player = players
            .get_mut(index)
            .ok_or("breeding_phase_start: bad index")?;
        for _ in 0..amount {
            place_gained_animal(player, animal);
        }
    }
    Ok(())
}

/// Place one gained animal following breeding-birth priority. Returns `true`
/// when the animal was housed (pasture/stable/pet) and `false` when it was
/// discarded (no legal destination). The priority mirrors
/// `breeding::BreedingPlan::simple`'s destination search so a card-granted
/// animal lands where a birth would.
pub(super) fn place_gained_animal(player: &mut Player, animal: Animal) -> bool {
    // Compute pasture capacities up front (requires a shared borrow of player)
    // so the loop below can mutate pastures without a conflicting borrow.
    let mut capacities = Vec::with_capacity(player.pastures.len());
    for p in &player.pastures {
        capacities.push(player.pasture_capacity(p));
    }
    // 1. A pasture already holding this species with spare capacity.
    for (i, p) in player.pastures.iter().enumerate() {
        if p.animal == Some(animal) && p.quantity < capacities[i] {
            player.pastures[i].quantity += 1;
            player.pastures[i].animal = Some(animal);
            return true;
        }
    }
    // 2. An empty pasture with spare capacity.
    for (i, p) in player.pastures.iter().enumerate() {
        if p.animal.is_none() && p.quantity < capacities[i] {
            player.pastures[i].quantity += 1;
            player.pastures[i].animal = Some(animal);
            return true;
        }
    }
    // 3. An empty unfenced stable (a stable on an Empty cell with no animal).
    for cell in player.farm.iter_mut() {
        if cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none() {
            cell.stable_animal = Some(animal);
            return true;
        }
    }
    // 4. The pet slot, if empty.
    if player.pet.is_none() {
        player.pet = Some(animal);
        return true;
    }
    // 5. No legal destination — the animal is returned to the general supply.
    false
}

// Award `points` (plus `food` when non-zero) to the owner when the head count
// of `animal` is at least `threshold`. The threshold check is re-evaluated on
// every call, and the once-per-game guard (`frequency: once_per_game` in the
// spec, tracked on `Player::animal_acquisition_bonus_fired`) keeps an
// already-awarded card out of every later evaluation — the head count later
// dropping below and recovering above the threshold does not re-award.
pub(super) fn award_animal_acquisition_bonus_point(
    player: &mut Player,
    card_id: &str,
    animal: Animal,
    threshold: u32,
    points: i32,
    food: u32,
) -> Result<(), String> {
    if player.animal_acquisition_bonus_fired.contains(card_id) {
        return Ok(());
    }
    if player.animal_count(animal) < threshold {
        return Ok(());
    }
    player.animal_acquisition_bonus_points = player
        .animal_acquisition_bonus_points
        .checked_add(points)
        .ok_or("animal acquisition bonus points overflow")?;
    if food > 0 {
        player.supply.food = player
            .supply
            .food
            .checked_add(food)
            .ok_or("animal acquisition bonus food overflow")?;
    }
    player
        .animal_acquisition_bonus_fired
        .insert(card_id.to_owned());
    Ok(())
}

// Scan-dispatch arm kept as defense in depth: the generic event scan never
// collects A153/B154 (see the `effect_condition_holds` arm — the spec trigger
// is acquisition completion, not an event site), but if a dispatch ever
// reaches this variant it applies the same once-per-game award.
pub(super) fn handle_after_animal_acquisition_bonus_points(
    ctx: &mut DispatchContext<'_>,
    card_id: &str,
    animal: Animal,
    threshold: u32,
    points: i32,
    food: u32,
) -> Result<EffectResult, String> {
    award_animal_acquisition_bonus_point(
        &mut *ctx.player,
        card_id,
        animal,
        threshold,
        points,
        food,
    )?;
    Ok(EffectResult::Resolved)
}
