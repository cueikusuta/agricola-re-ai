//! Breeding is a decision made AFTER feeding, once per eligible species.
//! Decisions are public and replayable; the engine validates their destinations.
use crate::model::{Animal, Good, Player, Tile, FARM_CELLS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

/// Maximum number of E090 breeding-phase plows in a single harvest. A harvest
/// has exactly one breeding phase, and the printed card triggers on breeding
/// that yields 2 or more newborns in that phase, so the payment happens at
/// most once per harvest. A single species yields at most one newborn per
/// phase, so the count is not per species (resolution of U-6 in
/// `docs/vocab-design/fence-stable-livestock-six-cards.md`; sources in
/// `data/bga-card-specs/E090.json` `review.notes`).
pub const E090_MAX_PLOWS_PER_HARVEST: u32 = 1;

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
    /// in `docs/vocab-design/fence-stable-livestock-six-cards.md`): `0..=1`
    /// (see `E090_MAX_PLOWS_PER_HARVEST`), where `0` declines. Omitted from serialization while zero so legacy
    /// replays and `LOG_VERSION=5` saves stay byte-identical.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub e090_plows: u32,
}

/// Capacity used by ordinary newborn placement and its hint. Only the
/// already-integrated C089 single-stable contract extends occupied stables
/// here; the separate E012 capacity/compound contract remains unchanged.
pub(crate) fn normal_birth_stable_free_space(
    player: &Player,
    index: usize,
    species: Animal,
) -> u32 {
    let Some(cell) = player.farm.get(index) else {
        return 0;
    };
    if !cell.stable || !matches!(cell.tile, Tile::Empty) {
        return 0;
    }
    if cell.stable_animal.is_none() {
        return 1;
    }
    if !player.c089_stable_master
        || player.unfenced_stable_capacity() != 1
        || player.played_cards.iter().any(|id| id == "E012")
        || cell.stable_animal != Some(species)
    {
        return 0;
    }
    player
        .unfenced_stable_cell_capacity(index)
        .saturating_sub(1 + cell.stable_extra)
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
                    (0..preview.farm.len())
                        .find(|index| preview.unfenced_stable_free_for(*index, species) > 0)
                        .map(BirthDestination::Stable)
                })
                .unwrap_or_else(|| {
                    if preview.pet.is_none() && !preview.forbids_house_animals() {
                        BirthDestination::Pet
                    } else {
                        BirthDestination::Discard
                    }
                });
            let choice = BirthChoice {
                species,
                destination: location,
            };
            apply_normal_birth(&mut preview, &choice).expect("simple placement must be legal");
            births.push(choice);
        }
        Self {
            births,
            before_birth: None,
            e090_plows: 0,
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
            apply_normal_birth(&mut changed, birth)?;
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
        *player = changed;
        Ok(())
    }
}

/// Remove the newborn at the exact destination chosen in a breeding plan.
///
/// E134 stores a newborn after `BreedingPlan::apply`. Removing by species from
/// the first pasture/stable would be wrong when an older animal of the same
/// species is elsewhere, and card-held newborns need the card-holding removal
/// path. The destination makes that transfer a move rather than a duplication.
pub(crate) fn remove_newborn_at_destination(
    player: &mut Player,
    birth: &BirthChoice,
) -> Result<(), String> {
    let location = match &birth.destination {
        BirthDestination::Pasture(id) => crate::engine::AnimalLocation::Pasture(*id),
        BirthDestination::Stable(index) => crate::engine::AnimalLocation::Stable(*index),
        BirthDestination::Pet => crate::engine::AnimalLocation::Pet,
        BirthDestination::Card(card_id) => {
            return crate::card_animal_hold::remove_one(player, card_id, birth.species);
        }
        BirthDestination::Discard => {
            return Err("a discarded newborn cannot be stored".into());
        }
    };
    crate::action_timing_ops::remove_farm_animal_at(player, birth.species, Some(&location))
}

