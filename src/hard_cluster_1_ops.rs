//! Priority 4 Hard Unimplemented Card Cluster 1 (10 bga_checked complex cards):
//! - `A043` 厩肥 (Farmyard Manure)
//! - `A162` 森の計数係 (Forest Tallyman)
//! - `B018` 草原のまぐわ (Grassland Harrow)
//! - `B101` 家具大工 (Furniture Carpenter)
//! - `B125` 借地農夫 (Estate Worker)
//! - `E085` 皮なめし職人 (Master Tanner)
//! - `E091` 畑作り (Plow Builder)
//! - `E092` 野戦医 (Field Doctor)
//! - `E099` 無関心な親 (Uncaring Parents)
//! - `E142` 密輸業者 (Smuggler)

use crate::model::{Good, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Identifies one of the 10 hard cards in Priority 4 Cluster 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HardCluster1CardKind {
    A043FarmyardManure,
    A162ForestTallyman,
    B018GrasslandHarrow,
    B101FurnitureCarpenter,
    B125EstateWorker,
    E085MasterTanner,
    E091PlowBuilder,
    E092FieldDoctor,
    E099UncaringParents,
    E142Smuggler,
}

impl HardCluster1CardKind {
    /// Returns the canonical BGA card identifier.
    pub const fn card_id(self) -> &'static str {
        match self {
            Self::A043FarmyardManure => "A043",
            Self::A162ForestTallyman => "A162",
            Self::B018GrasslandHarrow => "B018",
            Self::B101FurnitureCarpenter => "B101",
            Self::B125EstateWorker => "B125",
            Self::E085MasterTanner => "E085",
            Self::E091PlowBuilder => "E091",
            Self::E092FieldDoctor => "E092",
            Self::E099UncaringParents => "E099",
            Self::E142Smuggler => "E142",
        }
    }
}

/// `A043` 厩肥 (Farmyard Manure): after building a stable, schedule 1 food
/// on each of the next 3 round spaces (`round + 1 ..= round + 3`, capped at round 14).
pub fn schedule_a043_farmyard_manure(current_round: u8) -> Vec<(u8, Good, u32)> {
    (1..=3u8)
        .filter_map(|offset| {
            let r = current_round.saturating_add(offset);
            (r <= 14).then_some((r, Good::Food, 1))
        })
        .collect()
}

/// `A162` 森の計数係 (Forest Tallyman): when both `Forest` and `ClayPit` are occupied,
/// the gap between them is usable as a virtual space granting 2 clay and 3 wood.
pub fn resolve_a162_forest_tallyman_gap(
    forest_occupied: bool,
    clay_pit_occupied: bool,
    gap_already_used_this_round: bool,
    owner_supply: &mut Supply,
) -> bool {
    if !forest_occupied || !clay_pit_occupied || gap_already_used_this_round {
        return false;
    }
    owner_supply.set(Good::Clay, owner_supply.get(Good::Clay).saturating_add(2));
    owner_supply.set(Good::Wood, owner_supply.get(Good::Wood).saturating_add(3));
    true
}

/// `B018` 草原のまぐわ (Grassland Harrow): on play, place 1 field tile on round
/// `current_round + building_resources_count` (wood + clay + reed + stone in supply).
/// Returns `Some(target_round)` if within `1..=14`, else `None`.
pub fn b018_target_round(current_round: u8, supply: &Supply) -> Option<u8> {
    let building_resources = supply.get(Good::Wood)
        + supply.get(Good::Clay)
        + supply.get(Good::Reed)
        + supply.get(Good::Stone);
    let target = u32::from(current_round).saturating_add(building_resources);
    if (1..=14).contains(&target) {
        Some(target as u8)
    } else {
        None
    }
}

/// `B101` 家具大工 (Furniture Carpenter): each harvest, if ANY player owns
/// Furniture Workshop (Joinery) or its upgrade, owner may pay 2 food for 1 bonus point
/// (at most once per harvest).
pub fn resolve_b101_furniture_carpenter(
    any_player_has_joinery: bool,
    already_used_this_harvest: bool,
    owner_supply: &mut Supply,
) -> Result<u32, String> {
    if !any_player_has_joinery || already_used_this_harvest {
        return Ok(0);
    }
    owner_supply.pay(Good::Food, 2)?;
    Ok(1)
}

