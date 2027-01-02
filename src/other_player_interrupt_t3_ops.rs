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
    /// A159 海の指物師 (Joiner of the Sea): when another player uses the
    /// Fishing (漁) or Reed Bank (葦原) accumulation space, the owner may hand
    /// that player 1 wood from their own supply and take 2 (Fishing) or 3
    /// (Reed Bank) food from the common stock. The exchange itself is the
    /// existing card helper
    /// [`crate::multiplayer_and_pass_ops::apply_marine_carpenter_trade`]; the
    /// owner's accept/decline window runs through the engine's
    /// pending-decision machinery
    /// (`card_events::dispatch::dispatch_a159_joiner_offer`).
    A159JoinerOfTheSea,
    A160LutePlayer,
    C149MaterialRecycler,
    C151SowInstructor,
    /// C152 人形使い (Puppeteer): when another player uses `Traveling Players`,
    /// the owner may pay that player 1 food to immediately play an occupation
    /// without paying its occupation cost. The atomic food transfer is
    /// `apply_puppeteer_interrupt` in `other_player_interrupt_ops`; the
    /// interrupt-window decision (accept/decline plus the occupation choice)
    /// is resolved through the engine's pending-decision machinery.
    C152Puppeteer,
    /// C153 原型製作者 (Pattern Maker): each time another player renovates,
    /// the owner may exchange exactly 2 Wood for 1 Grain, 1 Food, and 1 bonus
    /// point. No renovation-target restriction — any completed renovation by
    /// another player qualifies.
    C153PatternMaker,
    /// C167 家畜買い取り人 (Cattle Buyer): when another player uses `Fencing`, the owner may
    /// buy exactly 1 animal (sheep/boar/cattle) from the common stock for 1/2/2 food.
    C167CattleBuyer,
    /// D128 建設の獅子 (Building Tycoon): when another player builds 1+ rooms, the owner may
    /// pay that player 1 food to immediately build exactly 1 room at the normal cost.
    D128BuildingTycoon,
    /// D149 臨時労働者 (Casual Worker): when another player uses Quarry, the owner may gain 1
    /// food or build 1 stable without paying wood (exclusive choice).
    D149CasualWorker,
    /// D161 キャベツ買い (Cabbage Buyer): when any player (including the owner) renovates and
    /// then builds an improvement, the owner may buy 1 vegetable for 3/2/1 food (none/small/
    /// major improvement).
    D161CabbageBuyer,
    /// D139 議長 (Chairman): whenever the Meeting Place action space is
    /// used, before that action resolves the owner gains 1 food and the
    /// player using the space gains 1 food (the owner using it gains 1
    /// food once). Unlike the other kinds here this is not an optional
    /// interrupt and is not read by the after-worker interrupt scan; the
    /// live wiring is the shared pre-placement income point
    /// (`crate::engine::placement_income` preview plus
    /// `crate::card_events::grant_placement_income` commit), which lands
    /// both gains before the action's costs are charged.
    D139Chairman,
    /// Miller may buy a baking improvement at normal cost on play.
    /// Another player's Grain Seeds action grants the owner Bake Bread.
    E095Miller,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A142Choice {
    GainGrain,
    BuyVegetableForTwoFood,
}

/// The printed option set of A150 Stagehand (舞台の裏方): 柵の建設 / 厩の建設 /
/// 部屋の建設. `BuildStable` carries the target cell because the handler
/// resolves that option here; `BuildFences` and `BuildRoom` are granted as
/// action choices (their sub-action resolution awaits interrupt wiring).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A150ActionChoice {
    BuildFences,
    BuildStable(usize),
    BuildRoom,
}

fn find_adjacent_empty_cells_for_room(player: &Player) -> Vec<usize> {
    const COLS: usize = 5;
    let mut cells = Vec::new();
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
            cells.push(idx);
        }
    }
    cells
}

fn find_adjacent_empty_cell_for_room(player: &Player) -> Option<usize> {
    find_adjacent_empty_cells_for_room(player)
        .into_iter()
        .next()
}