// Special birth calls continue to use the unchanged apply_one path.
fn apply_normal_birth(player: &mut Player, birth: &BirthChoice) -> Result<(), String> {
    if let BirthDestination::Stable(index) = birth.destination {
        if player
            .farm
            .get(index)
            .is_some_and(|cell| cell.stable_animal.is_some())
            && player.unfenced_stable_free_for(index, birth.species) > 0
        {
            player.farm[index].stable_extra += 1;
            return Ok(());
        }
    }
    apply_one(player, birth)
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
            if index >= player.farm.len() {
                return Err("invalid stable index".into());
            }
            if !player.try_place_unfenced_stable(index, birth.species) {
                return Err("unfenced stable has no compatible capacity".into());
            }
        }
        BirthDestination::Pet => {
            if player.forbids_house_animals() {
                return Err("house animals are forbidden".into());
            }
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
    fn c089_real_harvest_birth_uses_same_species_stable_capacity() {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::harvest::{FeedingPlan, SimpleHarvestDetails};
        use crate::model::{Config, Game, RoundCard, Space};

        let set = card_set_for_game(2, true);
        let mut game = (1..=2000)
            .find_map(|seed| {
                let game = Game::with_cards(
                    Config {
                        players: 2,
                        seed,
                        additional_action_space_enabled: true,
                    },
                    set.clone(),
                )
                .unwrap();
                (game.public.start_player == 0
                    && game.cards.hands[0].iter().any(|id| id == "C089")
                    && game
                        .hidden_round_deck
                        .iter()
                        .rev()
                        .take(7)
                        .any(|card| *card == RoundCard::PigMarket))
                .then_some(game)
            })
            .expect("ordinary C089 deal with Pig Market by round eight");
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        work(
            &mut game,
            0,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C089".into(),
            },
        );
        let stable = game.public.players[0]
            .farm
            .iter()
            .position(|cell| cell.stable)
            .expect("C089's paid stable from the real occupation");
        work(&mut game, 1, Space::ClayPit, Detail::None);
        for round in 2..=4 {
            assert_eq!(game.public.round, round);
            work(&mut game, 0, Space::Forest, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
        }
        assert_eq!(game.public.round, 5);
        let another_stable = game.public.players[0]
            .farm
            .iter()
            .position(|cell| !cell.stable && matches!(cell.tile, Tile::Empty))
            .unwrap();
        work(
            &mut game,
            0,
            Space::FarmExpansion,
            Detail::Build {
                rooms: vec![],
                stables: vec![another_stable],
            },
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        for round in 6..=7 {
            assert_eq!(game.public.round, round);
            work(&mut game, 0, Space::Forest, Detail::None);
            work(&mut game, 1, Space::Fishing, Detail::None);
            work(&mut game, 0, Space::DayLaborer, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
        }
        assert_eq!(game.public.round, 8);

        // Two same-species occupants leave one C089 slot; three fill it.
        // Both branches acquire animals through the real markets, and the
        // pig parents occupy the other stable and pet rather than a fixture.
        for sheep_count in [2, 3] {
            let mut branch = game.clone();
            let sheep = branch.public.animal_accumulations[&Space::SheepMarket];
            assert!(sheep >= sheep_count);
            let mut sheep_plan = AnimalPlan::discard_all(Animal::Sheep, sheep - sheep_count);
            sheep_plan.to_stables = vec![stable; sheep_count as usize];
            work(
                &mut branch,
                0,
                Space::SheepMarket,
                Detail::Animals(sheep_plan),
            );
            work(&mut branch, 1, Space::Fishing, Detail::None);
            work(&mut branch, 0, Space::DayLaborer, Detail::None);
            work(&mut branch, 1, Space::ClayPit, Detail::None);
            assert_eq!(branch.public.round, 9);
            let boars = branch.public.animal_accumulations[&Space::PigMarket];
            assert!(boars >= 2);
            let mut boar_plan = AnimalPlan::discard_all(Animal::Boar, boars - 2);
            boar_plan.to_stables = vec![another_stable];
            boar_plan.pet = true;
            work(&mut branch, 0, Space::PigMarket, Detail::Animals(boar_plan));
            work(&mut branch, 1, Space::Fishing, Detail::None);
            work(&mut branch, 0, Space::DayLaborer, Detail::None);
            let owner = &branch.public.players[0];
            assert!(owner.supply.food >= 4);
            assert_eq!(owner.animal_count(Animal::Sheep), sheep_count);
            assert_eq!(owner.animal_count(Animal::Boar), 2);
            assert_eq!(owner.farm[stable].stable_extra, sheep_count - 1);
            assert_eq!(owner.c089_enhanced_stable_cell(), Some(stable));
            let hints = crate::hints::breeding_hints(owner);
            let stable_hint = |species, cell| {
                hints
                    .eligible
                    .iter()
                    .find(|hint| hint.species == species)
                    .unwrap()
                    .destinations
                    .iter()
                    .find(|hint| hint.destination == BirthDestination::Stable(cell))
                    .map(|hint| hint.free_space)
            };
            assert_eq!(
                stable_hint(Animal::Sheep, stable),
                (sheep_count == 2).then_some(1)
            );
            assert_eq!(stable_hint(Animal::Boar, stable), None);
            assert_eq!(stable_hint(Animal::Boar, another_stable), None);
            let simple = BreedingPlan::simple(owner);
            let sheep_birth = simple
                .births
                .iter()
                .find(|birth| birth.species == Animal::Sheep)
                .unwrap();
            assert_eq!(
                sheep_birth.destination,
                if sheep_count == 2 {
                    BirthDestination::Stable(stable)
                } else {
                    BirthDestination::Discard
                }
            );

            let last = Action {
                space: Space::ClayPit,
                detail: Detail::None,
            };
            let plan = |sheep_destination, boar_destination| {
                vec![
                    BreedingPlan {
                        births: vec![
                            BirthChoice {
                                species: Animal::Sheep,
                                destination: sheep_destination,
                            },
                            BirthChoice {
                                species: Animal::Boar,
                                destination: boar_destination,
                            },
                        ],
                        before_birth: None,
                        e090_plows: 0,
                    },
                    BreedingPlan::simple(&branch.public.players[1]),
                ]
            };
            let mut invalid = branch.clone();
            let saved = invalid.save_json().unwrap();
            assert!(invalid
                .apply_with_plans(
                    last.clone(),
                    Some(vec![FeedingPlan::default(); 2]),
                    Some(plan(
                        BirthDestination::Discard,
                        BirthDestination::Stable(stable)
                    )),
                    &SimpleHarvestDetails,
                )
                .is_err());
            assert_eq!(invalid.save_json().unwrap(), saved);
            if sheep_count == 3 {
                assert!(invalid
                    .apply_with_plans(
                        last.clone(),
                        Some(vec![FeedingPlan::default(); 2]),
                        Some(plan(
                            BirthDestination::Stable(stable),
                            BirthDestination::Discard
                        )),
                        &SimpleHarvestDetails,
                    )
                    .is_err());
                assert_eq!(invalid.save_json().unwrap(), saved);
            }
            let breeding = plan(
                if sheep_count == 2 {
                    BirthDestination::Stable(stable)
                } else {
                    BirthDestination::Discard
                },
                BirthDestination::Discard,
            );
            branch
                .apply_with_plans(
                    last,
                    Some(vec![FeedingPlan::default(); 2]),
                    Some(breeding),
                    &SimpleHarvestDetails,
                )
                .unwrap();
            assert_eq!(branch.public.round, 10);
            let owner = &branch.public.players[0];
            assert_eq!(owner.animal_count(Animal::Sheep), 3);
            assert_eq!(owner.animal_count(Animal::Boar), 2);
            assert_eq!(owner.farm[stable].stable_animal, Some(Animal::Sheep));
            assert_eq!(owner.farm[stable].stable_extra, 2);
            assert_eq!(owner.farm[another_stable].stable_animal, Some(Animal::Boar));
            assert_eq!(owner.farm[another_stable].stable_extra, 0);
            assert_eq!(owner.pet, Some(Animal::Boar));
            let loaded = Game::load_json(&branch.save_json().unwrap()).unwrap();
            assert_eq!(loaded.state_hash(), branch.state_hash());
            assert_eq!(loaded.public, branch.public);
        }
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
        };
        assert!(invalid.apply(&mut p).is_err());
        assert_eq!(p, before);
        assert!(BreedingPlan {
            births: vec![],
            before_birth: None,
            e090_plows: 0,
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
pub(crate) fn special_breed_eligible_species(player: &Player) -> Vec<Animal> {
    const ORDER: [Animal; 3] = [Animal::Sheep, Animal::Boar, Animal::Cattle];
    ORDER
        .into_iter()
        .filter(|species| special_breed_destination(player, *species).is_some())
        .collect()
}

fn special_breed_destination(player: &Player, species: Animal) -> Option<BirthDestination> {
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
    if let Some(index) = player.farm.iter().enumerate().find_map(|(index, cell)| {
        (cell.stable
            && matches!(cell.tile, Tile::Empty)
            && player.unfenced_stable_free_for(index, species) > 0)
            .then_some(index)
    }) {
        return Some(BirthDestination::Stable(index));
    }
    if player.pet.is_none() {
        return Some(BirthDestination::Pet);
    }
    None
}

/// Pay `grain` (from the supply first, then own grain fields when
/// `allow_field_grain`) and breed exactly `species` when it is eligible.
pub(crate) fn special_breed_species(
    player: &mut Player,
    grain: u32,
    allow_field_grain: bool,
    species: Animal,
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
    let destination = special_breed_destination(player, species)?;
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

pub(crate) fn special_breed_one(
    player: &mut Player,
    grain: u32,
    allow_field_grain: bool,
) -> Option<Animal> {
    const ORDER: [Animal; 3] = [Animal::Sheep, Animal::Boar, Animal::Cattle];
    ORDER
        .into_iter()
        .find_map(|species| special_breed_species(player, grain, allow_field_grain, species))
}