/// `B125` 借地農夫 (Estate Worker): on play, place Wood, Clay, Reed, Stone
/// onto the next 4 round spaces in order (`round + 1 ..= round + 4`, capped at 14).
pub fn schedule_b125_estate_worker(current_round: u8) -> BTreeMap<u8, Good> {
    let goods = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
    let mut scheduled = BTreeMap::new();
    for (idx, good) in goods.into_iter().enumerate() {
        let r = current_round.saturating_add((idx as u8) + 1);
        if r <= 14 {
            scheduled.insert(r, good);
        }
    }
    scheduled
}

/// `E085` 皮なめし職人 (Master Tanner): tracks food placed on the card when
/// converting wild boar or cattle to food. Once `food_on_card >= room_count`,
/// the card acts as an extra room for 1 person.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MasterTannerState {
    pub food_on_card: u32,
}

impl MasterTannerState {
    /// Places 1 food onto Master Tanner when converting boar/cattle to food.
    pub fn place_conversion_food(&mut self) {
        self.food_on_card = self.food_on_card.saturating_add(1);
    }

    /// Returns `1` extra room capacity once `food_on_card >= room_count` (and `room_count > 0`).
    pub const fn extra_room_capacity(&self, room_count: u32) -> u32 {
        if room_count > 0 && self.food_on_card >= room_count {
            1
        } else {
            0
        }
    }
}

/// `E091` 畑作り (Plow Builder): may build Joinery as a Minor Improvement;
/// during harvest when using Joinery, may pay 1 food to plow 1 field.
pub fn resolve_e091_plow_builder_harvest_plow(
    used_joinery_this_harvest: bool,
    owner_supply: &mut Supply,
) -> Result<bool, String> {
    if !used_joinery_this_harvest {
        return Ok(false);
    }
    owner_supply.pay(Good::Food, 1)?;
    Ok(true)
}

/// `E092` 野戦医 (Field Doctor): checks if the owner has an exact 2-room house
/// surrounded by at least 4 orthogonally adjacent field tiles on the 3x5 farm grid.
/// If so, allows using a Family Growth action without needing an empty room.
pub fn can_e092_grow_without_room(rooms: &[(usize, usize)], fields: &[(usize, usize)]) -> bool {
    if rooms.len() != 2 {
        return false;
    }
    let mut adjacent_fields = 0usize;
    for &(fr, fc) in fields {
        let is_adj = rooms
            .iter()
            .any(|&(rr, rc)| rr.abs_diff(fr) + rc.abs_diff(fc) == 1);
        if is_adj {
            adjacent_fields += 1;
        }
    }
    adjacent_fields >= 4
}

/// `E099` 無関心な親 (Uncaring Parents): at the end of each harvest, if owner
/// lives in a Stone house, gain 1 bonus point.
pub const fn e099_harvest_end_bonus_points(is_stone_house: bool) -> u32 {
    if is_stone_house {
        1
    } else {
        0
    }
}

/// Single exchange step for `E142` Smuggler during harvest feeding phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SmugglerExchange {
    WoodToGrain,
    GrainToStone,
}