/// A128 岸辺の建築士 (Shore Architect): when another player uses `ReedBank`, owner may
/// build 1 room with 1 Clay cheaper (4 Clay + 2 Reed) or 2 Stone cheaper (3 Stone + 2 Reed).
///
/// Every farm cell the owner may legally choose for that room, in scan order:
/// an empty cell with no stable, outside every pasture, orthogonally adjacent
/// to an existing room. This is the same site predicate the auto-selecting
/// handler below has always used; the live interrupt offer advertises these
/// cells so the owner picks the placement instead of the engine.
///
/// Known P2 (recorded, deliberately unchanged here): the predicate does not
/// consult `future_site_locked` (B038 建設予定地), unlike the canonical
/// `room_build_site_available` check. The predicate is shared with C149, so
/// aligning it belongs to a shared-building-rule change, not this
/// card-specific wiring.
pub fn a128_valid_room_cells(owner: &Player) -> Vec<usize> {
    find_adjacent_empty_cells_for_room(owner)
}

/// The discounted cost of the one room A128 lets the owner build right now,
/// priced against the house material at trigger time through the shared
/// `riparian_builder_room_cost` table (wood keeps the full price).
pub fn a128_room_cost(owner: &Player) -> Vec<(Good, u32)> {
    use crate::other_player_interrupt_ops::{riparian_builder_room_cost, RoomBuildMaterial};
    let material = match owner.house {
        House::Wood => RoomBuildMaterial::Wood,
        House::Clay => RoomBuildMaterial::Clay,
        House::Stone => RoomBuildMaterial::Stone,
    };
    riparian_builder_room_cost(material)
}

/// Whether the A128 interrupt is performable for `owner` when
/// `acting_player` uses `space`: another player's Reed Bank use, at least one
/// legal room cell, and the full discounted cost in supply. The live offer
/// opens only when this holds, so insufficient resources or no legal site
/// never force a decision (and never spend anything).
pub fn a128_can_build_discounted_room(
    owner: &Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
) -> bool {
    if acting_player == owner_seat || space != Space::ReedBank {
        return false;
    }
    if a128_valid_room_cells(owner).is_empty() {
        return false;
    }
    a128_room_cost(owner)
        .iter()
        .all(|&(good, required)| owner.supply.get(good) >= required)
}

/// Build the A128 room on the owner-chosen `cell`, paying the discounted cost
/// atomically. The chosen cell is re-validated against the current farm (it
/// must still be offered), and no resource is consumed when the cost cannot
/// be paid in full.
pub fn a128_build_discounted_room_at(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
    cell: usize,
) -> Result<usize, String> {
    if acting_player == owner_seat || space != Space::ReedBank {
        return Err("A128 triggers only when another player uses ReedBank".to_string());
    }
    if !a128_valid_room_cells(owner).contains(&cell) {
        return Err(
            "A128 requires the chosen cell to be an orthogonally adjacent empty farm cell"
                .to_string(),
        );
    }
    let cost = a128_room_cost(owner);
    for &(good, required) in &cost {
        if owner.supply.get(good) < required {
            return Err(format!(
                "A128 requires {required} {good:?} for the discounted room"
            ));
        }
    }
    for &(good, required) in &cost {
        owner.supply.pay(good, required)?;
    }
    owner.farm[cell].tile = Tile::Room;
    Ok(cell)
}

/// Auto-selecting A128 handler kept for the direct helper contracts: builds
/// on the first legal cell in scan order. Live games go through
/// [`a128_build_discounted_room_at`] with the owner's chosen cell.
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
    a128_build_discounted_room_at(owner, acting_player, owner_seat, space, cell)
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
    let good = match choice {
        A142Choice::GainGrain => Good::Grain,
        A142Choice::BuyVegetableForTwoFood => Good::Vegetable,
    };
    let amount = owner
        .supply
        .get(good)
        .checked_add(1)
        .ok_or("resource overflow")?;
    if choice == A142Choice::BuyVegetableForTwoFood {
        owner.supply.pay(Good::Food, 2)?;
    }
    owner.supply.set(good, amount);
    Ok(())
}

