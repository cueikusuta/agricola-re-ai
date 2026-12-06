//! Livestock kept on played cards and other special spaces.
//!
//! Several cards turn themselves into an animal-holding space: livestock stays
//! on the card, counts towards every place that counts the owner's animals
//! (scoring, prerequisites, feeding, breeding), and returns to the general
//! supply when the space shrinks or the card leaves play.
//!
//! Design notes:
//! - One [`CardAnimalHolding`] per played holding card. The rule (slot kind +
//!   capacity source) is part of the player state so save/restore, replay and
//!   the state hash stay deterministic; the capacity itself is recomputed from
//!   live state every time it is needed.
//! - Every capacity source is dynamic (pasture count, completed feeding
//!   phases, occupations in front, grain in supply, rooms, wood on the card),
//!   so a shrinking source removes the surplus through [`enforce_capacity`].
//!   The engine calls that at every transaction boundary, so an intermediate
//!   state can never exceed a capacity.
//! - A holding only exists while its card is in the played area: the play path
//!   stamps it, and the state persists it in `Player::card_animal_holdings`.
//!
//! The card definitions using this module live in
//! [`crate::cards::animal_holding`].

use crate::cards::{CardDefinition, CardKind, CardSet};
use crate::model::{Animal, Player, Tile};
use serde::{Deserialize, Serialize};

/// Which species one holding space accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    /// Only one specific species (e.g. boars on A011 ぬかるんだ畑).
    Specific(Animal),
    /// Any single species: the space never mixes species (B012 家畜収容所).
    SameSpecies,
    /// Different species may share the space (A011 家畜収容所/C086/E011/E086).
    Mixed,
}

/// How many animals the space can hold, recomputed from live state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotCapacity {
    /// A fixed number of animals.
    Fixed(u32),
    /// One animal per pasture on the farm (B011 畝, C012 Cattle Farm).
    PerPasture,
    /// One animal per completed feeding phase (A148 綿羊飼い, B086 トリュフ探し).
    PerFeedingPhase,
    /// One animal per occupation card in front of the player (B148 ペット仲買人).
    PerOccupation,
    /// One sheep per occupation card in front of the player that cannot
    /// already hold animals, this card included (D086 羊仲介者).
    PerOccupationWithoutHolding,
    /// One animal per grain in the player's supply (C086 家畜の餌係).
    PerGrainInSupply,
    /// One animal per room in the player's house (A086 調教師).
    PerRoom,
    /// E011 ふれあい動物園: one animal per room, but only while a pasture is
    /// orthogonally adjacent to the house.
    PerRoomWithAdjacentPasture,
    /// D148 屋内飼育の専門家: two sheep per fence space between two
    /// orthogonally adjacent rooms.
    TwoSheepPerRoomGap,
    /// A011 ぬかるんだ畑: one boar per unplanted field tile.
    PerUnplantedField,
    /// E086 檻作り: two animals per wood placed on the card.
    TwoPerWoodOnCard,
    /// C011 動物園: one sheep, one boar and one cattle.
    OnePerSpecies,
}

/// One animal-holding space provided by a played card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardAnimalHolding {
    /// Card id that provides this space.
    pub card_id: String,
    /// Species constraint.
    pub kind: SlotKind,
    /// Capacity source.
    pub capacity: SlotCapacity,
    /// Animals kept here, in placement order. The most recently placed animal
    /// is removed first when the space shrinks.
    pub animals: Vec<Animal>,
    /// Wood placed on the card for `TwoPerWoodOnCard` (E086 檻作り). The wood
    /// is gone from the owner's supply for good and never becomes a `Good`
    /// again.
    #[serde(default)]
    pub stored_wood: u32,
    /// B011 畝: after each breeding phase the owner gains one food per unused
    /// spot on this card.
    #[serde(default)]
    pub unused_food_yield: bool,
    /// Number of occupations the owner has in front, cached from the card set
    /// because a `Player` alone cannot tell which of its played cards are
    /// occupations. Refreshed by [`sync_from_card_set`] at every transaction
    /// boundary, so B148 ペット仲買人 and D086 羊仲介者 always read current
    /// state. Defaults to zero for saves written before the feature.
    #[serde(default)]
    pub occupations_in_front: u32,
    /// Of those, how many already hold animals of their own (D086 羊仲介者).
    #[serde(default)]
    pub occupations_holding_animals: u32,
}

