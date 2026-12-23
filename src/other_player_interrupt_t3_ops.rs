//! Tier-3 optional other-player action interrupts, trades, and reactions
//! (Kanban `t_bcf3ae94` Batch A — 10 cards):
//! - `A128` 岸辺の建築士 (Shore Architect)
//! - `A132` 居酒屋の店主 (Tavern Keeper)
//! - `A142` 紐編み (Cord Maker)
//! - `A150` 舞台の裏方 (Stagehand)
//! - `A154` 主計官 (Paymaster)
//! - `A156` 買い付け人 (Buyer)
//! - `A158` 台所の芸術家 (Culinary Artist)
//! - `A160` リュート奏者 (Lute Player)
//! - `C149` 資材再生業者 (Material Recycler)
//! - `C151` 種まきの指導者 (Sow Instructor)

use serde::{Deserialize, Serialize};

use crate::model::{Animal, Good, House, Player, Space, Tile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OtherPlayerInterruptCardKind {
    A128ShoreArchitect,
    A132TavernKeeper,
    A142CordMaker,
    A150Stagehand,
    A154Quartermaster,
    A156Buyer,
    A158KitchenArtist,
    A160LutePlayer,
    C149MaterialRecycler,
    C151SowInstructor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A142Choice {
    GainGrain,
    BuyVegetableForTwoFood,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A150ActionChoice {
    Sow,
    BuildFences,
    BuildStable(usize),
}

fn find_adjacent_empty_cell_for_room(player: &Player) -> Option<usize> {
    const COLS: usize = 5;
    for (idx, cell) in player.farm.iter().enumerate() {
        if cell.tile != Tile::Empty || cell.stable {
            continue;
        }
        if player.pastures.iter().any(|p| p.cells.contains(&idx)) {
            continue;
        }
        let r = idx / COLS;
        let c = idx % COLS;
        let mut adj = false;
        if r > 0 && player.farm[(r - 1) * COLS + c].tile == Tile::Room {
            adj = true;
        }
        if r + 1 < 3 && player.farm[(r + 1) * COLS + c].tile == Tile::Room {
            adj = true;
        }
        if c > 0 && player.farm[r * COLS + (c - 1)].tile == Tile::Room {
            adj = true;
        }
        if c + 1 < COLS && player.farm[r * COLS + (c + 1)].tile == Tile::Room {
            adj = true;
        }
        if adj {
            return Some(idx);
        }
    }
    None
}

/// A128 岸辺の建築士 (Shore Architect): when another player uses `ReedBank`, owner may
/// build 1 room with 1 Clay cheaper (4 Clay + 2 Reed) or 2 Stone cheaper (3 Stone + 2 Reed).
pub fn a128_build_discounted_room(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
) -> Result<usize, String> {
    if acting_player == owner_seat || space != Space::ReedBank {
        return Err("A128 triggers only when another player uses ReedBank".to_string());
    }
    let cell = find_adjacent_empty_cell_for_room(owner)
        .ok_or_else(|| "A128 requires an orthogonally adjacent empty farm cell".to_string())?;
    match owner.house {
        House::Clay => {
            if owner.supply.get(Good::Clay) < 4 || owner.supply.get(Good::Reed) < 2 {
                return Err("A128 requires 4 Clay and 2 Reed for a Clay room".to_string());
            }
            owner.supply.pay(Good::Clay, 4)?;
            owner.supply.pay(Good::Reed, 2)?;
        }
        House::Stone => {
            if owner.supply.get(Good::Stone) < 3 || owner.supply.get(Good::Reed) < 2 {
                return Err("A128 requires 3 Stone and 2 Reed for a Stone room".to_string());
            }
            owner.supply.pay(Good::Stone, 3)?;
            owner.supply.pay(Good::Reed, 2)?;
        }
        House::Wood => {
            if owner.supply.get(Good::Wood) < 5 || owner.supply.get(Good::Reed) < 2 {
                return Err("A128 requires 5 Wood and 2 Reed for a Wood room".to_string());
            }
            owner.supply.pay(Good::Wood, 5)?;
            owner.supply.pay(Good::Reed, 2)?;
        }
    }
    owner.farm[cell].tile = Tile::Room;
    Ok(cell)
}

/// A132 居酒屋の店主 (Tavern Keeper): before another player's unconditional Sow,
/// owner may give that player 1 Grain to gain 1 bonus point.
pub fn a132_give_grain_before_other_sow(
    owner: &mut Player,
    other: &mut Player,
    acting_player: usize,
    owner_seat: usize,
) -> Result<(), String> {
    if acting_player == owner_seat {
        return Err("A132 triggers only before another player's Sow".to_string());
    }
    owner.supply.pay(Good::Grain, 1)?;
    let other_grain = other.supply.get(Good::Grain);
    other.supply.set(Good::Grain, other_grain.saturating_add(1));
    owner.bonus_points += 1;
    Ok(())
}

/// A142 紐編み (Cord Maker): after any player takes 2+ Reed from `ReedBank`,
/// owner gains 1 Grain or pays 2 Food for 1 Vegetable.
pub fn a142_on_reed_bank_taken(
    owner: &mut Player,
    space: Space,
    reed_taken: u32,
    choice: A142Choice,
) -> Result<(), String> {
    if space != Space::ReedBank || reed_taken < 2 {
        return Err("A142 triggers only when 2+ Reed is taken from ReedBank".to_string());
    }
    match choice {
        A142Choice::GainGrain => {
            let grain = owner.supply.get(Good::Grain);
            owner.supply.set(Good::Grain, grain.saturating_add(1));
        }
        A142Choice::BuyVegetableForTwoFood => {
            owner.supply.pay(Good::Food, 2)?;
            let veg = owner.supply.get(Good::Vegetable);
            owner.supply.set(Good::Vegetable, veg.saturating_add(1));
        }
    }
    Ok(())
}

/// A150 舞台の裏方 (Stagehand): when another player uses `Farmland`, owner may take
/// one of Sow, BuildFences, or BuildStable (paying 2 Wood for a stable on a valid cell).
pub fn a150_on_other_farmland(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
    choice: A150ActionChoice,
) -> Result<A150ActionChoice, String> {
    if acting_player == owner_seat || space != Space::Farmland {
        return Err("A150 triggers only when another player uses Farmland".to_string());
    }
    if let A150ActionChoice::BuildStable(cell) = choice {
        if cell >= owner.farm.len()
            || owner.farm[cell].tile != Tile::Empty
            || owner.farm[cell].stable
        {
            return Err("A150 stable target cell is invalid or already occupied".to_string());
        }
        owner.supply.pay(Good::Wood, 2)?;
        owner.farm[cell].stable = true;
    }
    Ok(choice)
}

/// A154 主計官 (Paymaster): when another player uses a food accumulation space
/// (`Fishing` or `TravelingPlayers`), owner may give them 1 Grain for 1 bonus point.
pub fn a154_on_other_food_accumulation(
    owner: &mut Player,
    other: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
) -> Result<(), String> {
    if acting_player == owner_seat || !matches!(space, Space::Fishing | Space::TravelingPlayers) {
        return Err("A154 triggers only on another player's food accumulation space".to_string());
    }
    owner.supply.pay(Good::Grain, 1)?;
    let other_grain = other.supply.get(Good::Grain);
    other.supply.set(Good::Grain, other_grain.saturating_add(1));
    owner.bonus_points += 1;
    Ok(())
}

/// A156 買い付け人 (Buyer): when another player uses a building-resource accumulation
/// space, owner may give them 1 Food to take 1 of that building resource from them.
pub fn a156_buy_building_resource_from_actor(
    owner: &mut Player,
    other: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    resource: Good,
) -> Result<(), String> {
    if acting_player == owner_seat {
        return Err("A156 triggers only on another player's accumulation".to_string());
    }
    if !matches!(resource, Good::Wood | Good::Clay | Good::Reed | Good::Stone) {
        return Err("A156 only applies to building resources".to_string());
    }
    if other.supply.get(resource) < 1 {
        return Err("A156 requires acting player to hold at least 1 of the resource".to_string());
    }
    owner.supply.pay(Good::Food, 1)?;
    other.supply.pay(resource, 1)?;
    let other_food = other.supply.get(Good::Food);
    other.supply.set(Good::Food, other_food.saturating_add(1));
    let owner_res = owner.supply.get(resource);
    owner.supply.set(resource, owner_res.saturating_add(1));
    Ok(())
}

/// Which good A158 台所の芸術家 (Culinary Artist) exchanges for food.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A158ExchangeChoice {
    /// 1 wheat for 4 food.
    Wheat,
    /// 1 sheep for 5 food.
    Sheep,
    /// 1 vegetable for 7 food.
    Vegetable,
}

/// A158 台所の芸術家 (Culinary Artist): whenever another player uses the
/// Traveling Players (小劇場) accumulation space, the owner may exchange
/// 1 wheat, sheep, or vegetable for 4, 5, or 7 food respectively
/// (ledger card_text; BGA wiki `?p=3267`).
pub fn a158_exchange_on_other_traveling_players(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
    choice: A158ExchangeChoice,
) -> Result<(), String> {
    if acting_player == owner_seat || space != Space::TravelingPlayers {
        return Err("A158 triggers only when another player uses Traveling Players".to_string());
    }
    match choice {
        A158ExchangeChoice::Wheat => {
            owner.supply.pay(Good::Grain, 1)?;
            owner.supply.gain(Good::Food, 4);
        }
        A158ExchangeChoice::Sheep => {
            crate::field_sow_occ_ops::remove_animals_from_any_location(owner, Animal::Sheep, 1)?;
            owner.supply.gain(Good::Food, 5);
        }
        A158ExchangeChoice::Vegetable => {
            owner.supply.pay(Good::Vegetable, 1)?;
            owner.supply.gain(Good::Food, 7);
        }
    }
    Ok(())
}

/// A160 リュート奏者 (Lute Player): when another player uses `TravelingPlayers`,
/// owner gains 1 Food and 1 Wood, and may optionally buy 1 Vegetable for 2 Food.
pub fn a160_on_other_traveling_players(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
    buy_vegetable: bool,
) -> Result<(), String> {
    if acting_player == owner_seat || space != Space::TravelingPlayers {
        return Err("A160 triggers only when another player uses TravelingPlayers".to_string());
    }
    let food = owner.supply.get(Good::Food);
    owner.supply.set(Good::Food, food.saturating_add(1));
    let wood = owner.supply.get(Good::Wood);
    owner.supply.set(Good::Wood, wood.saturating_add(1));
    if buy_vegetable {
        owner.supply.pay(Good::Food, 2)?;
        let veg = owner.supply.get(Good::Vegetable);
        owner.supply.set(Good::Vegetable, veg.saturating_add(1));
    }
    Ok(())
}

/// C149 資材再生業者 (Material Recycler): each time another player renovates to Stone,
/// if owner lives in a Clay house, owner may pay 2 Food to build 1 Clay room at no
/// material cost.
pub fn c149_on_other_stone_renovation(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    target_house: House,
) -> Result<usize, String> {
    if acting_player == owner_seat || target_house != House::Stone {
        return Err("C149 triggers only when another player renovates to Stone".to_string());
    }
    if owner.house != House::Clay {
        return Err("C149 requires owner to live in a Clay house".to_string());
    }
    let cell = find_adjacent_empty_cell_for_room(owner)
        .ok_or_else(|| "C149 requires an orthogonally adjacent empty farm cell".to_string())?;
    owner.supply.pay(Good::Food, 2)?;
    owner.farm[cell].tile = Tile::Room;
    Ok(cell)
}

/// C151 種まきの指導者 (Sow Instructor): returns true when another player uses
/// `GrainUtilization`, granting the owner a Sow action.
pub fn c151_grants_sow_action(acting_player: usize, owner_seat: usize, space: Space) -> bool {
    acting_player != owner_seat && space == Space::GrainUtilization
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a128_shore_architect_builds_discounted_clay_room_on_other_reed_bank() {
        let mut owner = Player::new(0, 2);
        owner.house = House::Clay;
        owner.supply.set(Good::Clay, 4);
        owner.supply.set(Good::Reed, 2);

        let cell = a128_build_discounted_room(&mut owner, 1, 0, Space::ReedBank)
            .expect("build 4-clay room");
        assert_eq!(owner.farm[cell].tile, Tile::Room);
        assert_eq!(owner.supply.get(Good::Clay), 0);
        assert_eq!(owner.supply.get(Good::Reed), 0);
    }

    #[test]
    fn a132_tavern_keeper_gives_grain_for_bonus_point() {
        let mut owner = Player::new(0, 2);
        let mut other = Player::new(1, 2);
        owner.supply.set(Good::Grain, 1);

        a132_give_grain_before_other_sow(&mut owner, &mut other, 1, 0).expect("trade grain for vp");
        assert_eq!(owner.supply.get(Good::Grain), 0);
        assert_eq!(other.supply.get(Good::Grain), 1);
        assert_eq!(owner.bonus_points, 1);
    }

    #[test]
    fn a142_cord_maker_offers_grain_or_vegetable_when_two_plus_reed_taken() {
        let mut owner = Player::new(0, 3);
        assert!(
            a142_on_reed_bank_taken(&mut owner, Space::ReedBank, 1, A142Choice::GainGrain).is_err()
        );
        a142_on_reed_bank_taken(&mut owner, Space::ReedBank, 2, A142Choice::GainGrain)
            .expect("gain grain");
        assert_eq!(owner.supply.get(Good::Grain), 1);
        a142_on_reed_bank_taken(
            &mut owner,
            Space::ReedBank,
            3,
            A142Choice::BuyVegetableForTwoFood,
        )
        .expect("buy vegetable");
        assert_eq!(owner.supply.get(Good::Food), 1);
        assert_eq!(owner.supply.get(Good::Vegetable), 1);
    }

    #[test]
    fn a150_stagehand_builds_stable_on_other_farmland() {
        let mut owner = Player::new(0, 2);
        owner.supply.set(Good::Wood, 2);

        let choice = a150_on_other_farmland(
            &mut owner,
            1,
            0,
            Space::Farmland,
            A150ActionChoice::BuildStable(2),
        )
        .expect("build stable");
        assert_eq!(choice, A150ActionChoice::BuildStable(2));
        assert!(owner.farm[2].stable);
        assert_eq!(owner.supply.get(Good::Wood), 0);
    }

    #[test]
    fn a154_quartermaster_trades_grain_for_vp_on_other_fishing() {
        let mut owner = Player::new(0, 2);
        let mut other = Player::new(1, 2);
        owner.supply.set(Good::Grain, 1);

        a154_on_other_food_accumulation(&mut owner, &mut other, 1, 0, Space::Fishing)
            .expect("quartermaster trade");
        assert_eq!(owner.supply.get(Good::Grain), 0);
        assert_eq!(other.supply.get(Good::Grain), 1);
        assert_eq!(owner.bonus_points, 1);
    }

    #[test]
    fn a156_buyer_trades_food_for_building_resource() {
        let mut owner = Player::new(0, 2);
        let mut other = Player::new(1, 2);
        other.supply.set(Good::Stone, 2);

        a156_buy_building_resource_from_actor(&mut owner, &mut other, 1, 0, Good::Stone)
            .expect("buy 1 stone for 1 food");
        assert_eq!(owner.supply.get(Good::Food), 1);
        assert_eq!(owner.supply.get(Good::Stone), 1);
        assert_eq!(other.supply.get(Good::Food), 3);
        assert_eq!(other.supply.get(Good::Stone), 1);
    }

    #[test]
    fn a158_culinary_artist_exchanges_wheat_sheep_vegetable_for_food_on_other_theater_use() {
        let mut owner = Player::new(0, 0);
        owner.supply.set(Good::Grain, 1);
        a158_exchange_on_other_traveling_players(
            &mut owner,
            1,
            0,
            Space::TravelingPlayers,
            A158ExchangeChoice::Wheat,
        )
        .expect("1 wheat -> 4 food");
        assert_eq!(owner.supply.get(Good::Grain), 0);
        assert_eq!(owner.supply.get(Good::Food), 4);

        owner.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![12],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        a158_exchange_on_other_traveling_players(
            &mut owner,
            1,
            0,
            Space::TravelingPlayers,
            A158ExchangeChoice::Sheep,
        )
        .expect("1 sheep -> 5 food");
        assert_eq!(owner.animal_count(Animal::Sheep), 0);
        assert_eq!(owner.supply.get(Good::Food), 9);

        owner.supply.set(Good::Vegetable, 1);
        a158_exchange_on_other_traveling_players(
            &mut owner,
            1,
            0,
            Space::TravelingPlayers,
            A158ExchangeChoice::Vegetable,
        )
        .expect("1 vegetable -> 7 food");
        assert_eq!(owner.supply.get(Good::Vegetable), 0);
        assert_eq!(owner.supply.get(Good::Food), 16);

        // The owner's own use and any other space never trigger.
        assert!(a158_exchange_on_other_traveling_players(
            &mut owner,
            0,
            0,
            Space::TravelingPlayers,
            A158ExchangeChoice::Wheat,
        )
        .is_err());
        assert!(a158_exchange_on_other_traveling_players(
            &mut owner,
            1,
            0,
            Space::Fishing,
            A158ExchangeChoice::Wheat,
        )
        .is_err());
    }

    #[test]
    fn a160_lute_player_gains_food_and_wood_and_buys_vegetable() {
        let mut owner = Player::new(0, 1);
        a160_on_other_traveling_players(&mut owner, 1, 0, Space::TravelingPlayers, true)
            .expect("gain food+wood then buy veg");
        assert_eq!(owner.supply.get(Good::Food), 0);
        assert_eq!(owner.supply.get(Good::Wood), 1);
        assert_eq!(owner.supply.get(Good::Vegetable), 1);
    }

    #[test]
    fn c149_material_recycler_builds_clay_room_for_two_food_on_other_stone_renovation() {
        let mut owner = Player::new(0, 3);
        owner.house = House::Clay;

        let cell = c149_on_other_stone_renovation(&mut owner, 1, 0, House::Stone)
            .expect("build clay room for 2 food");
        assert_eq!(owner.farm[cell].tile, Tile::Room);
        assert_eq!(owner.supply.get(Good::Food), 1);
    }

    #[test]
    fn c151_sow_instructor_grants_sow_on_other_grain_utilization() {
        assert!(c151_grants_sow_action(1, 0, Space::GrainUtilization));
        assert!(!c151_grants_sow_action(0, 0, Space::GrainUtilization));
        assert!(!c151_grants_sow_action(1, 0, Space::GrainSeeds));
    }
}