/// A150 舞台の裏方 (Stagehand): when another player uses the accumulation space
/// 小劇場 (`TravelingPlayers`, a 4-player-only space), the owner may choose one
/// of the printed actions — Build Fences, Build Stables, or Build Rooms. The
/// stable option is resolved here at the normal 2-Wood price; the fencing and
/// room options are granted as action choices by this helper and resolved by
/// the owner's follow-up pending decisions in live dispatch (the after-worker
/// dispatch tail opens the choice, `apply_a150_stagehand_offer` in
/// `model::pending_resume` spawns the chosen sub-action decision).
pub fn a150_on_other_traveling_players(
    owner: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
    choice: A150ActionChoice,
) -> Result<A150ActionChoice, String> {
    if acting_player == owner_seat || space != Space::TravelingPlayers {
        return Err("A150 triggers only when another player uses Traveling Players".to_string());
    }
    if let A150ActionChoice::BuildStable(cell) = choice {
        // The printed option is the ordinary Build Stables action, so its
        // site legality is the ordinary one (`stable_site_available`): an
        // empty farmyard cell OR a pasture cell, no stable already there,
        // the 4-stable personal budget not exhausted, and no future-building
        // site lock. The previous Empty-only check wrongly rejected pasture
        // stables and wrongly allowed a fifth stable.
        if !crate::engine::stable_site_available(owner, cell) {
            return Err("A150 stable target cell is invalid or already occupied".to_string());
        }
        owner.supply.pay(Good::Wood, 2)?;
        owner.farm[cell].stable = true;
    }
    Ok(choice)
}

/// Legal Build Stables sites for A150's owner under the ordinary action
/// rules (empty or pasture cells within the 4-stable budget).
pub fn a150_stable_sites(owner: &Player) -> Vec<usize> {
    crate::engine::free_stable_site_candidates(owner, crate::cards::StablePlacementScope::AnySite)
}

/// The printed A150 branches the owner can actually perform right now, in
/// printed order (`fencing`, `build_stables`, `build_rooms`). Live dispatch
/// opens no decision when this list is empty (the printed "may" then simply
/// does not happen), and the answer handler re-checks the chosen branch
/// against this list before spawning its sub-action decision. Fencing uses
/// the canonical fence hints for the owner (which already account for wood,
/// substitutions and the 15-piece supply); rooms use the same candidate /
/// default-site computation as the A149 Build Rooms offer.
pub fn a150_performable_options(
    owner: &Player,
    card_set: &crate::cards::CardSet,
    round: u8,
) -> Vec<&'static str> {
    let mut options = Vec::new();
    if !crate::model::Game::fence_hints_for_payer(owner)
        .proposals
        .is_empty()
    {
        options.push("fencing");
    }
    if owner.supply.get(Good::Wood) >= 2 && !a150_stable_sites(owner).is_empty() {
        options.push("build_stables");
    }
    let room_performable = !crate::engine::room_build_candidates(owner).is_empty()
        && (!crate::engine::default_room_build_sites(owner, 0, Some(round)).is_empty()
            || crate::engine::can_pay_room_with_wood(owner, 0, card_set));
    if room_performable {
        options.push("build_rooms");
    }
    options
}

/// Resolve A150's granted Build Fences action (`GrantedActionKind::BuildFences`
/// with source card A150) through the ordinary fencing builder at the printed
/// action price. `None` is the owner's decline of the granted action.
pub fn a150_resolve_fences(
    owner: &mut Player,
    detail: Option<&crate::engine::Detail>,
) -> Result<(), String> {
    use crate::engine::Detail;
    let Some(detail) = detail else {
        return Ok(());
    };
    let (regions, occupancy, substitution) = match detail {
        Detail::Fence { pastures } => (pastures, None, None),
        Detail::FenceDetailed {
            pastures,
            occupancy,
        } => (pastures, Some(occupancy.as_slice()), None),
        Detail::WithCostSubstitution { detail, plan } => match detail.as_ref() {
            Detail::Fence { pastures } => (pastures, None, Some(plan)),
            Detail::FenceDetailed {
                pastures,
                occupancy,
            } => (pastures, Some(occupancy.as_slice()), Some(plan)),
            _ => return Err("A150 resolution must be a Build Fences detail".into()),
        },
        _ => return Err("A150 resolution must be a Build Fences detail".into()),
    };
    crate::engine::build_pastures_with_plan_on_space(
        owner,
        regions,
        occupancy,
        substitution,
        Some(Space::Fencing),
    )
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

/// The item the owner gains from the common stock when a space is used.
///
/// Reed (葦) and stone (石材) spaces yield goods; sheep (羊) and boar (猪) spaces
/// yield animals. Per the official Agricola rules animals never enter the supply:
/// they are housed in pastures, stables or the pet slot (overflow is discarded).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A156GainedItem {
    Good(Good),
    Animal(crate::model::Animal),
}