impl CardAnimalHolding {
    pub fn new(card_id: &str, kind: SlotKind, capacity: SlotCapacity) -> Self {
        Self {
            card_id: card_id.to_owned(),
            kind,
            capacity,
            animals: Vec::new(),
            stored_wood: 0,
            unused_food_yield: false,
            occupations_in_front: 0,
            occupations_holding_animals: 0,
        }
    }

    /// Number of animals this space can hold right now.
    pub fn capacity(&self, player: &Player) -> u32 {
        match self.capacity {
            SlotCapacity::Fixed(n) => n,
            SlotCapacity::PerPasture => player.pastures.len() as u32,
            SlotCapacity::PerFeedingPhase => player.feeding_phases_completed,
            SlotCapacity::PerOccupation => self.occupations_in_front,
            SlotCapacity::PerOccupationWithoutHolding => self
                .occupations_in_front
                .saturating_sub(self.occupations_holding_animals),
            SlotCapacity::PerGrainInSupply => player.supply.grain,
            SlotCapacity::PerRoom => player.rooms() as u32,
            SlotCapacity::PerRoomWithAdjacentPasture => {
                if pasture_adjacent_to_house(player) {
                    player.rooms() as u32
                } else {
                    0
                }
            }
            SlotCapacity::TwoSheepPerRoomGap => 2 * adjacent_room_pairs(player) as u32,
            SlotCapacity::PerUnplantedField => unplanted_field_count(player) as u32,
            SlotCapacity::TwoPerWoodOnCard => 2 * self.stored_wood,
            SlotCapacity::OnePerSpecies => 3,
        }
    }

    /// Unused spots in this space right now.
    pub fn unused(&self, player: &Player) -> u32 {
        self.capacity(player)
            .saturating_sub(self.animals.len() as u32)
    }

    /// Can `animal` be added to this space right now?
    pub fn accepts(&self, animal: Animal, player: &Player) -> bool {
        if self.animals.len() as u32 >= self.capacity(player) {
            return false;
        }
        match self.kind {
            SlotKind::Specific(species) => animal == species,
            SlotKind::SameSpecies => {
                self.animals.is_empty() || self.animals.iter().all(|a| *a == animal)
            }
            SlotKind::Mixed => true,
        }
    }

    /// How many more animals of `animal` this space can take right now:
    /// total unused spots, further limited by the per-species cap when the
    /// space imposes one (C011 動物園). This is the number every planner must
    /// respect; [`place`] enforces the same limits.
    pub fn room_for(&self, animal: Animal, player: &Player) -> u32 {
        let mut room = self.unused(player);
        if let Some(cap) = self.species_cap(animal) {
            let kept = self.animals.iter().filter(|a| **a == animal).count() as u32;
            room = room.min(cap.saturating_sub(kept));
        }
        if !matches!(self.kind, SlotKind::Mixed)
            && !self.animals.is_empty()
            && self.animals.iter().any(|a| *a != animal)
        {
            return 0;
        }
        room
    }

    /// Per-species cap, when the space limits each species individually.
    /// `OnePerSpecies` allows exactly one of each species; a `Specific` space
    /// allows only its own species and no per-species cap beyond the total.
    pub fn species_cap(&self, animal: Animal) -> Option<u32> {
        match self.capacity {
            SlotCapacity::OnePerSpecies => Some(1),
            _ => match self.kind {
                SlotKind::Specific(species) => {
                    if animal == species {
                        None
                    } else {
                        Some(0)
                    }
                }
                _ => None,
            },
        }
    }

