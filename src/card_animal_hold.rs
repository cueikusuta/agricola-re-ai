//! Common infrastructure for Livestock kept on cards and other special
//! spaces that are not ordinary pastures or unfenced stables.
//!
//! Several implemented cards turn a played card (or a non-pasture farm
//! feature) into an animal-holding space: livestock stays on the card, is
//! counted by [`crate::model::Player::animal_count`] (therefore by scoring,
//! prerequisites and feeding) exactly like an animal housed on the farm, and
//! is returned to the general supply when its space disappears.
//!
//! Design notes:
//! - One [`CardAnimalHolding`] per played holding card. The rule (slot kind +
//!   capacity source) is stored on the player so that save/restore, replay and
//!   the content hash stay deterministic; the capacity itself is recomputed
//!   from the live state whenever it is needed.
//! - Every capacity source is dynamic. When a source shrinks (a field is sown
//!   on A011, grain is spent on C086, a pasture is removed under B011/C012),
//!   the surplus animals are removed immediately by
//!   [`enforce_capacity`]; the engine calls it at every transaction boundary
//!   (end of a worker action, end of a free action, after the feeding phase).
//! - Species are constrained by [`SlotKind`]: `Specific` (one species only),
//!   `SameSpecies` (any single species) or `Mixed` (different species may
//!   share the space). `OnePerSpecies` (C011) additionally caps each species
//!   at one animal.

use crate::cards::{CardDefinition, CardEffect};
use crate::model::{Animal, Player, Tile};
use serde::{Deserialize, Serialize};

/// Which species one holding space accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    /// Only one specific species (e.g. boars on unplanted fields).
    Specific(Animal),
    /// Any single species, but the space never mixes species.
    SameSpecies,
    /// Different species may share the space.
    Mixed,
}

/// How many animals the space can hold. Recomputed from live state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotCapacity {
    /// A fixed number of animals.
    Fixed(u32),
    /// One animal per pasture on the farm (B011, C012).
    PerPasture,
    /// One animal per completed feeding phase (A148, B086).
    PerFeedingPhase,
    /// One animal per occupation card in front of the player (B148).
    PerOccupation,
    /// One sheep per occupation card in front of the player that cannot
    /// already hold animals (D086).
    PerOccupationWithoutHolding,
    /// One animal per grain in the player's supply (C086).
    PerGrainInSupply,
    /// One animal per room in the player's house (A086, E011).
    PerRoom,
    /// E011 ふれあい動物園: one animal per room, but only while a pasture is
    /// orthogonally adjacent to the house.
    PerRoomWithAdjacentPasture,
    /// Two sheep per fence space between two orthogonally adjacent rooms
    /// (D148).
    TwoSheepPerRoomGap,
    /// One boar per unplanted field tile (A011).
    PerUnplantedField,
    /// Two animals per wood placed on the card (E086).
    TwoPerWoodOnCard,
    /// Up to one sheep, one boar and one cattle (C011).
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
    /// Animals kept here, in placement order.
    pub animals: Vec<Animal>,
    /// Wood placed on the card, for `TwoPerWoodOnCard` (E086).
    #[serde(default)]
    pub stored_wood: u32,
    /// True for B011 畝 (Feedyard): after each breeding phase the owner gains
    /// one food per unused spot on this card.
    #[serde(default)]
    pub unused_food_yield: bool,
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
        }
    }

    /// Number of animals this space can hold right now.
    pub fn capacity(&self, player: &Player, definitions: &[CardDefinition]) -> u32 {
        match self.capacity {
            SlotCapacity::Fixed(n) => n,
            SlotCapacity::PerPasture => player.pastures.len() as u32,
            SlotCapacity::PerFeedingPhase => player.feeding_phases_completed,
            SlotCapacity::PerOccupation => occupation_count(player, definitions) as u32,
            SlotCapacity::PerOccupationWithoutHolding => {
                occupation_count(player, definitions) as u32
                    - occupation_holdings_in_front(player, definitions) as u32
            }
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
            SlotCapacity::PerUnplantedField => player
                .farm
                .iter()
                .filter(|cell| matches!(cell.tile, Tile::Field { crop: None, .. }))
                .count() as u32,
            SlotCapacity::TwoPerWoodOnCard => 2 * self.stored_wood,
            SlotCapacity::OnePerSpecies => 3,
        }
    }

    /// Unused spots in this space right now.
    pub fn unused(&self, player: &Player, definitions: &[CardDefinition]) -> u32 {
        self.capacity(player, definitions)
            .saturating_sub(self.animals.len() as u32)
    }

    /// Can `animal` be added to this space right now?
    pub fn accepts(&self, animal: Animal, player: &Player, definitions: &[CardDefinition]) -> bool {
        if self.animals.len() as u32 >= self.capacity(player, definitions) {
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

    /// Per-species cap, when the space limits each species individually
    /// (`OnePerSpecies`: one sheep, one boar, one cattle).
    pub fn species_cap(&self, animal: Animal) -> Option<u32> {
        match (self.capacity, self.kind) {
            (SlotCapacity::OnePerSpecies, _) => Some(1),
            (_, SlotKind::Specific(species)) => {
                if animal == species {
                    Some(u32::MAX)
                } else {
                    Some(0)
                }
            }
            _ => None,
        }
    }
}

/// Occupation cards in front of the player (played and in the played zone).
pub fn occupation_count(player: &Player, definitions: &[CardDefinition]) -> usize {
    player
        .played_cards
        .iter()
        .filter(|id| {
            definitions
                .iter()
                .any(|card| &card.id == *id && card.kind == crate::cards::CardKind::Occupation)
        })
        .count()
}

/// Occupation cards in front of the player that can already hold animals.
/// Used by D086 羊仲介者 (Sheep Agent), which only holds sheep on occupations
/// that have no animal-holding ability of their own.
pub fn occupation_holdings_in_front(player: &Player, definitions: &[CardDefinition]) -> usize {
    player
        .played_cards
        .iter()
        .filter(|id| {
            definitions.iter().any(|card| {
                &card.id == *id
                    && card.kind == crate::cards::CardKind::Occupation
                    && can_hold_animals(card)
            })
        })
        .count()
}

/// Does this card definition provide an animal-holding space?
pub fn can_hold_animals(card: &CardDefinition) -> bool {
    card.effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::AnimalHolding { .. }))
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