impl A156GainedItem {
    /// The item the printed text assigns to each named accumulation space:
    /// reed → Reed, stone (both quarries) → Stone, sheep → Sheep, boar → Boar.
    pub fn from_space(space: Space) -> Option<Self> {
        match space {
            Space::ReedBank => Some(Self::Good(Good::Reed)),
            Space::WesternQuarry | Space::EasternQuarry => Some(Self::Good(Good::Stone)),
            Space::SheepMarket => Some(Self::Animal(crate::model::Animal::Sheep)),
            Space::PigMarket => Some(Self::Animal(crate::model::Animal::Boar)),
            _ => None,
        }
    }
}

/// A156 買い付け人 (Buyer): when another player uses an accumulation space that
/// holds reed, stone, sheep or boar, the owner may give that player 1 of their
/// Food; the owner then gains 1 of the same item from the common stock.
///
/// Trigger spaces (printed text, confirmed against the BGA reference card page):
/// Reed Bank (葦), Western/Eastern Quarry (石材), Sheep Market (羊), Pig Market (猪).
///
/// The printed rule gives the item from the shared stock, not from the acting
/// player's supply, so `other` is only ever the food recipient. Animal gains
/// house through the standard placement path (pastures, stables, pet, then
/// discard).
pub fn a156_buy_from_space(
    owner: &mut Player,
    other: &mut Player,
    acting_player: usize,
    owner_seat: usize,
    space: Space,
) -> Result<A156GainedItem, String> {
    if acting_player == owner_seat {
        return Err("A156 triggers only on another player's accumulation".to_string());
    }
    let gained = A156GainedItem::from_space(space).ok_or_else(|| {
        "A156 only applies to reed, stone, sheep or pig accumulation spaces".to_string()
    })?;
    // The gift is checked and paid before any state changes (atomic refusal).
    owner.supply.pay(Good::Food, 1)?;
    other.supply.gain(Good::Food, 1);
    match gained {
        A156GainedItem::Good(good) => {
            owner.supply.gain(good, 1);
        }
        A156GainedItem::Animal(animal) => {
            let plan = crate::card_events::auto_animal_plan(owner, animal, 1);
            crate::engine::place_animals(owner, &plan, 1, &[])?;
        }
    }
    Ok(gained)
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

impl A158ExchangeChoice {
    /// Canonical option key shared by the engine offer, the Web view and the
    /// submitted answer, in printed order.
    pub fn key(self) -> &'static str {
        match self {
            Self::Wheat => "wheat",
            Self::Sheep => "sheep",
            Self::Vegetable => "vegetable",
        }
    }

    /// Parse an option key; unknown keys are refused rather than defaulted.
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "wheat" => Some(Self::Wheat),
            "sheep" => Some(Self::Sheep),
            "vegetable" => Some(Self::Vegetable),
            _ => None,
        }
    }

    /// Food received for this printed exchange.
    pub fn food_reward(self) -> u32 {
        match self {
            Self::Wheat => 4,
            Self::Sheep => 5,
            Self::Vegetable => 7,
        }
    }
}

/// Printed order of A158's exchange options that `owner` can actually pay:
/// wheat and vegetable come from the supply, the sheep from any legal farm
/// location. An empty list means no offer may be opened (declining is
/// implicit, and an unavailable option must not be presented).
pub fn a158_affordable_choices(owner: &Player) -> Vec<&'static str> {
    let mut options = Vec::new();
    for choice in [
        A158ExchangeChoice::Wheat,
        A158ExchangeChoice::Sheep,
        A158ExchangeChoice::Vegetable,
    ] {
        let affordable = match choice {
            A158ExchangeChoice::Wheat => owner.supply.get(Good::Grain) >= 1,
            A158ExchangeChoice::Sheep => owner.animal_count(Animal::Sheep) >= 1,
            A158ExchangeChoice::Vegetable => owner.supply.get(Good::Vegetable) >= 1,
        };
        if affordable {
            options.push(choice.key());
        }
    }
    options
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