    /// Per-species cap across ALL holdings of the owner: C011 動物園 caps each
    /// species at one per card, but a second C011 would be a second space.
    /// Returns `None` when the space imposes no per-species limit.
    pub fn surplus(&self) -> Option<Animal> {
        [Animal::Sheep, Animal::Boar, Animal::Cattle]
            .into_iter()
            .find(|animal| {
                let cap = self.species_cap(*animal).unwrap_or(u32::MAX);
                self.animals.iter().filter(|a| *a == animal).count() as u32 > cap
            })
    }
}

/// Refresh the cached occupation counts every holding space reads. The
/// player state alone cannot tell which of its played cards are occupations,
/// so the caller with the card set refreshes the cache; the engine does this
/// at every transaction boundary ([`enforce_capacity`] callers) and after a
/// play, so B148 ペット仲買人 / D086 羊仲介者 always read current state.
pub fn sync_from_card_set(player: &mut Player, set: &CardSet) {
    let occupations = occupation_count(player, set) as u32;
    // The card itself is always one of the occupations it counts: D086
    // 羊仲介者 prints 「このカードを含む」, so only OTHER occupations that hold
    // animals are excluded.
    let own_ids: Vec<String> = player
        .card_animal_holdings
        .iter()
        .map(|holding| holding.card_id.clone())
        .collect();
    let per_card: Vec<(u32, u32)> = own_ids
        .iter()
        .map(|card_id| {
            (
                occupations,
                occupation_holdings_in_front(player, set, card_id) as u32,
            )
        })
        .collect();
    for (holding, (front, holding_animals)) in
        player.card_animal_holdings.iter_mut().zip(per_card)
    {
        holding.occupations_in_front = front;
        holding.occupations_holding_animals = holding_animals;
    }
}

/// Occupation cards in front of the player.
fn occupation_count(player: &Player, set: &CardSet) -> usize {
    player
        .played_cards
        .iter()
        .filter(|id| {
            set.definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation)
        })
        .count()
}

/// Occupation cards in front of the player that can already hold animals,
/// other than `own_card`. D086 羊仲介者 holds sheep on the occupations that
/// cannot, and its own text says the count includes D086 itself — so the card
/// providing the space never excludes itself.
///
/// A holding space is proof that the occupation can hold animals; the card set
/// is the fallback for a card whose definition this save no longer carries.
fn occupation_holdings_in_front(player: &Player, set: &CardSet, own_card: &str) -> usize {
    player
        .played_cards
        .iter()
        .filter(|id| id.as_str() != own_card)
        .filter(|id| {
            set.definition(id)
                .is_some_and(|card| card.kind == CardKind::Occupation && can_hold_animals(card))
                || player
                    .card_animal_holdings
                    .iter()
                    .any(|holding| &holding.card_id == *id)
        })
        .count()
}

/// Does this card definition provide an animal-holding space?
pub fn can_hold_animals(card: &CardDefinition) -> bool {
    card.effects
        .iter()
        .any(|effect| matches!(effect, crate::cards::CardEffect::AnimalHolding { .. }))
}

/// Does any pasture cell touch a room orthogonally? (E011 ふれあい動物園.)
pub fn pasture_adjacent_to_house(player: &Player) -> bool {
    (0..crate::model::FARM_CELLS).any(|cell| {
        matches!(player.farm[cell].tile, Tile::Room)
            && crate::model::neighbors(cell)
                .into_iter()
                .any(|other| matches!(player.farm[other].tile, Tile::Pasture { .. }))
    })
}

/// Number of orthogonally adjacent room pairs on the farm (D148).
pub fn adjacent_room_pairs(player: &Player) -> usize {
    let mut pairs = 0usize;
    for cell in 0..crate::model::FARM_CELLS {
        if !matches!(player.farm[cell].tile, Tile::Room) {
            continue;
        }
        for other in crate::model::neighbors(cell) {
            if other > cell && matches!(player.farm[other].tile, Tile::Room) {
                pairs += 1;
            }
        }
    }
    pairs
}

