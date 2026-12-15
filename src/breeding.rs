//! Breeding is a decision made AFTER feeding, once per eligible species.
//! Decisions are public and replayable; the engine validates their destinations.
use crate::model::{Animal, Player, Tile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BirthDestination {
    Pasture(u8),
    Stable(usize),
    Pet,
    Discard,
    /// Place the newborn on a card holding space (identified by the card's id).
    Card(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BirthChoice {
    pub species: Animal,
    pub destination: BirthDestination,
}

/// Optional legal rearrangement of existing animals after feeding and
/// before breeding. This is not a second worker action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimalRearrangement {
    pub pasture: Vec<(u8, Option<Animal>, u32)>,
    pub stables: Vec<(usize, Animal)>,
    #[serde(default)]
    pub stable_extras: Vec<(usize, u32)>,
    pub pet: Option<Animal>,
    /// Final animal list of every card holding space (`card_animal_hold`).
    #[serde(default)]
    pub cards: Vec<crate::engine::CardAnimalState>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreedingPlan {
    pub births: Vec<BirthChoice>,
    #[serde(default)]
    pub before_birth: Option<AnimalRearrangement>,
}

/// Destination search shared by [`BreedingPlan::simple`] and the special-breed
/// helper [`breed_one_species_of_pair`]: a same-species pasture with room,
/// else an empty pasture with room, else an empty unfenced stable, else the
/// house pet slot. `None` means the newborn has nowhere legal to go —
/// `BreedingPlan::simple` falls back to `BirthDestination::Discard` for its
/// every-species contract, while the special-breed helper declines to breed.
fn birth_destination_for(player: &Player, species: Animal) -> Option<BirthDestination> {
    player
        .pastures
        .iter()
        .find(|pasture| {
            pasture.animal == Some(species) && pasture.quantity < player.pasture_capacity(pasture)
        })
        .or_else(|| {
            player.pastures.iter().find(|pasture| {
                pasture.animal.is_none() && pasture.quantity < player.pasture_capacity(pasture)
            })
        })
        .map(|pasture| BirthDestination::Pasture(pasture.id))
        .or_else(|| {
            player
                .farm
                .iter()
                .position(|cell| {
                    cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none()
                })
                .map(BirthDestination::Stable)
        })
        .or_else(|| {
            if player.pet.is_none() {
                Some(BirthDestination::Pet)
            } else {
                None
            }
        })
}

/// Shared special-breed helper for the non-harvest breeding cards
/// (A084 子羊の贈り物 / C084 ライ麦飼料 / D167 純血種の育成者, BGA vocabulary
/// `operation: other` kind `breed_animal` with `exact_types_count: 1` and
/// `counts_as_breeding_phase: false`).
///
/// Breeds exactly ONE species under the normal breeding conditions — the
/// owner keeps 2+ animals of the species AND a destination (same-species
/// pasture with room, empty pasture with room, empty unfenced stable, or the
/// house pet slot) can hold the newborn. Species selection follows the fixed
/// order Sheep -> Boar -> Cattle (the same deterministic order
/// [`BreedingPlan::simple`] uses): the headless engine has no player-decision
/// channel at the end-of-round sites, so "choose one species" resolves to the
/// first qualifying one. Returns whether a birth was applied.
///
/// This is NOT a breeding phase: callers resolve it outside `Game::harvest`
/// and must never fire breeding-phase triggers for the birth. A newborn is
/// still an animal acquisition, so callers re-run
/// `card_events::award_animal_acquisition_bonuses` after a successful birth —
/// the same contract the harvest's breeding births follow.
pub fn breed_one_species_of_pair(player: &mut Player) -> bool {
    for species in [Animal::Sheep, Animal::Boar, Animal::Cattle] {
        if player.animal_count(species) < 2 {
            continue;
        }
        if let Some(destination) = birth_destination_for(player, species) {
            let choice = BirthChoice {
                species,
                destination,
            };
            apply_one(player, &choice).expect("pre-checked birth destination must apply");
            return true;
        }
    }
    false
}

impl BreedingPlan {
    pub fn simple(player: &Player) -> Self {
        let mut preview = player.clone();
        let mut births = Vec::new();
        for species in [Animal::Sheep, Animal::Boar, Animal::Cattle] {
            let threshold = if species == Animal::Sheep {
                player.sheep_breeding_threshold()
            } else {
                2
            };
            if preview.animal_count(species) < threshold {
                continue;
            }
            // `simple` must produce one birth per qualifying species even when
            // nothing can hold the newborn, so the no-destination case falls
            // back to `Discard` (the newborn returns to supply).
            let location =
                birth_destination_for(&preview, species).unwrap_or(BirthDestination::Discard);
            let choice = BirthChoice {
                species,
                destination: location,
            };
            apply_one(&mut preview, &choice).expect("simple placement must be legal");
            births.push(choice);
        }
        Self {
            births,
            before_birth: None,
        }
    }

    pub fn apply(&self, player: &mut Player) -> Result<(), String> {
        // E084 ドリーの母 lowers the sheep threshold from 2 to 1; other
        // species keep the base rule.
        let threshold = |species: Animal| {
            if species == Animal::Sheep {
                player.sheep_breeding_threshold()
            } else {
                2
            }
        };
        let eligible: BTreeSet<_> = [Animal::Sheep, Animal::Boar, Animal::Cattle]
            .into_iter()
            .filter(|species| player.animal_count(*species) >= threshold(*species))
            .collect();
        let selected: BTreeSet<_> = self.births.iter().map(|birth| birth.species).collect();
        if selected != eligible || selected.len() != self.births.len() {
            return Err("one birth decision required for each breeding species".into());
        }
        let mut changed = player.clone();
        if let Some(arrange) = &self.before_birth {
            // Definitions are only needed to re-check a card holding's
            // capacity; a cardless rearrangement never touches that path.
            let definitions = if arrange.cards.is_empty() {
                Vec::new()
            } else {
                crate::cards::card_set_full_catalog().definitions
            };
            crate::engine::rearrange_animals(
                &mut changed,
                &arrange.pasture,
                &arrange.stables,
                &arrange.stable_extras,
                arrange.pet,
                &arrange.cards,
                &definitions,
            )?;
        }
        for birth in &self.births {
            apply_one(&mut changed, birth)?;
        }
        *player = changed;
        Ok(())
    }
}

fn apply_one(player: &mut Player, birth: &BirthChoice) -> Result<(), String> {
    match birth.destination {
        BirthDestination::Pasture(id) => {
            let index = player
                .pastures
                .iter()
                .position(|p| p.id == id)
                .ok_or("birth pasture not found")?;
            let pasture = &player.pastures[index];
            if pasture.animal.is_some() && pasture.animal != Some(birth.species) {
                return Err("different species cannot share a pasture".into());
            }
            if pasture.quantity >= player.pasture_capacity(pasture) {
                return Err("birth exceeds pasture capacity".into());
            }
            let target = &mut player.pastures[index];
            target.quantity += 1;
            target.animal = Some(birth.species);
        }
        BirthDestination::Stable(index) => {
            let cell = player.farm.get_mut(index).ok_or("invalid stable index")?;
            if !cell.stable || !matches!(cell.tile, Tile::Empty) || cell.stable_animal.is_some() {
                return Err("unfenced stable is not empty".into());
            }
            cell.stable_animal = Some(birth.species);
        }
        BirthDestination::Pet => {
            if player.pet.is_some() {
                return Err("house already contains a pet".into());
            }
            player.pet = Some(birth.species);
        }
        BirthDestination::Discard => {
            // The newborn is returned to supply, never turned into food here.
        }
        BirthDestination::Card(ref card_id) => {
            let definitions = crate::cards::card_set_full_catalog().definitions;
            crate::card_animal_hold::place(player, card_id, birth.species, &definitions)
                .map_err(|e| format!("cannot place newborn on card {card_id}: {e}"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod special_breed_helper_tests {
    use super::*;
    use crate::model::{Pasture, Player, Tile};

    /// A player with a `cells.len()`-cell pasture (capacity `2 *
    /// cells.len()`) holding `n` of `species`.
    fn herd(species: Animal, n: u32, cells: Vec<usize>, pasture_id: u8) -> Player {
        let mut p = Player::new(0, 0);
        for &cell in &cells {
            p.farm[cell].tile = Tile::Pasture { id: pasture_id };
        }
        p.pastures.push(Pasture {
            id: pasture_id,
            cells,
            animal: Some(species),
            quantity: n,
        });
        p
    }

    #[test]
    fn breeds_exactly_one_newborn_for_a_qualifying_species() {
        let mut p = herd(Animal::Sheep, 2, vec![2, 3], 0);
        assert!(breed_one_species_of_pair(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.pastures[0].quantity, 3);
    }

    #[test]
    fn breeds_exactly_one_species_even_when_two_qualify() {
        // Both sheep and boar keep pairs with room: the fixed order heads
        // with sheep, and only ONE species breeds per call.
        let mut p = herd(Animal::Sheep, 2, vec![2, 3], 0);
        for &cell in &[6, 7] {
            p.farm[cell].tile = Tile::Pasture { id: 1 };
        }
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![6, 7],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        assert!(breed_one_species_of_pair(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.animal_count(Animal::Boar), 2, "boar must not also breed");
    }

    #[test]
    fn declines_below_a_pair() {
        let mut p = herd(Animal::Sheep, 1, vec![2, 3], 0);
        assert!(!breed_one_species_of_pair(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 1);
    }

    #[test]
    fn declines_when_nothing_can_hold_the_newborn() {
        // Full pasture, no stable, house slot occupied by a boar (so the
        // sheep head count stays pasture-only): no room, no birth.
        let mut p = herd(Animal::Sheep, 4, vec![2, 3], 0);
        p.pet = Some(Animal::Boar);
        assert!(!breed_one_species_of_pair(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 4);
        assert_eq!(p.pet, Some(Animal::Boar));
    }

    #[test]
    fn home_slot_is_a_legal_destination() {
        // Full pasture with a free house slot: the newborn goes home.
        let mut p = herd(Animal::Sheep, 4, vec![2, 3], 0);
        assert!(breed_one_species_of_pair(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 5);
        assert_eq!(p.pet, Some(Animal::Sheep));
    }

    #[test]
    fn prefers_the_same_species_pasture_over_an_empty_one() {
        // A full same-species pasture plus an empty pasture with room: the
        // helper finds the empty pasture (the simple order's second leg).
        let mut p = herd(Animal::Sheep, 4, vec![2, 3], 0);
        p.farm[8].tile = Tile::Pasture { id: 1 };
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![8],
            animal: None,
            quantity: 0,
        });
        assert!(breed_one_species_of_pair(&mut p));
        assert_eq!(p.pastures[1].animal, Some(Animal::Sheep));
        assert_eq!(p.pastures[1].quantity, 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Pasture, Player, Tile};

    fn two_species() -> Player {
        let mut p = Player::new(0, 0);
        p.pet = Some(Animal::Sheep);
        p.farm[13].stable = true;
        p.farm[13].stable_animal = Some(Animal::Sheep);
        p.farm[14].stable = true;
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![12],
            animal: Some(Animal::Boar),
            quantity: 2,
        });
        p.farm[12].tile = Tile::Pasture { id: 0 };
        p
    }

    #[test]
    fn birth_locations_are_policy_choices_not_fixed_priority() {
        let mut p = two_species();
        let custom = BreedingPlan {
            births: vec![
                BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Stable(14),
                },
                BirthChoice {
                    species: Animal::Boar,
                    destination: BirthDestination::Discard,
                },
            ],
            before_birth: None,
        };
        custom.apply(&mut p).unwrap();
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.animal_count(Animal::Boar), 2);
        assert_eq!(p.farm[14].stable_animal, Some(Animal::Sheep));
    }

    #[test]
    fn illegal_birth_choices_are_atomic() {
        let mut p = two_species();
        let before = p.clone();
        let invalid = BreedingPlan {
            births: vec![
                BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Pasture(0),
                },
                BirthChoice {
                    species: Animal::Boar,
                    destination: BirthDestination::Discard,
                },
            ],
            before_birth: None,
        };
        assert!(invalid.apply(&mut p).is_err());
        assert_eq!(p, before);
        assert!(BreedingPlan {
            births: vec![],
            before_birth: None,
        }
        .apply(&mut p)
        .is_err());
        assert!(BreedingPlan {
            births: vec![
                BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Discard
                },
                BirthChoice {
                    species: Animal::Sheep,
                    destination: BirthDestination::Discard
                },
            ],
            before_birth: None,
        }
        .apply(&mut p)
        .is_err());
        assert_eq!(p, before);
    }
}

#[cfg(test)]
mod animal_relocation_before_birth {
    use super::*;

    #[test]
    fn can_move_a_parent_to_make_room_for_a_newborn() {
        let mut player = Player::new(0, 0);
        player.pet = Some(Animal::Sheep);
        player.farm[14].stable = true;
        player.farm[14].stable_animal = Some(Animal::Sheep);
        player.farm[13].tile = Tile::Pasture { id: 0 };
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![13],
            animal: None,
            quantity: 0,
        });
        let plan = BreedingPlan {
            before_birth: Some(AnimalRearrangement {
                pasture: vec![(0, Some(Animal::Sheep), 1)],
                stables: vec![(14, Animal::Sheep)],
                stable_extras: vec![],
                pet: None,
                cards: vec![],
            }),
            births: vec![BirthChoice {
                species: Animal::Sheep,
                destination: BirthDestination::Pet,
            }],
        };
        plan.apply(&mut player).unwrap();
        assert_eq!(player.animal_count(Animal::Sheep), 3);
        assert_eq!(player.pastures[0].quantity, 1);
        assert_eq!(player.pet, Some(Animal::Sheep));
    }

    #[test]
    fn illegal_parent_rearrangement_is_atomic() {
        let mut player = Player::new(0, 0);
        player.pet = Some(Animal::Sheep);
        player.farm[14].stable = true;
        player.farm[14].stable_animal = Some(Animal::Sheep);
        let before = player.clone();
        let plan = BreedingPlan {
            before_birth: Some(AnimalRearrangement {
                pasture: vec![],
                stables: vec![],
                stable_extras: vec![],
                pet: None,
                cards: vec![],
            }),
            births: vec![BirthChoice {
                species: Animal::Sheep,
                destination: BirthDestination::Discard,
            }],
        };
        assert!(plan.apply(&mut player).is_err());
        assert_eq!(player, before);
    }

    #[test]
    fn old_breeding_plan_json_defaults_to_no_pre_birth_rearrangement() {
        let original = BreedingPlan {
            births: vec![],
            before_birth: None,
        };
        let mut value = serde_json::to_value(original).unwrap();
        value.as_object_mut().unwrap().remove("before_birth");
        let restored: BreedingPlan = serde_json::from_value(value).unwrap();
        assert_eq!(restored.before_birth, None);
    }
}

/// 特別繁殖 (special breeding) shared by the A084 / C084 / D167 family
/// (spec trigger `returning_home_phase`, condition `round_has_no_harvest`):
/// the owner may pay `grain` grain to breed exactly one animal species once
/// per call. This is NOT a breeding phase: nothing here reads or triggers
/// breeding-phase logic, and at most one species is selected.
///
/// Eligibility mirrors the normal breeding conditions the printed cards
/// refer to: at least 2 animals of the species AND room for one more
/// newborn somewhere (same-species pasture with free capacity, an empty
/// pasture with capacity, a free stable, or a free pet slot). Species are
/// considered in the fixed engine order sheep -> boar -> cattle; the first
/// eligible one breeds.
///
/// `grain` is paid from the supply first. When `allow_field_grain` is set
/// (A084 穀物飼料: the printed text allows spending grain standing in the
/// fields), any shortfall is deducted from grain fields in farm order.
/// C084 ライ麦飼料 and D167 純血種の育成者 do not allow field grain.
///
/// Returns the species bred, or `None` when the owner cannot pay or no
/// species is eligible (nothing is paid in that case).
pub(crate) fn special_breed_one(
    player: &mut Player,
    grain: u32,
    allow_field_grain: bool,
) -> Option<Animal> {
    let field_grain: u32 = player
        .farm
        .iter()
        .map(|cell| match cell.tile {
            Tile::Field {
                crop: Some(crate::model::Crop::Grain),
                remaining,
            } => u32::from(remaining),
            _ => 0,
        })
        .sum();
    let affordable = player.supply.grain + if allow_field_grain { field_grain } else { 0 };
    if affordable < grain {
        return None;
    }
    let destination_for = |species: Animal| -> Option<BirthDestination> {
        if player.animal_count(species) < 2 {
            return None;
        }
        if let Some(pasture) = player
            .pastures
            .iter()
            .find(|p| p.animal == Some(species) && p.quantity < player.pasture_capacity(p))
        {
            return Some(BirthDestination::Pasture(pasture.id));
        }
        if let Some(pasture) = player
            .pastures
            .iter()
            .find(|p| p.animal.is_none() && p.quantity < player.pasture_capacity(p))
        {
            return Some(BirthDestination::Pasture(pasture.id));
        }
        if let Some(index) = player.farm.iter().position(|cell| {
            cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none()
        }) {
            return Some(BirthDestination::Stable(index));
        }
        if player.pet.is_none() {
            return Some(BirthDestination::Pet);
        }
        None
    };
    const ORDER: [Animal; 3] = [Animal::Sheep, Animal::Boar, Animal::Cattle];
    let (species, destination) = ORDER
        .into_iter()
        .find_map(|species| destination_for(species).map(|dest| (species, dest)))?;
    if grain > 0 {
        let from_supply = player.supply.grain.min(grain);
        player.supply.grain -= from_supply;
        let mut remaining = grain - from_supply;
        for cell in player.farm.iter_mut() {
            if remaining == 0 {
                break;
            }
            if let Tile::Field {
                crop: Some(crate::model::Crop::Grain),
                remaining: field_remaining,
            } = &mut cell.tile
            {
                let take = (*field_remaining as u32).min(remaining);
                *field_remaining -= take as u8;
                if *field_remaining == 0 {
                    cell.tile = Tile::Field {
                        crop: None,
                        remaining: 0,
                    };
                }
                remaining -= take;
            }
        }
        debug_assert_eq!(remaining, 0, "field grain was pre-counted");
    }
    apply_one(
        player,
        &BirthChoice {
            species,
            destination,
        },
    )
    .ok()?;
    Some(species)
}