/// C153 原型製作者 (Pattern Maker): each time another player renovates, the
/// owner may exchange exactly 2 Wood for 1 Grain, 1 Food, and 1 bonus point.
/// The exchange is atomic and skipped (the printed "may" declines) when the
/// owner has fewer than 2 Wood. Any completed renovation by another player
/// qualifies regardless of the target house material.
pub fn c153_exchange_on_other_renovation(
    owner: &mut Player,
    actor_seat: usize,
    owner_seat: usize,
) -> Result<(), String> {
    if actor_seat == owner_seat {
        return Err("C153 triggers only when another player renovates".to_string());
    }
    // Commit only after every printed step succeeds. In particular, an
    // unaffordable payment or an overflow must leave the owner untouched.
    let mut next = owner.clone();
    next.supply.pay(Good::Wood, 2)?;
    let grain = next
        .supply
        .get(Good::Grain)
        .checked_add(1)
        .ok_or("C153 grain overflow")?;
    let food = next
        .supply
        .get(Good::Food)
        .checked_add(1)
        .ok_or("C153 food overflow")?;
    let bonus_points = next
        .bonus_points
        .checked_add(1)
        .ok_or("C153 bonus-point overflow")?;
    next.supply.set(Good::Grain, grain);
    next.supply.set(Good::Food, food);
    next.bonus_points = bonus_points;
    *owner = next;
    Ok(())
}

/// C151 種まきの指導者 (Sow Instructor): returns true when another player uses
/// `GrainUtilization`, granting the owner a Sow action.
pub fn c151_grants_sow_action(acting_player: usize, owner_seat: usize, space: Space) -> bool {
    acting_player != owner_seat && space == Space::GrainUtilization
}

/// C167 家畜買い取り人 (Cattle Buyer): the food price of one animal from the
/// common stock. The printed prices are sheep 1, boar 2, cattle 2 food.
pub fn c167_food_cost(animal: Animal) -> u32 {
    match animal {
        Animal::Sheep => 1,
        Animal::Boar | Animal::Cattle => 2,
    }
}

/// C167 家畜買い取り人 (Cattle Buyer): when another player uses `Fencing`, the owner may buy
/// exactly 1 animal (sheep/boar/cattle) from the common stock for 1/2/2 food. The animal is
/// housed through the standard placement path (pastures, stables, pet slot; overflow discarded).
pub fn c167_buy_animal(
    owner: &mut Player,
    actor: usize,
    owner_seat: usize,
    space: Space,
    animal: Animal,
) -> Result<Animal, String> {
    if actor == owner_seat {
        return Err("C167 triggers only when another player uses Fencing".to_string());
    }
    if space != Space::Fencing {
        return Err("C167 triggers only on the Fencing action space".to_string());
    }
    // Use the same clone-commit transaction as live resolution. The empty
    // card set preserves this primitive's historical lack of card-holding
    // definitions and acquisition-bonus side effects, while ensuring a
    // placement error cannot leave the food payment committed.
    c167_buy_animal_with_card_set(
        owner,
        actor,
        owner_seat,
        space,
        animal,
        &crate::cards::CardSet::default(),
    )
}

/// Live C167 purchase through the same standard animal-accommodation path as
/// the other card effects. There is no separate animal-stock ledger in the
/// engine: buying from the common stock creates one animal, and
/// `auto_animal_plan` returns any overflow to that general supply by marking
/// it discarded. Payment, placement, and acquisition bonuses are committed
/// together so a failed placement cannot leave a half-completed purchase.
pub fn c167_buy_animal_with_card_set(
    owner: &mut Player,
    actor: usize,
    owner_seat: usize,
    space: Space,
    animal: Animal,
    cards: &crate::cards::CardSet,
) -> Result<Animal, String> {
    if actor == owner_seat {
        return Err("C167 triggers only when another player uses Fencing".to_string());
    }
    if space != Space::Fencing {
        return Err("C167 triggers only on the Fencing action space".to_string());
    }
    let mut updated = owner.clone();
    updated.supply.pay(Good::Food, c167_food_cost(animal))?;
    let mut plan = crate::card_events::auto_animal_plan(&updated, animal, 1);
    // The shared automatic planner historically covers pastures, stables,
    // the pet slot, and overflow. C167 must also use any legal card-held
    // animal space before discarding the purchased animal. Probe on a clone
    // so a rejected card has no side effects; `place_animals` performs the
    // actual checked placement below.
    if plan.discard > 0 {
        for card_id in &updated.played_cards {
            let mut probe = updated.clone();
            if crate::card_animal_hold::place(&mut probe, card_id, animal, &cards.definitions)
                .is_ok()
            {
                plan.discard = plan.discard.saturating_sub(1);
                plan.to_cards.push(crate::engine::CardAnimalMove {
                    card_id: card_id.clone(),
                    quantity: 1,
                });
                break;
            }
        }
    }
    crate::engine::place_animals(&mut updated, &plan, 1, &cards.definitions)
        .map_err(|error| format!("C167 animal placement failed: {error}"))?;
    // A153/B154 and similar acquisition bonuses observe the animal after the
    // ordinary placement, including when the animal was housed on a card.
    crate::card_events::award_animal_acquisition_bonuses(cards, &mut updated)?;
    *owner = updated;
    Ok(animal)
}