/// Unplanted field tiles: fields with no crop standing on them (A011).
pub fn unplanted_field_count(player: &Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { crop: None, .. }))
        .count()
}

/// Register a holding space for a just-played card. Idempotent per card id so
/// a replay, a load or a duplicated zone move never stacks spaces.
pub fn register(player: &mut Player, holding: CardAnimalHolding) {
    if player
        .card_animal_holdings
        .iter()
        .any(|existing| existing.card_id == holding.card_id)
    {
        return;
    }
    player.card_animal_holdings.push(holding);
}

/// Register the holding space a card definition declares, if it declares one.
///
/// `players` is the number of seats in the game: a card whose printed
/// eligibility is a specific player count (A148/B148/D148 are 4-player cards)
/// carries a `Prerequisite { Minimum/MaximumPlayers }` guard, and its holding
/// space exists only where the card itself is playable. Called when a card
/// enters the played area, so every route that plays a card (engine play
/// chain, harness, replay) agrees.
pub fn register_from_definition(
    player: &mut Player,
    card: &CardDefinition,
    players: usize,
) {
    let mut allowed = true;
    for effect in &card.effects {
        if let crate::cards::CardEffect::Prerequisite { rule } = effect {
            match rule {
                crate::cards::CardRequirement::MinimumPlayers(min) => {
                    allowed &= usize::from(*min) <= players
                }
                crate::cards::CardRequirement::MaximumPlayers(max) => {
                    allowed &= usize::from(*max) >= players
                }
                _ => {}
            }
        }
    }
    if !allowed {
        return;
    }
    for effect in &card.effects {
        if let crate::cards::CardEffect::AnimalHolding {
            kind,
            capacity,
            unused_food_yield,
        } = effect
        {
            let mut holding = CardAnimalHolding::new(&card.id, *kind, *capacity);
            holding.unused_food_yield = *unused_food_yield;
            register(player, holding);
        }
    }
}

/// Remove every holding of `card_id` (the card left the played area). The
/// animals on it return to the general supply.
pub fn unregister(player: &mut Player, card_id: &str) {
    player
        .card_animal_holdings
        .retain(|holding| holding.card_id != card_id);
}

/// Find a holding space by card id.
pub fn holding<'a>(player: &'a Player, card_id: &str) -> Option<&'a CardAnimalHolding> {
    player
        .card_animal_holdings
        .iter()
        .find(|holding| holding.card_id == card_id)
}

/// Place one animal on a holding space. Rejects species/capacity violations.
pub fn place(player: &mut Player, card_id: &str, animal: Animal) -> Result<(), String> {
    let index = player
        .card_animal_holdings
        .iter()
        .position(|holding| holding.card_id == card_id)
        .ok_or_else(|| format!("card {card_id} holds no animals"))?;
    let holding = &player.card_animal_holdings[index];
    if !holding.accepts(animal, player) {
        return Err(format!("card {card_id} cannot hold {animal:?}"));
    }
    if let Some(cap) = holding.species_cap(animal) {
        let kept = holding.animals.iter().filter(|a| **a == animal).count() as u32;
        if kept >= cap {
            return Err(format!("card {card_id} species limit reached"));
        }
    }
    let holding = &mut player.card_animal_holdings[index];
    holding.animals.push(animal);
    Ok(())
}

/// Can this final animal list live in the holding right now? Used by the
/// rearrangement API, which submits a complete final state.
pub fn accepts_state(
    player: &Player,
    holding: &CardAnimalHolding,
    animals: &[Animal],
) -> bool {
    if animals.len() as u32 > holding.capacity(player) {
        return false;
    }
    for animal in animals {
        if let Some(cap) = holding.species_cap(*animal) {
            if animals.iter().filter(|a| *a == animal).count() as u32 > cap {
                return false;
            }
        }
    }
    // Species constraint. `SlotKind::Specific` restricts the animals (not just
    // the capacity): A148 綿羊飼い, B086 トリュフ探し, B148 ペット仲買人,
    // D086 羊仲介者, D148 and E084 take one species only, so a state naming a
    // different species is invalid even when the count fits.
    match (holding.kind, animals.first()) {
        (_, None) => true,
        (SlotKind::Specific(species), Some(_)) => animals.iter().all(|a| *a == species),
        (SlotKind::SameSpecies, Some(first)) => animals.iter().all(|a| a == first),
        (SlotKind::Mixed, Some(_)) => true,
    }
}

