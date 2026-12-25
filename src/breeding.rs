//! Breeding is a decision made AFTER feeding, once per eligible species.
//! Decisions are public and replayable; the engine validates their destinations.
use crate::model::{Animal, Good, Player, Tile, FARM_CELLS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Maximum number of E090 breeding-phase plows in a single harvest (up to 3
/// breeding species: sheep, boar, cattle; `D-5` in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`).
pub const E090_MAX_PLOWS_PER_HARVEST: u32 = 3;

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
    /// Optional breeding-phase plow count for E090 Fertilizer Collector (`D-5`
    /// in `docs/vocab-design/fence-stable-livestock-six-cards.md`): `0..=3`,
    /// where `0` declines. Omitted from serialization while zero so legacy
    /// replays and `LOG_VERSION=5` saves stay byte-identical.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub e090_plows: u32,
    /// Optional breeding-phase sow grants for D115 飼い葉の栽培人: for each
    /// accommodated newborn actually gained (`births` whose destination is
    /// not `Discard`) the owner may sow 1 crop onto exactly 1 empty plowed
    /// field under normal sow rules (`engine::sow` pays the 1 grain or
    /// vegetable seed from the personal supply and places the standard
    /// 3-grain / 2-vegetable stack). The empty-plowed-field check runs on
    /// the board AFTER births and E090 plows, so a field E090 plowed in the
    /// same breeding phase is a legal target (B072 pasture cells and E072
    /// card-field slots stay excluded). One entry = one sow (one field);
    /// discarded newborns grant nothing (Official Rules 2016 p.9, BGA bug
    /// #56462). Omitted from serialization while empty so legacy replays and
    /// `LOG_VERSION=5` saves stay byte-identical.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub d115_sows: Vec<crate::engine::Plant>,
}

impl BreedingPlan {
    /// Predicate `offspring_at_least{n}` (`D-7`): returns `true` iff this
    /// breeding plan applies at least `min_offspring` births across all species.
    pub fn offspring_at_least(&self, min_offspring: usize) -> bool {
        self.births.len() >= min_offspring
    }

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
            e090_plows: 0,
            d115_sows: Vec::new(),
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
        if self.e090_plows > E090_MAX_PLOWS_PER_HARVEST {
            return Err("e090_plows exceeds per-harvest maximum".into());
        }
        if self.e090_plows > 0 && !player.played_cards.iter().any(|id| id == "E090") {
            return Err("e090_plows requires E090 (肥料収集家) to be played".into());
        }
        if self.e090_plows > 0 && !self.offspring_at_least(2) {
            return Err("e090_plows requires at least 2 breeding offspring".into());
        }
        if !self.d115_sows.is_empty() {
            if !player.played_cards.iter().any(|id| id == "D115") {
                return Err("d115_sows requires D115 (飼い葉の栽培人) to be played".into());
            }
            // 「得た家畜の子」: only accommodated newborns actually obtained
            // count; discarded newborns grant no sow (Official Rules 2016
            // p.9, BGA bug #56462).
            let gained_newborns = self
                .births
                .iter()
                .filter(|birth| !matches!(birth.destination, BirthDestination::Discard))
                .count();
            if self.d115_sows.len() > gained_newborns {
                return Err("d115_sows exceeds the accommodated newborn animals gained".into());
            }
        }
        let mut changed = player.clone();
        if let Some(arrange) = &self.before_birth {
            // Definitions are only needed to re-check a card holding's
            // capacity; a cardless rearrangement never touches that path.
            let definitions: &[crate::cards::CardDefinition] = if arrange.cards.is_empty() {
                &[]
            } else {
                &crate::cards::card_set_full_catalog_ref().definitions
            };
            crate::engine::rearrange_animals(
                &mut changed,
                &arrange.pasture,
                &arrange.stables,
                &arrange.stable_extras,
                arrange.pet,
                &arrange.cards,
                definitions,
            )?;
        }
        for birth in &self.births {
            apply_one(&mut changed, birth)?;
        }
        for _ in 0..self.e090_plows {
            changed.supply.pay(Good::Food, 1)?;
            let mut plowed = false;
            for site in 0..FARM_CELLS {
                if crate::engine::plow_at(&mut changed, site, true).is_ok() {
                    plowed = true;
                    break;
                }
            }
            if !plowed {
                return Err("no valid field spot for e090 plow".into());
            }
        }
        // D115 飼い葉の栽培人: the sows land after births and E090 plows, so
        // the「畑ちょうど1」empty-plowed-field check runs on the post-plow
        // board (`changed`), not the phase-start farm: a field E090 plowed in
        // this same breeding phase is a legal target. The check still
        // rejects B072 pasture cells and E072 card-field slots (they hold no
        // home-farm plowed field). `engine::sow` re-checks emptiness, pays 1
        // seed per sow and places the standard 3-grain / 2-vegetable stack;
        // a failure aborts before `*player = changed`, keeping the whole
        // plan atomic.
        for sow in &self.d115_sows {
            if sow.cell >= FARM_CELLS
                || !matches!(
                    changed.farm[sow.cell].tile,
                    Tile::Field {
                        crop: None,
                        remaining: 0
                    }
                )
            {
                return Err("d115_sow needs exactly 1 empty plowed field".into());
            }
        }
        if !self.d115_sows.is_empty() {
            crate::engine::sow(&mut changed, &self.d115_sows)?;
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
            let definitions = &crate::cards::card_set_full_catalog_ref().definitions;
            crate::card_animal_hold::place(player, card_id, birth.species, definitions)
                .map_err(|e| format!("cannot place newborn on card {card_id}: {e}"))?;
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
            e090_plows: 0,
            d115_sows: Vec::new(),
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
            e090_plows: 0,
            d115_sows: Vec::new(),
        };
        assert!(invalid.apply(&mut p).is_err());
        assert_eq!(p, before);
        assert!(BreedingPlan {
            births: vec![],
            before_birth: None,
            e090_plows: 0,
            d115_sows: Vec::new(),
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
            e090_plows: 0,
            d115_sows: Vec::new(),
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
            e090_plows: 0,
            d115_sows: Vec::new(),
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
            e090_plows: 0,
            d115_sows: Vec::new(),
        };
        assert!(plan.apply(&mut player).is_err());
        assert_eq!(player, before);
    }

    #[test]
    fn old_breeding_plan_json_defaults_to_no_pre_birth_rearrangement() {
        let original = BreedingPlan {
            births: vec![],
            before_birth: None,
            e090_plows: 0,
            d115_sows: Vec::new(),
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