/// D128 建設の獅子 (Building Tycoon): when another player builds 1+ rooms, the owner may pay
/// that player 1 food to immediately build exactly 1 room at the normal cost.
///
/// Normal room construction cost by house material (the printed materials cost, per the
/// A128 Shore Architect discount framing recorded in this module: a clay room is 1 clay
/// cheaper and a stone room 2 stones cheaper than the normal table):
///   wood house   -> 5 wood  + 2 reed
///   clay house   -> 5 clay  + 2 reed
///   stone house  -> 5 stone + 2 reed
pub fn d128_build_room(
    owner: &mut Player,
    actor: &mut Player,
    owner_seat: usize,
    actor_seat: usize,
    cell: usize,
) -> Result<usize, String> {
    if owner_seat == actor_seat {
        return Err("D128 triggers only when another player builds rooms".to_string());
    }
    // Normal room construction cost.
    let (material_amount, material_good) = match owner.house {
        House::Wood => (5, Good::Wood),
        House::Clay => (5, Good::Clay),
        House::Stone => (5, Good::Stone),
    };
    if cell >= owner.farm.len() {
        return Err("D128 room target cell is out of range".to_string());
    }
    if owner.farm[cell].tile != Tile::Empty || owner.farm[cell].stable {
        return Err("D128 room target cell is not an empty farm cell".to_string());
    }
    // Affordability is validated before any transfer: a refused build is
    // atomic (no food moves to the actor, no room is built).
    if owner.supply.get(Good::Food) < 1
        || owner.supply.get(material_good) < material_amount
        || owner.supply.get(Good::Reed) < 2
    {
        return Err("D128 owner cannot afford the room cost".to_string());
    }
    // Pay 1 food to the acting player (inter-player payment, not to the supply).
    owner.supply.pay(Good::Food, 1)?;
    actor.supply.gain(Good::Food, 1);
    owner.supply.pay(material_good, material_amount)?;
    owner.supply.pay(Good::Reed, 2)?;
    owner.farm[cell].tile = Tile::Room;
    Ok(cell)
}

/// D149 臨時労働者 (Casual Worker): when another player uses Quarry, the owner may gain 1
/// food or build 1 stable without paying wood (exclusive choice).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum D149Choice {
    Food,
    Stable,
}

/// Legal farm cells for D149's printed 「木材を支払わずに厩1を建設」 in farm
/// order. The printed text sets no placement restriction, so every ordinary
/// legal stable site qualifies (`StablePlacementScope::AnySite`): an empty
/// farmyard cell or a pasture cell, no stable already standing there, fewer
/// than four stables committed, and no future-locked cell. An empty result
/// means the stable branch is not performable and the owner may only take the
/// 1 food or decline.
pub fn d149_stable_sites(owner: &Player) -> Vec<usize> {
    crate::engine::free_stable_site_candidates(owner, crate::cards::StablePlacementScope::AnySite)
}

/// D149 臨時労働者 (Casual Worker): when another player uses Quarry, the owner
/// may gain 1 food or build 1 stable without paying wood (exclusive choice).
///
/// This variant keeps the original convenience contract: the caller passes
/// only the printed branch and a stable lands on the first legal cell. The
/// engine's live path always names the cell (see
/// [`d149_casual_worker_with_cell`]) so the owner's placement is a genuine
/// choice instead of an implicit first-cell default.
pub fn d149_casual_worker(
    owner: &mut Player,
    actor: usize,
    owner_seat: usize,
    space: Space,
    choice: D149Choice,
) -> Result<(), String> {
    d149_casual_worker_with_cell(owner, actor, owner_seat, space, choice, None)
}