/// Remove one animal from a holding space (cooking, discarding, rearrangement).
pub fn remove_one(player: &mut Player, card_id: &str, animal: Animal) -> Result<(), String> {
    let holding = player
        .card_animal_holdings
        .iter_mut()
        .find(|holding| holding.card_id == card_id)
        .ok_or_else(|| format!("card {card_id} holds no animals"))?;
    let position = holding
        .animals
        .iter()
        .position(|a| *a == animal)
        .ok_or_else(|| format!("card {card_id} holds no {animal:?}"))?;
    holding.animals.remove(position);
    Ok(())
}

/// Place wood on a card that trades wood for capacity (E086 檻作り). The wood
/// is paid from the owner's supply and can never be recovered.
pub fn store_wood(player: &mut Player, card_id: &str, amount: u32) -> Result<(), String> {
    if amount == 0 {
        return Err("no wood to place".into());
    }
    let index = player
        .card_animal_holdings
        .iter()
        .position(|holding| holding.card_id == card_id)
        .ok_or_else(|| format!("card {card_id} holds no animals"))?;
    if player.card_animal_holdings[index].capacity != SlotCapacity::TwoPerWoodOnCard {
        return Err(format!("card {card_id} does not accept wood"));
    }
    player.supply.pay(crate::model::Good::Wood, amount)?;
    let holding = &mut player.card_animal_holdings[index];
    holding.stored_wood = holding
        .stored_wood
        .checked_add(amount)
        .ok_or("card wood overflow")?;
    Ok(())
}

/// One surplus animal removed from a holding space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovedAnimal {
    pub card_id: String,
    pub animal: Animal,
}

/// Return surplus animals to the general supply after a capacity shrink.
///
/// When a space shrinks the owner chooses which surplus animals return; a
/// headless engine needs a deterministic default, so the most recently placed
/// animal is removed first (LIFO). The removed animals are returned in removal
/// order for logging and tests.
pub fn enforce_capacity(player: &mut Player) -> Vec<RemovedAnimal> {
    let mut removed = Vec::new();
    let capacities: Vec<u32> = player
        .card_animal_holdings
        .iter()
        .map(|holding| holding.capacity(player))
        .collect();
    for (holding, capacity) in player.card_animal_holdings.iter_mut().zip(capacities) {
        while holding.animals.len() as u32 > capacity {
            let Some(animal) = holding.animals.pop() else {
                break;
            };
            removed.push(RemovedAnimal {
                card_id: holding.card_id.clone(),
                animal,
            });
        }
        // A species over its individual cap (a second sheep on C011) is also
        // surplus even when the total capacity still fits.
        while let Some(species) = holding.surplus() {
            let position = holding
                .animals
                .iter()
                .rposition(|a| *a == species)
                .expect("overflowing species is present");
            let animal = holding.animals.remove(position);
            removed.push(RemovedAnimal {
                card_id: holding.card_id.clone(),
                animal,
            });
        }
    }
    removed
}

/// Food gained after a breeding phase from unused holding spots (B011 畝).
pub fn post_breeding_food(player: &Player) -> u32 {
    player
        .card_animal_holdings
        .iter()
        .filter(|holding| holding.unused_food_yield)
        .map(|holding| holding.unused(player))
        .sum()
}

/// Number of animals of `animal` the player keeps on cards.
pub fn card_animal_count(player: &Player, animal: Animal) -> u32 {
    player
        .card_animal_holdings
        .iter()
        .flat_map(|holding| holding.animals.iter())
        .filter(|a| **a == animal)
        .count() as u32
}