/// Number of orthogonally adjacent room pairs on the farm.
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

/// Register a holding space for a just-played card. Idempotent per card id:
/// replaying a play (or a duplicated zone move) must not stack spaces.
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

/// Find a holding space by card id.
pub fn holding<'a>(player: &'a Player, card_id: &str) -> Option<&'a CardAnimalHolding> {
    player
        .card_animal_holdings
        .iter()
        .find(|holding| holding.card_id == card_id)
}

/// Place one animal on a holding space. Rejects species/capacity violations.
pub fn place(
    player: &mut Player,
    card_id: &str,
    animal: Animal,
    definitions: &[CardDefinition],
) -> Result<(), String> {
    let index = player
        .card_animal_holdings
        .iter()
        .position(|holding| holding.card_id == card_id)
        .ok_or_else(|| format!("card {card_id} holds no animals"))?;
    let holding = &player.card_animal_holdings[index];
    if !holding.accepts(animal, player, definitions) {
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
    definitions: &[CardDefinition],
) -> bool {
    if animals.len() as u32 > holding.capacity(player, definitions) {
        return false;
    }
    // Rearrangement submits the complete final population. Check that
    // population rather than the old contents: an empty SameSpecies slot
    // must not accept a mixed list, and an atomic full-species swap is legal.
    match holding.kind {
        SlotKind::Specific(species) if animals.iter().any(|animal| *animal != species) => {
            return false;
        }
        SlotKind::SameSpecies if animals.windows(2).any(|pair| pair[0] != pair[1]) => {
            return false;
        }
        _ => {}
    }
    for animal in animals {
        if let Some(cap) = holding.species_cap(*animal) {
            if animals.iter().filter(|a| *a == animal).count() as u32 > cap {
                return false;
            }
        }
    }
    true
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

/// Place wood on a card that trades wood for capacity (E086 檻作り).
pub fn store_wood(player: &mut Player, card_id: &str, amount: u32) -> Result<(), String> {
    let holding = player
        .card_animal_holdings
        .iter_mut()
        .find(|holding| holding.card_id == card_id)
        .ok_or_else(|| format!("card {card_id} holds no animals"))?;
    if holding.capacity != SlotCapacity::TwoPerWoodOnCard {
        return Err(format!("card {card_id} does not accept wood"));
    }
    holding.stored_wood += amount;
    Ok(())
}

/// Return surplus animals to the general supply after a capacity shrink.
///
/// The official rule for a shrinking space is that the owner may choose which
/// surplus animals to return; a deterministic default is required for a
/// headless engine, so the most recently placed animal is removed first. The
/// same rule is recorded in the card spec JSONs (`review.notes`).
pub fn enforce_capacity(
    player: &mut Player,
    definitions: &[CardDefinition],
) -> Vec<(String, Animal)> {
    let mut removed = Vec::new();
    // Capacities are computed first: they read the rest of the player state,
    // which must not be borrowed while the holdings are mutated.
    let capacities: Vec<u32> = player
        .card_animal_holdings
        .iter()
        .map(|holding| holding.capacity(player, definitions))
        .collect();
    for (holding, capacity) in player.card_animal_holdings.iter_mut().zip(capacities) {
        while holding.animals.len() as u32 > capacity {
            if let Some(animal) = holding.animals.pop() {
                removed.push((holding.card_id.clone(), animal));
            }
        }
        // A species over its individual cap (e.g. a second sheep on C011) is
        // also surplus, even when the total capacity still fits.
        loop {
            let species_cap = |animal: Animal| holding.species_cap(animal).unwrap_or(u32::MAX);
            let overflow = [Animal::Sheep, Animal::Boar, Animal::Cattle]
                .into_iter()
                .find(|animal| {
                    holding.animals.iter().filter(|a| **a == *animal).count() as u32
                        > species_cap(*animal)
                });
            let Some(species) = overflow else { break };
            let position = holding
                .animals
                .iter()
                .rposition(|a| *a == species)
                .expect("overflowing species is present");
            let animal = holding.animals.remove(position);
            removed.push((holding.card_id.clone(), animal));
        }
    }
    removed
}

/// Food gained after a breeding phase from unused holding spots (B011 畝).
pub fn post_breeding_food(player: &Player, definitions: &[CardDefinition]) -> u32 {
    player
        .card_animal_holdings
        .iter()
        .filter(|holding| holding.unused_food_yield)
        .map(|holding| holding.unused(player, definitions))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{verified_animal_holding_cards, CardDefinition, CardEffect};
    use crate::model::{Good, Player, Tile};
    use std::collections::BTreeSet;

    fn definitions() -> Vec<CardDefinition> {
        verified_animal_holding_cards()
    }

    fn holding_player(card_id: &str, kind: SlotKind, capacity: SlotCapacity) -> Player {
        let mut player = Player::new(0, 0);
        register(&mut player, CardAnimalHolding::new(card_id, kind, capacity));
        player
    }

    #[test]
    fn unplanted_fields_shrink_the_boar_space_when_a_field_is_sown() {
        let defs = definitions();
        let mut player = holding_player(
            "A011",
            SlotKind::Specific(Animal::Boar),
            SlotCapacity::PerUnplantedField,
        );
        for cell in [2, 3] {
            player.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        // Capacity 2 boars (one per unplanted field tile).
        place(&mut player, "A011", Animal::Boar, &defs).unwrap();
        place(&mut player, "A011", Animal::Boar, &defs).unwrap();
        assert!(place(&mut player, "A011", Animal::Boar, &defs).is_err());
        assert_eq!(player.animal_count(Animal::Boar), 2);
        // Sowing one field (and paying the grain) removes one slot; the
        // surplus boar returns to the general supply.
        player.supply.grain = 1;
        player.farm[2].tile = Tile::Field {
            crop: Some(crate::model::Crop::Grain),
            remaining: 3,
        };
        player.supply.pay(Good::Grain, 1).unwrap();
        let removed = enforce_capacity(&mut player, &defs);
        assert_eq!(removed, vec![("A011".to_string(), Animal::Boar)]);
        assert_eq!(player.animal_count(Animal::Boar), 1);
    }

    #[test]
    fn stockyard_holds_three_animals_of_one_type_only() {
        let defs = definitions();
        let mut player = holding_player("B012", SlotKind::SameSpecies, SlotCapacity::Fixed(3));
        for _ in 0..3 {
            place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        }
        assert!(place(&mut player, "B012", Animal::Sheep, &defs).is_err());
        assert!(place(&mut player, "B012", Animal::Boar, &defs).is_err());
        assert_eq!(player.animal_count(Animal::Sheep), 3);
    }

    #[test]
    fn wildlife_reserve_holds_one_of_each_species() {
        let defs = definitions();
        let mut player = holding_player("C011", SlotKind::Mixed, SlotCapacity::OnePerSpecies);
        place(&mut player, "C011", Animal::Sheep, &defs).unwrap();
        place(&mut player, "C011", Animal::Boar, &defs).unwrap();
        place(&mut player, "C011", Animal::Cattle, &defs).unwrap();
        assert!(place(&mut player, "C011", Animal::Sheep, &defs).is_err());
        assert_eq!(player.animal_total(), 3);
        // A species over its individual cap is surplus even below capacity.
        let mut player = holding_player("C011", SlotKind::Mixed, SlotCapacity::OnePerSpecies);
        player.card_animal_holdings[0]
            .animals
            .extend([Animal::Sheep, Animal::Sheep]);
        let removed = enforce_capacity(&mut player, &defs);
        assert_eq!(removed, vec![("C011".to_string(), Animal::Sheep)]);
        assert_eq!(player.animal_count(Animal::Sheep), 1);
    }

    #[test]
    fn livestock_feeder_capacity_follows_grain_in_supply() {
        let defs = definitions();
        let mut player = holding_player("C086", SlotKind::Mixed, SlotCapacity::PerGrainInSupply);
        player.supply.grain = 3;
        place(&mut player, "C086", Animal::Sheep, &defs).unwrap();
        place(&mut player, "C086", Animal::Cattle, &defs).unwrap();
        place(&mut player, "C086", Animal::Boar, &defs).unwrap();
        assert_eq!(player.animal_total(), 3);
        // Spending grain shrinks the space; the surplus animal returns.
        player.supply.pay(Good::Grain, 1).unwrap();
        let removed = enforce_capacity(&mut player, &defs);
        assert_eq!(removed.len(), 1);
        assert_eq!(player.animal_total(), 2);
    }

    #[test]
    fn pen_builder_doubles_the_wood_stored_on_the_card() {
        let defs = definitions();
        let mut player = holding_player("E086", SlotKind::Mixed, SlotCapacity::TwoPerWoodOnCard);
        store_wood(&mut player, "E086", 2).unwrap();
        place(&mut player, "E086", Animal::Sheep, &defs).unwrap();
        place(&mut player, "E086", Animal::Boar, &defs).unwrap();
        place(&mut player, "E086", Animal::Cattle, &defs).unwrap();
        place(&mut player, "E086", Animal::Sheep, &defs).unwrap();
        assert!(place(&mut player, "E086", Animal::Boar, &defs).is_err());
    }

    #[test]
    fn domestician_expert_counts_adjacent_room_pairs() {
        let defs = definitions();
        let mut player = holding_player(
            "D148",
            SlotKind::Specific(Animal::Sheep),
            SlotCapacity::TwoSheepPerRoomGap,
        );
        // The starting two rooms are orthogonally adjacent: 1 pair = 2 sheep.
        assert_eq!(adjacent_room_pairs(&player), 1);
        place(&mut player, "D148", Animal::Sheep, &defs).unwrap();
        place(&mut player, "D148", Animal::Sheep, &defs).unwrap();
        assert!(place(&mut player, "D148", Animal::Sheep, &defs).is_err());
    }

    #[test]
    fn petting_zoo_requires_a_pasture_next_to_the_house() {
        let defs = definitions();
        let mut player = holding_player(
            "E011",
            SlotKind::Mixed,
            SlotCapacity::PerRoomWithAdjacentPasture,
        );
        assert!(!pasture_adjacent_to_house(&player));
        assert!(place(&mut player, "E011", Animal::Sheep, &defs).is_err());
        // A pasture on cell 1 touches room cell 0.
        player.farm[1].tile = Tile::Pasture { id: 0 };
        assert!(pasture_adjacent_to_house(&player));
        place(&mut player, "E011", Animal::Sheep, &defs).unwrap();
        place(&mut player, "E011", Animal::Boar, &defs).unwrap();
        assert_eq!(player.animal_total(), 2);
    }

    #[test]
    fn woolgrower_capacity_follows_completed_feeding_phases() {
        let defs = definitions();
        let mut player = holding_player(
            "A148",
            SlotKind::Specific(Animal::Sheep),
            SlotCapacity::PerFeedingPhase,
        );
        assert!(place(&mut player, "A148", Animal::Sheep, &defs).is_err());
        player.feeding_phases_completed = 2;
        place(&mut player, "A148", Animal::Sheep, &defs).unwrap();
        place(&mut player, "A148", Animal::Sheep, &defs).unwrap();
        assert_eq!(player.animal_count(Animal::Sheep), 2);
    }

    #[test]
    fn pet_broker_holds_one_sheep_per_occupation_in_front() {
        let mut defs = definitions();
        defs.push(CardDefinition {
            use_limit: None,
            id: "test_occ".into(),
            kind: crate::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![],
        });
        let mut player = holding_player(
            "B148",
            SlotKind::Specific(Animal::Sheep),
            SlotCapacity::PerOccupation,
        );
        player.played_cards.push("B148".into());
        place(&mut player, "B148", Animal::Sheep, &defs).unwrap();
        // A second occupation in front doubles the space.
        player.played_cards.push("test_occ".into());
        place(&mut player, "B148", Animal::Sheep, &defs).unwrap();
        assert!(place(&mut player, "B148", Animal::Boar, &defs).is_err());
        assert_eq!(player.animal_count(Animal::Sheep), 2);
    }

    #[test]
    fn sheep_agent_skips_occupations_that_already_hold_animals() {
        let mut defs = definitions();
        defs.push(CardDefinition {
            use_limit: None,
            id: "test_occ".into(),
            kind: crate::cards::CardKind::Occupation,
            cost: vec![],
            points: 0,
            post_play: crate::cards::PostPlayDestination::PlayedArea,
            effects: vec![],
        });
        let mut player = holding_player(
            "D086",
            SlotKind::Specific(Animal::Sheep),
            SlotCapacity::PerOccupationWithoutHolding,
        );
        player.played_cards.push("D086".into()); // itself holds animals
        player.played_cards.push("B148".into()); // also holds animals
        assert_eq!(occupation_holdings_in_front(&player, &defs), 2);
        player.played_cards.push("test_occ".into()); // holds no animals
        let card = CardAnimalHolding::new(
            "D086",
            SlotKind::Specific(Animal::Sheep),
            SlotCapacity::PerOccupationWithoutHolding,
        );
        assert_eq!(card.capacity(&player, &defs), 1);
        place(&mut player, "D086", Animal::Sheep, &defs).unwrap();
        assert!(place(&mut player, "D086", Animal::Sheep, &defs).is_err());
    }

    #[test]
    fn feedyard_pays_food_for_unused_spots_after_breeding() {
        let defs = definitions();
        let mut player = Player::new(0, 0);
        let mut holding = CardAnimalHolding::new("B011", SlotKind::Mixed, SlotCapacity::PerPasture);
        holding.unused_food_yield = true;
        register(&mut player, holding);
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![2],
            animal: None,
            quantity: 0,
        });
        // One pasture = one spot, one animal kept: nothing unused.
        place(&mut player, "B011", Animal::Sheep, &defs).unwrap();
        assert_eq!(post_breeding_food(&player, &defs), 0);
        // A second pasture adds a spot nobody uses.
        player.pastures.push(crate::model::Pasture {
            id: 1,
            cells: vec![3],
            animal: None,
            quantity: 0,
        });
        assert_eq!(post_breeding_food(&player, &defs), 1);
    }

    #[test]
    fn stockyard_final_population_is_homogeneous_and_accepts_a_complete_swap() {
        let defs = definitions();
        let mut player = holding_player("B012", SlotKind::SameSpecies, SlotCapacity::Fixed(3));
        let empty = holding(&player, "B012").unwrap();
        assert!(!accepts_state(
            &player,
            empty,
            &[Animal::Sheep, Animal::Boar],
            &defs,
        ));
        assert!(accepts_state(
            &player,
            empty,
            &[Animal::Sheep; 3],
            &defs,
        ));
        assert!(!accepts_state(
            &player,
            empty,
            &[Animal::Sheep; 4],
            &defs,
        ));
        place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        let occupied = holding(&player, "B012").unwrap();
        assert!(accepts_state(
            &player,
            occupied,
            &[Animal::Boar, Animal::Boar],
            &defs,
        ));
        assert!(!accepts_state(
            &player,
            occupied,
            &[Animal::Boar, Animal::Sheep],
            &defs,
        ));
        assert!(accepts_state(&player, occupied, &[], &defs));
    }

    #[test]
    fn removing_animals_from_a_card_space_works() {
        let defs = definitions();
        let mut player = holding_player("B012", SlotKind::SameSpecies, SlotCapacity::Fixed(3));
        place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        remove_one(&mut player, "B012", Animal::Sheep).unwrap();
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        assert!(remove_one(&mut player, "B012", Animal::Boar).is_err());
        assert!(remove_one(&mut player, "B099", Animal::Sheep).is_err());
    }

    #[test]
    fn holdings_survive_save_and_restore() {
        let defs = definitions();
        let mut player = holding_player("B012", SlotKind::SameSpecies, SlotCapacity::Fixed(3));
        place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        player.feeding_phases_completed = 4;
        player.pasture_without_stable_bonus = 1;
        let json = serde_json::to_string(&player).unwrap();
        let restored: Player = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, player);
        // An old save without the new fields still loads, with no holdings.
        let mut old = serde_json::to_value(&player).unwrap();
        for key in [
            "card_animal_holdings",
            "feeding_phases_completed",
            "pasture_without_stable_bonus",
            "lawn_fertilizer_size_one",
            "unfenced_stable_bonus",
            "pasture_with_stable_bonus",
            "extra_sow_crop_per_field",
            "sheep_breeding_requirement",
        ] {
            old.as_object_mut().unwrap().remove(key);
        }
        let legacy: Player = serde_json::from_value(old).unwrap();
        assert!(legacy.card_animal_holdings.is_empty());
        assert_eq!(legacy.pasture_capacity_bonus, 0);
    }

    #[test]
    fn two_holding_cards_coexist_without_interfering() {
        let defs = definitions();
        let mut player = Player::new(0, 0);
        register(
            &mut player,
            CardAnimalHolding::new("B012", SlotKind::SameSpecies, SlotCapacity::Fixed(3)),
        );
        register(
            &mut player,
            CardAnimalHolding::new(
                "A011",
                SlotKind::Specific(Animal::Boar),
                SlotCapacity::PerUnplantedField,
            ),
        );
        player.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        place(&mut player, "B012", Animal::Sheep, &defs).unwrap();
        place(&mut player, "A011", Animal::Boar, &defs).unwrap();
        // Registering the same card twice must not stack spaces.
        register(
            &mut player,
            CardAnimalHolding::new("B012", SlotKind::SameSpecies, SlotCapacity::Fixed(3)),
        );
        assert_eq!(player.card_animal_holdings.len(), 2);
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        assert_eq!(player.animal_count(Animal::Boar), 1);
        assert_eq!(player.animal_total(), 2);
    }

    #[test]
    fn all_animal_holding_cards_are_implemented_and_distinct() {
        let cards = verified_animal_holding_cards();
        assert_eq!(cards.len(), 18);
        let ids: BTreeSet<_> = cards.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), cards.len());
        for card in &cards {
            // Every holding card carries the shared effect variant, and the
            // pasture/stable modifiers carry passives.
            assert!(
                can_hold_animals(card)
                    || card
                        .effects
                        .iter()
                        .any(|e| matches!(e, CardEffect::Passive { .. })),
                "{} must implement its effect",
                card.id
            );
        }
        // The deck requires 7 cards of each kind per player; the full
        // built-in registry satisfies it, this batch alone does not.
        assert!(
            cards
                .iter()
                .filter(|card| card.kind == crate::cards::CardKind::Occupation)
                .count()
                >= 7,
            "at least seven holding occupations are implemented"
        );
        assert!(
            cards
                .iter()
                .filter(|card| card.kind == crate::cards::CardKind::MinorImprovement)
                .count()
                >= 7,
            "at least seven holding minor improvements are implemented"
        );
    }
}