/// D149 臨時労働者 (Casual Worker) resolution with an explicit stable cell.
///
/// Everything is re-validated here, at answer time, so a stale or forged
/// receipt cannot mutate the board: the trigger must be another player's use
/// of one of the two quarries, and `cell` must still be one of
/// [`d149_stable_sites`]'s legal cells. The stable is free (no wood moves).
pub fn d149_casual_worker_with_cell(
    owner: &mut Player,
    actor: usize,
    owner_seat: usize,
    space: Space,
    choice: D149Choice,
    cell: Option<usize>,
) -> Result<(), String> {
    if actor == owner_seat {
        return Err("D149 triggers only when another player uses Quarry".to_string());
    }
    if !matches!(space, Space::WesternQuarry | Space::EasternQuarry) {
        return Err("D149 triggers only on a Quarry accumulation space".to_string());
    }
    match choice {
        D149Choice::Food => {
            if cell.is_some() {
                return Err("D149 gains 1 food without a farm-cell target".to_string());
            }
            owner.supply.gain(Good::Food, 1);
        }
        D149Choice::Stable => {
            let sites = d149_stable_sites(owner);
            let chosen = match cell {
                Some(cell) => {
                    if !sites.contains(&cell) {
                        return Err(
                            "D149 stable location is not a legal empty farm cell".to_string()
                        );
                    }
                    cell
                }
                None => *sites
                    .first()
                    .ok_or_else(|| "D149 has no legal farm cell for a stable".to_string())?,
            };
            // The printed stable is free: the canonical build path still
            // charges wood, so it is called with a zero price.
            crate::engine::build_free_stable(owner, chosen, 0)?;
        }
    }
    Ok(())
}

/// D161 キャベツ買い (Cabbage Buyer): when any player (including the owner) renovates and
/// then builds an improvement, the owner may buy 1 vegetable for 3/2/1 food (none/small/major
/// improvement).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum D161ImprovementSize {
    None,
    Minor,
    Major,
}

/// Where a minor improvement played during `Detail::RenovateAndPlayMinor`
/// actually landed after post-play handling.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum D161MinorDestination {
    PlayedArea,
    LeftNeighborHand { seat: usize },
}

/// Frozen receipt describing the improvement built by the renovation action
/// itself (never inferred by diffing unrelated in-scan triggers such as E027).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum D161RenovationReceipt {
    None,
    Minor {
        card_id: String,
        destination: D161MinorDestination,
    },
    Major {
        improvement: crate::model::Improvement,
    },
}

impl D161RenovationReceipt {
    pub fn size(&self) -> D161ImprovementSize {
        match self {
            Self::None => D161ImprovementSize::None,
            Self::Minor { .. } => D161ImprovementSize::Minor,
            Self::Major { .. } => D161ImprovementSize::Major,
        }
    }
}

/// The printed food price of D161's 1 vegetable for each improvement size.
pub fn d161_price(size: D161ImprovementSize) -> u32 {
    match size {
        D161ImprovementSize::None => 3,
        D161ImprovementSize::Minor => 2,
        D161ImprovementSize::Major => 1,
    }
}

