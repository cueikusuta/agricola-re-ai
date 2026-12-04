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
    pub pet: Option<Animal>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreedingPlan {
    pub births: Vec<BirthChoice>,
    #[serde(default)]
    pub before_birth: Option<AnimalRearrangement>,
}

impl BreedingPlan {
    pub fn simple(player: &Player) -> Self {
        let mut preview = player.clone();
        let mut births = Vec::new();
        for species in [Animal::Sheep, Animal::Boar, Animal::Cattle] {
            if preview.animal_count(species) < 2 {
                continue;
            }
            let location = preview
                .pastures
                .iter()
                .find(|pasture| {
                    pasture.animal == Some(species)
                        && pasture.quantity < preview.pasture_capacity(pasture)
                })
                .or_else(|| {
                    preview.pastures.iter().find(|pasture| {
                        pasture.animal.is_none()
                            && pasture.quantity < preview.pasture_capacity(pasture)
                    })
                })
                .map(|pasture| BirthDestination::Pasture(pasture.id))
                .or_else(|| {
                    preview
                        .farm
                        .iter()
                        .position(|cell| {
                            cell.stable
                                && matches!(cell.tile, Tile::Empty)
                                && cell.stable_animal.is_none()
                        })
                        .map(BirthDestination::Stable)
                })
                .unwrap_or_else(|| {
                    if preview.pet.is_none() {
                        BirthDestination::Pet
                    } else {
                        BirthDestination::Discard
                    }
                });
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
        let eligible: BTreeSet<_> = [Animal::Sheep, Animal::Boar, Animal::Cattle]
            .into_iter()
            .filter(|species| player.animal_count(*species) >= 2)
            .collect();
        let selected: BTreeSet<_> = self.births.iter().map(|birth| birth.species).collect();
        if selected != eligible || selected.len() != self.births.len() {
            return Err("one birth decision required for each breeding species".into());
        }
        let mut changed = player.clone();
        if let Some(arrange) = &self.before_birth {
            crate::engine::rearrange_animals(
                &mut changed,
                &arrange.pasture,
                &arrange.stables,
                arrange.pet,
            )?;
        }
        for birth in &self.births {
            apply_one(&mut changed, birth)?;
        }
        *player = changed;
        Ok(())
    }
}

/// Shared "special breeding" helper for the returning-home breeding cards
/// (A084 穀物飼料 Silage, C084 ライ麦飼料 Perennial Rye, D167 純血種の
/// 育成者 Pure Breeder).
///
/// These effects are explicitly NOT a breeding phase (繁殖フェイズとは
/// みなさない): the engine dispatches them at the returning-home event, so
/// they never run through the harvest's breeding phase and no
/// breeding-phase-only trigger fires for them. They are therefore also
/// excluded from `BreedingPlan::apply`, which validates one birth decision
/// for EVERY eligible species of a harvest breeding phase.
///
/// Unlike that phase, at most ONE newborn of ONE species is added here, and
/// a species is eligible only under the NORMAL breeding conditions: at
/// least 2 of that species AND free accommodation for the newborn (see
/// [`special_birth_destination`]). A species with no room is skipped rather
/// than forcing a discard, because 「収容空きあり」 is part of the shared
/// condition.
///
/// The printed cards leave the species and the newborn's destination to the
/// player; the engine resolves them deterministically — fixed species order
/// (Sheep, Boar, Cattle) with the same destination preference as
/// [`BreedingPlan::simple`] — so committed games and replays stay
/// reproducible.
///
/// Returns `true` when a newborn was placed, `false` when no species was
/// eligible.
pub fn special_breed_one(player: &mut Player) -> bool {
    let mut preview = player.clone();
    for species in [Animal::Sheep, Animal::Boar, Animal::Cattle] {
        if preview.animal_count(species) < 2 {
            continue;
        }
        let Some(destination) = special_birth_destination(&preview, species) else {
            continue; // no free accommodation: this species cannot breed here
        };
        let choice = BirthChoice {
            species,
            destination,
        };
        if apply_one(&mut preview, &choice).is_err() {
            continue;
        }
        *player = preview;
        return true;
    }
    false
}

/// Read-only eligibility scan for [`special_breed_one`]: true when at least
/// one species satisfies the normal breeding conditions (>= 2 animals of
/// the species AND free accommodation for one newborn). Shares
/// [`special_birth_destination`] with the mutating helper, so the scan can
/// never disagree with what a fire would actually do.
pub fn special_breed_available(player: &Player) -> bool {
    [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .into_iter()
        .any(|species| {
            player.animal_count(species) >= 2
                && special_birth_destination(player, species).is_some()
        })
}

/// First free accommodation for a newborn of `species`: a pasture holding
/// the same species with room, else an empty pasture with room, else an
/// empty unfenced-with-stable stable, else the house's free pet slot.
/// `None` when the newborn would have nowhere to go, which makes the
/// species ineligible for special breeding.
fn special_birth_destination(player: &Player, species: Animal) -> Option<BirthDestination> {
    player
        .pastures
        .iter()
        .find(|pasture| {
            pasture.animal == Some(species) && pasture.quantity < player.pasture_capacity(pasture)
        })
        .map(|pasture| BirthDestination::Pasture(pasture.id))
        .or_else(|| {
            player
                .pastures
                .iter()
                .find(|pasture| {
                    pasture.animal.is_none() && pasture.quantity < player.pasture_capacity(pasture)
                })
                .map(|pasture| BirthDestination::Pasture(pasture.id))
        })
        .or_else(|| {
            player
                .farm
                .iter()
                .position(|cell| {
                    cell.stable && matches!(cell.tile, Tile::Empty) && cell.stable_animal.is_none()
                })
                .map(BirthDestination::Stable)
        })
        .or_else(|| player.pet.is_none().then_some(BirthDestination::Pet))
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
    }
    Ok(())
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
                pet: None,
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
                pet: None,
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

#[cfg(test)]
mod special_breed_tests {
    use super::*;
    use crate::model::Pasture;

    fn player_with_pair_in_stables(species: Animal) -> Player {
        let mut p = Player::new(0, 0);
        p.farm[13].stable = true;
        p.farm[13].stable_animal = Some(species);
        p.farm[14].stable = true;
        p.farm[14].stable_animal = Some(species);
        p
    }

    #[test]
    fn two_animals_breed_exactly_one_newborn_into_free_space() {
        let mut p = player_with_pair_in_stables(Animal::Sheep);
        p.pet = None;
        assert!(special_breed_available(&p));
        assert!(special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        // With the pet slot now taken and both stables occupied, a second
        // fire finds no free accommodation and breeds nothing.
        assert!(!special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
    }

    #[test]
    fn a_lone_animal_is_not_a_breeding_pair() {
        let mut p = Player::new(0, 0);
        p.pet = Some(Animal::Sheep);
        assert!(!special_breed_available(&p));
        assert!(!special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 1);
    }

    #[test]
    fn no_free_accommodation_means_no_birth_at_all() {
        // Two sheep in the two stables; the pet slot is taken by a boar, so
        // the newborn has nowhere to go and the species must be ineligible.
        let mut p = player_with_pair_in_stables(Animal::Sheep);
        p.pet = Some(Animal::Boar);
        assert!(!special_breed_available(&p));
        assert!(!special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 2);
        assert_eq!(p.animal_count(Animal::Boar), 1);
    }

    #[test]
    fn free_accommodation_elsewhere_lets_the_pair_breed() {
        // The sheep pair is boxed into full stables, but the free pet slot
        // takes the newborn.
        let mut p = player_with_pair_in_stables(Animal::Sheep);
        p.pet = None;
        assert!(special_breed_available(&p));
        assert!(special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.pet, Some(Animal::Sheep));
    }

    #[test]
    fn first_eligible_species_in_fixed_order_breeds() {
        // Sheep pair in a two-cell pasture (room for four) and cattle pair in
        // an empty stable: both species are eligible, and the fixed order
        // (Sheep, Boar, Cattle) makes the sheep newborn the one that lands.
        let mut p = player_with_pair_in_stables(Animal::Cattle);
        p.farm[12].stable = true;
        p.farm[12].stable_animal = None;
        p.farm[10].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        assert!(special_breed_available(&p));
        assert!(special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.animal_count(Animal::Cattle), 2);
    }

    #[test]
    fn full_species_is_skipped_for_the_next_eligible_one() {
        // The cattle pair has no room (both stables occupied, pet slot taken);
        // the sheep pair in a two-cell pasture does, so the sheep breed.
        let mut p = player_with_pair_in_stables(Animal::Cattle);
        p.pet = Some(Animal::Boar);
        p.farm[10].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        assert!(special_breed_one(&mut p));
        assert_eq!(p.animal_count(Animal::Sheep), 3);
        assert_eq!(p.animal_count(Animal::Cattle), 2);
    }
}