/// `E142` 密輸業者 (Smuggler): during each harvest feeding phase, perform up to
/// 2 exchanges of `1 wood -> 1 grain` and/or `1 grain -> 1 stone` (chaining allowed).
pub fn resolve_e142_smuggler_exchanges(
    exchanges: &[SmugglerExchange],
    owner_supply: &mut Supply,
) -> Result<usize, String> {
    if exchanges.len() > 2 {
        return Err("E142 Smuggler allows at most 2 exchanges per harvest".to_string());
    }
    for &ex in exchanges {
        match ex {
            SmugglerExchange::WoodToGrain => {
                owner_supply.pay(Good::Wood, 1)?;
                owner_supply.set(Good::Grain, owner_supply.get(Good::Grain).saturating_add(1));
            }
            SmugglerExchange::GrainToStone => {
                owner_supply.pay(Good::Grain, 1)?;
                owner_supply.set(Good::Stone, owner_supply.get(Good::Stone).saturating_add(1));
            }
        }
    }
    Ok(exchanges.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a043_farmyard_manure_schedules_next_3_rounds_capped_at_14() {
        assert_eq!(
            schedule_a043_farmyard_manure(6),
            vec![(7, Good::Food, 1), (8, Good::Food, 1), (9, Good::Food, 1)]
        );
        assert_eq!(schedule_a043_farmyard_manure(13), vec![(14, Good::Food, 1)]);
    }

    #[test]
    fn a162_forest_tallyman_requires_both_occupied_and_grants_2_clay_3_wood() {
        let mut s = Supply::default();
        assert!(!resolve_a162_forest_tallyman_gap(
            true, false, false, &mut s
        ));
        assert!(resolve_a162_forest_tallyman_gap(true, true, false, &mut s));
        assert_eq!(s.get(Good::Clay), 2);
        assert_eq!(s.get(Good::Wood), 3);
        assert!(!resolve_a162_forest_tallyman_gap(true, true, true, &mut s));
    }

    #[test]
    fn b018_grassland_harrow_target_round_counts_building_resources() {
        let mut s = Supply::default();
        s.set(Good::Wood, 2);
        s.set(Good::Clay, 1);
        s.set(Good::Stone, 1);
        assert_eq!(b018_target_round(5, &s), Some(9));
        assert_eq!(b018_target_round(12, &s), None);
    }

    #[test]
    fn b101_furniture_carpenter_once_per_harvest_when_any_joinery_exists() {
        let mut s = Supply::default();
        s.set(Good::Food, 4);
        assert_eq!(
            resolve_b101_furniture_carpenter(false, false, &mut s).unwrap(),
            0
        );
        assert_eq!(
            resolve_b101_furniture_carpenter(true, false, &mut s).unwrap(),
            1
        );
        assert_eq!(s.get(Good::Food), 2);
        assert_eq!(
            resolve_b101_furniture_carpenter(true, true, &mut s).unwrap(),
            0
        );
    }

    #[test]
    fn b125_estate_worker_places_wood_clay_reed_stone_on_next_4_rounds() {
        let sched = schedule_b125_estate_worker(4);
        assert_eq!(sched.get(&5), Some(&Good::Wood));
        assert_eq!(sched.get(&6), Some(&Good::Clay));
        assert_eq!(sched.get(&7), Some(&Good::Reed));
        assert_eq!(sched.get(&8), Some(&Good::Stone));

        let late = schedule_b125_estate_worker(12);
        assert_eq!(late.len(), 2);
        assert_eq!(late.get(&13), Some(&Good::Wood));
        assert_eq!(late.get(&14), Some(&Good::Clay));
    }

    #[test]
    fn e085_master_tanner_becomes_room_when_food_reaches_room_count() {
        let mut tanner = MasterTannerState::default();
        tanner.place_conversion_food();
        assert_eq!(tanner.extra_room_capacity(2), 0);
        tanner.place_conversion_food();
        assert_eq!(tanner.extra_room_capacity(2), 1);
    }

    #[test]
    fn e091_e092_e099_e142_hard_rules() {
        let mut s = Supply::default();
        s.set(Good::Food, 1);
        assert!(resolve_e091_plow_builder_harvest_plow(true, &mut s).unwrap());
        assert_eq!(s.get(Good::Food), 0);

        // 2 rooms at (0,0) and (1,0), surrounded by 4 orthogonal fields.
        let rooms = [(0, 0), (1, 0)];
        let fields = [(0, 1), (1, 1), (2, 0), (0, 2)];
        assert!(!can_e092_grow_without_room(&rooms, &fields)); // (0,2) not adjacent
        let adj_fields = [(0, 1), (1, 1), (2, 0), (2, 1)];
        assert!(!can_e092_grow_without_room(&rooms, &adj_fields)); // (2,1) not adjacent
        let four_adj = [(0, 1), (1, 1), (2, 0)]; // only 3
        assert!(!can_e092_grow_without_room(&rooms, &four_adj));
        let rooms_mid = [(1, 1), (2, 1)];
        let four_surrounding = [(0, 1), (1, 0), (2, 0), (1, 2)];
        assert!(can_e092_grow_without_room(&rooms_mid, &four_surrounding));

        assert_eq!(e099_harvest_end_bonus_points(true), 1);
        assert_eq!(e099_harvest_end_bonus_points(false), 0);

        // E142 chaining: 1 wood -> 1 grain -> 1 stone using 2 exchanges.
        let mut smuggler_sup = Supply::default();
        smuggler_sup.set(Good::Wood, 1);
        let done = resolve_e142_smuggler_exchanges(
            &[
                SmugglerExchange::WoodToGrain,
                SmugglerExchange::GrainToStone,
            ],
            &mut smuggler_sup,
        )
        .unwrap();
        assert_eq!(done, 2);
        assert_eq!(smuggler_sup.get(Good::Wood), 0);
        assert_eq!(smuggler_sup.get(Good::Grain), 0);
        assert_eq!(smuggler_sup.get(Good::Stone), 1);
    }
}