/// Derive D161's improvement receipt strictly from the executed renovation
/// action and post-play zone state, avoiding snapshot-diff mispricing of
/// pass-left minors (e.g. B007) or unrelated in-scan free builds (e.g. E027).
///
/// Returns `Ok(None)` when the executed action cannot be matched to one
/// unambiguous tier — including a `RenovateAndPlayMinor` card that declares
/// `OnPlayBuildMajorImprovement` and also added a major improvement, because
/// the simultaneous major+minor pricing ruling is intentionally unresolved.
pub fn d161_renovation_receipt(
    action: Option<&crate::engine::Action>,
    card_set: &crate::cards::CardSet,
    actor: usize,
    previous: &Player,
    actor_player: &Player,
    cards: &crate::cards::CardState,
    player_count: usize,
) -> Result<Option<D161RenovationReceipt>, String> {
    use crate::cards::{CardEffect, CardKind};
    use crate::engine::Detail;
    use crate::post_play_destination::{
        effective_post_play_target, left_neighbor_seat, PostPlayTarget,
    };
    let Some(action) = action else {
        return Ok(Some(D161RenovationReceipt::None));
    };
    match (action.space, &action.detail) {
        (
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: Some(improvement),
                ..
            }
            | Detail::RenovateDetailed {
                bonus_improvement: Some(improvement),
                ..
            },
        ) => {
            if actor_player.improvements.contains(improvement)
                && !previous.improvements.contains(improvement)
            {
                Ok(Some(D161RenovationReceipt::Major {
                    improvement: *improvement,
                }))
            } else {
                Ok(None)
            }
        }
        (Space::HouseRedevelopment, Detail::RenovateAndPlayMinor { card_id, .. }) => {
            let Some(def) = card_set.definition(card_id) else {
                return Ok(None);
            };
            if !matches!(def.kind, CardKind::MinorImprovement) {
                return Ok(None);
            }
            // Simultaneous major+minor price ruling is explicitly unresolved:
            // do not silently pick the major tier.
            let built_major_on_play = def
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::OnPlayBuildMajorImprovement { .. }))
                && actor_player
                    .improvements
                    .iter()
                    .any(|improvement| !previous.improvements.contains(improvement));
            if built_major_on_play {
                return Ok(None);
            }
            let still_in_actor_hand = cards
                .hands
                .get(actor)
                .is_some_and(|hand| hand.iter().any(|id| id == card_id));
            if still_in_actor_hand || previous.played_cards.iter().any(|id| id == card_id) {
                return Ok(None);
            }
            let destination = match effective_post_play_target(def) {
                PostPlayTarget::LeftNeighborHand => {
                    if let Some(seat) = left_neighbor_seat(actor, player_count) {
                        let in_left_hand = cards
                            .hands
                            .get(seat)
                            .is_some_and(|hand| hand.iter().any(|id| id == card_id));
                        if !in_left_hand {
                            return Ok(None);
                        }
                        D161MinorDestination::LeftNeighborHand { seat }
                    } else {
                        if !actor_player.played_cards.iter().any(|id| id == card_id) {
                            return Ok(None);
                        }
                        D161MinorDestination::PlayedArea
                    }
                }
                _ => {
                    if !actor_player.played_cards.iter().any(|id| id == card_id) {
                        return Ok(None);
                    }
                    D161MinorDestination::PlayedArea
                }
            };
            Ok(Some(D161RenovationReceipt::Minor {
                card_id: card_id.clone(),
                destination,
            }))
        }
        (
            Space::HouseRedevelopment | Space::FarmRedevelopment,
            Detail::Renovate {
                bonus_improvement: None,
                ..
            }
            | Detail::RenovateDetailed {
                bonus_improvement: None,
                ..
            }
            | Detail::SubstituteBakeBread
            | Detail::BakeWithSources { .. },
        ) => Ok(Some(D161RenovationReceipt::None)),
        _ => Ok(Some(D161RenovationReceipt::None)),
    }
}

pub fn d161_buy_vegetable(owner: &mut Player, size: D161ImprovementSize) -> Result<(), String> {
    let price = d161_price(size);
    owner.supply.pay(Good::Food, price)?;
    owner.supply.gain(Good::Vegetable, 1);
    Ok(())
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
    fn a150_stagehand_builds_stable_on_other_traveling_players() {
        let mut owner = Player::new(0, 2);
        owner.supply.set(Good::Wood, 2);

        let choice = a150_on_other_traveling_players(
            &mut owner,
            1,
            0,
            Space::TravelingPlayers,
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
    fn a156_buyer_gains_stone_from_common_stock_for_food_gift() {
        let mut owner = Player::new(0, 2);
        owner.supply.set(Good::Food, 1);
        let mut other = Player::new(1, 2);

        let gained = a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::WesternQuarry)
            .expect("Buyer gift on Western Quarry");
        assert_eq!(gained, A156GainedItem::Good(Good::Stone));
        assert_eq!(owner.supply.get(Good::Food), 0, "owner paid 1 food");
        assert_eq!(other.supply.get(Good::Food), 3, "actor received 1 food");
        assert_eq!(
            owner.supply.get(Good::Stone),
            1,
            "owner gained stone from the common stock"
        );
        assert_eq!(
            other.supply.get(Good::Stone),
            0,
            "actor keeps their supply untouched"
        );
    }

    #[test]
    fn a156_buyer_rejects_wrong_space_and_self_use() {
        let mut owner = Player::new(0, 2);
        owner.supply.set(Good::Food, 1);
        let mut other = Player::new(1, 2);

        assert!(a156_buy_from_space(&mut owner, &mut other, 1, 0, Space::Forest).is_err());
        assert!(a156_buy_from_space(&mut owner, &mut other, 0, 0, Space::ReedBank).is_err());
        assert_eq!(
            owner.supply.get(Good::Food),
            1,
            "no payment on wrong trigger"
        );
        assert_eq!(other.supply.get(Good::Food), 2, "no gift on wrong trigger");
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
