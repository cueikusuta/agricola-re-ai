//! On-play immediate actions, exchanges, purchases, and constructions
//! (Issue #573 / Kanban `t_b3cca13c`, 15 cards):
//! - `A027` 窯置き場 (Oven Site)
//! - `B088` 成功者 (Achiever / High Flyer) — deferred, see below
//! - `B123` 屋根付け (Roofer)
//! - `B127` 女たらし (Lothario)
//! - `B167` 厩舎長 (Stable Master)
//! - `C095` カゴ編み (Basket Weaver)
//! - `C127` 愛人 (Lover)
//! - `C165` 獲物捕り (Game Catcher)
//! - `D095` 現場監督 (Site Manager)
//! - `E078` 手品 (Sleight of Hand)
//! - `E094` 預言者 (Prophet) — deferred, see below
//! - `E097` 受益者 (Beneficiary) — deferred, see below
//! - `E106` 急ぎの売り手 (Hasty Seller)
//! - `E127` 勤勉な農夫 (Diligent Farmer)
//! - `E138` 家畜の専門家 (Livestock Expert)
//!
//! `B088` / `E094` / `E097` are NOT defined in `src/cards` (not distributed):
//! their follow-up grants (Build Fences after the renovate steps; extra
//! occupation / minor-improvement play for `E097`) need the shared
//! grant_action base (`PendingKind::GrantAction` BuildFences and the
//! occupation-play grant, PR #917), and fence-edge selection is a player
//! decision that an immediate effect cannot express. Until that base lands in
//! main, only their renovate / prerequisite steps are implemented here as
//! helpers, and the specs record the grants as unresolved
//! (`data/bga-card-specs/{B088,E094,E097}.json`; rule decision 2026-12-18,
//! option A).

use serde::{Deserialize, Serialize};

use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet};
use crate::model::{Animal, Crop, Good, House, Improvement, Player, Tile};

const FARM_ROWS: usize = 3;
const FARM_COLS: usize = 5;
const HARVEST_ROUNDS: [u8; 6] = [4, 7, 9, 11, 13, 14];
pub(crate) const C127_NOT_EXECUTABLE: &str =
    "C127 needs one food per unstarted round and fewer than five family members";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImmediateOnPlayKind {
    A027OvenSite,
    B088AchieverRenovate,
    B123RooferStonePerRoom,
    B127LotharioFamilyGrowth,
    B167StableMasterThreeAnimals,
    C095BasketWeaver,
    C127LoverFamilyGrowth,
    C165GameCatcher,
    D095SiteManager,
    E078SleightOfHand,
    E094ProphetRenovate,
    E097BeneficiaryThirdOcc,
    E106HastySeller,
    E127DiligentFarmerFreeRoom,
    E138LivestockExpert,
}

fn add_good(player: &mut Player, good: Good, amount: u32) {
    if amount == 0 {
        return;
    }
    let cur = player.supply.get(good);
    player.supply.set(good, cur + amount);
}

fn can_afford(player: &Player, cost: &[(Good, u32)]) -> bool {
    cost.iter().all(|&(g, n)| player.supply.get(g) >= n)
}

fn try_pay(player: &mut Player, cost: &[(Good, u32)]) -> bool {
    if !can_afford(player, cost) {
        return false;
    }
    for &(g, n) in cost {
        if n > 0 && player.supply.pay(g, n).is_err() {
            return false;
        }
    }
    true
}

fn remove_one_animal(player: &mut Player, animal: Animal) -> bool {
    for pasture in &mut player.pastures {
        if pasture.animal == Some(animal) && pasture.quantity > 0 {
            pasture.quantity -= 1;
            if pasture.quantity == 0 {
                pasture.animal = None;
            }
            return true;
        }
    }
    for cell in &mut player.farm {
        if cell.stable_animal == Some(animal) {
            if cell.stable_extra > 0 {
                cell.stable_extra -= 1;
            } else {
                cell.stable_animal = None;
            }
            return true;
        }
    }
    if player.pet == Some(animal) {
        player.pet = None;
        return true;
    }
    false
}

/// Prerequisite for `A027` 窯置き場: owner must have BOTH a Fireplace (`Fireplace2` or `Fireplace3`)
/// AND a Cooking Hearth (`Hearth4` or `Hearth5`).
pub fn has_fireplace_and_cooking_hearth(player: &Player) -> bool {
    let has_fireplace = player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Fireplace2 | Improvement::Fireplace3));
    let has_hearth = player
        .improvements
        .iter()
        .any(|i| matches!(i, Improvement::Hearth4 | Improvement::Hearth5));
    has_fireplace && has_hearth
}

/// Returns the number of harvest rounds remaining including `current_round` (`C165`).
pub fn remaining_harvests(current_round: u8) -> u32 {
    HARVEST_ROUNDS
        .iter()
        .filter(|&&r| r >= current_round)
        .count() as u32
}

/// Returns the number of unstarted rounds remaining after `current_round` (`C127`).
pub const fn unstarted_rounds(current_round: u8) -> u32 {
    14u8.saturating_sub(current_round) as u32
}

/// Counts scoring categories at their maximum 4 points (`E127` 勤勉な農夫),
/// including fenced stables (4 fenced stables = 4 points).
pub fn max_four_point_categories(player: &Player) -> usize {
    let fields = player.fields();
    let pastures = player.pastures.len();
    let mut grain = player.supply.get(Good::Grain);
    let mut veg = player.supply.get(Good::Vegetable);
    let mut fenced_stables = 0usize;
    for cell in &player.farm {
        match cell.tile {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining,
            } => grain += u32::from(remaining),
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining,
            } => veg += u32::from(remaining),
            Tile::Pasture { .. } if cell.stable => fenced_stables += 1,
            _ => {}
        }
    }
    let sheep = player.animal_count(Animal::Sheep);
    let boar = player.animal_count(Animal::Boar);
    let cattle = player.animal_count(Animal::Cattle);

    let checks = [
        fields >= 5,
        pastures >= 4,
        grain >= 8,
        veg >= 4,
        sheep >= 8,
        boar >= 7,
        cattle >= 6,
        fenced_stables >= 4,
    ];
    checks.into_iter().filter(|&ok| ok).count()
}

fn find_adjacent_room_site(player: &Player) -> Option<usize> {
    for idx in 0..player.farm.len() {
        if player.farm[idx].tile != Tile::Empty
            || player.farm[idx].stable
            || crate::cards::future_site_locked(player, idx)
        {
            continue;
        }
        let r = idx / FARM_COLS;
        let c = idx % FARM_COLS;
        let mut adj_room = false;
        if r > 0 && player.farm[(r - 1) * FARM_COLS + c].tile == Tile::Room {
            adj_room = true;
        }
        if r + 1 < FARM_ROWS && player.farm[(r + 1) * FARM_COLS + c].tile == Tile::Room {
            adj_room = true;
        }
        if c > 0 && player.farm[r * FARM_COLS + (c - 1)].tile == Tile::Room {
            adj_room = true;
        }
        if c + 1 < FARM_COLS && player.farm[r * FARM_COLS + (c + 1)].tile == Tile::Room {
            adj_room = true;
        }
        if adj_room {
            return Some(idx);
        }
    }
    None
}

fn grant_animals_best_effort(
    player: &mut Player,
    card_set: &CardSet,
    grants: &[(Animal, u32)],
) -> Result<(), String> {
    for &(animal, amount) in grants {
        if amount == 0 {
            continue;
        }
        let plan = crate::card_events::auto_animal_plan(player, animal, amount);
        crate::engine::place_animals(player, &plan, amount, &card_set.definitions)?;
        crate::card_events::award_animal_acquisition_bonuses(card_set, player)?;
    }
    Ok(())
}

/// `A027` 窯置き場: gain 2 wood, then optionally build ClayOven or StoneOven from `market`
/// for 1 clay + 1 stone (prefers StoneOven if available).
pub fn apply_a027_oven_site(
    player: &mut Player,
    market: &mut Vec<Improvement>,
) -> Option<Improvement> {
    add_good(player, Good::Wood, 2);
    let cost = [(Good::Clay, 1), (Good::Stone, 1)];
    if !can_afford(player, &cost) {
        return None;
    }
    for target in [Improvement::StoneOven, Improvement::ClayOven] {
        if let Some(pos) = market.iter().position(|&imp| imp == target) {
            if try_pay(player, &cost) {
                market.remove(pos);
                player.improvements.push(target);
                return Some(target);
            }
        }
    }
    None
}

/// `B088` 成功者: if house has exactly 2 rooms, renovate immediately for free (`Wood->Clay` or `Clay->Stone`).
///
/// Renovation step only. The printed follow-up Build Fences grant is deferred
/// until the shared grant_action base (PR #917) lands in main; the card is not
/// defined in `src/cards` yet (see the module docs).
pub fn apply_b088_achiever_renovate(player: &mut Player) -> bool {
    if player.rooms() != 2 {
        return false;
    }
    match player.house {
        House::Wood => {
            player.house = House::Clay;
            true
        }
        House::Clay => {
            player.house = House::Stone;
            true
        }
        House::Stone => false,
    }
}

/// `B123` 屋根付け: optionally pay 1 food to gain `rooms()` stone.
pub fn apply_b123_roofer(player: &mut Player) -> u32 {
    let rooms = player.rooms() as u32;
    if rooms == 0 || !try_pay(player, &[(Good::Food, 1)]) {
        return 0;
    }
    add_good(player, Good::Stone, rooms);
    rooms
}

/// `B127` 女たらし: if `round >= 5` and `family < 5`, pay 1 stone + 1 grain + 1 veg + 1 sheep
/// to grow family without room.
pub fn apply_b127_lothario(player: &mut Player, round: u8) -> bool {
    if round < 5 || player.family >= 5 || player.animal_count(Animal::Sheep) == 0 {
        return false;
    }
    let cost = [(Good::Stone, 1), (Good::Grain, 1), (Good::Vegetable, 1)];
    if !can_afford(player, &cost) {
        return false;
    }
    if !try_pay(player, &cost) {
        return false;
    }
    if !remove_one_animal(player, Animal::Sheep) {
        return false;
    }
    player.family += 1;
    player.newborns += 1;
    true
}

/// One legal single-animal placement for `animal`: every free pasture of its
/// species, every usable unfenced stable, an empty pet slot and every card
/// holding space that accepts it. Card holdings (C011 and similar) are part of
/// the farm's animal accommodation, so B167 counts them too.
fn b167_candidate_plans(player: &Player, animal: Animal) -> Vec<crate::engine::AnimalPlan> {
    let empty = crate::engine::AnimalPlan {
        animal,
        to_pastures: vec![],
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard: 0,
        to_cards: vec![],
    };
    let mut plans = Vec::new();
    for pasture in &player.pastures {
        if pasture.animal.is_some() && pasture.animal != Some(animal) {
            continue;
        }
        if player.pasture_capacity(pasture) > pasture.quantity {
            let mut plan = empty.clone();
            plan.to_pastures.push((pasture.id, 1));
            plans.push(plan);
        }
    }
    for (index, cell) in player.farm.iter().enumerate() {
        if !cell.stable || !matches!(cell.tile, crate::model::Tile::Empty) {
            continue;
        }
        if cell.stable_animal.is_some() && cell.stable_animal != Some(animal) {
            continue;
        }
        let mut plan = empty.clone();
        plan.to_stables.push(index);
        plans.push(plan);
    }
    if player.pet.is_none() && !player.forbids_house_animals() {
        let mut plan = empty.clone();
        plan.pet = true;
        plans.push(plan);
    }
    for holding in &player.card_animal_holdings {
        let mut plan = empty.clone();
        plan.to_cards.push(crate::engine::CardAnimalMove {
            card_id: holding.card_id.clone(),
            quantity: 1,
        });
        plans.push(plan);
    }
    plans
}

fn search_b167_plans(
    player: &Player,
    card_set: &CardSet,
    order: &[Animal],
    plans: &mut Vec<crate::engine::AnimalPlan>,
) -> bool {
    let Some((&animal, rest)) = order.split_first() else {
        return true;
    };
    for plan in b167_candidate_plans(player, animal) {
        let mut trial = player.clone();
        if crate::engine::place_animals(&mut trial, &plan, 1, &card_set.definitions).is_err() {
            continue;
        }
        plans.push(plan);
        if search_b167_plans(&trial, card_set, rest, plans) {
            return true;
        }
        plans.pop();
    }
    false
}

/// `B167` 厩舎長: the placement plans that house 1 sheep, 1 boar and 1 cattle
/// at the same time, or `None` when no arrangement fits. Every species order
/// is tried because a greedy first-fit can miss a legal layout (an empty
/// pasture listed before the owner's sheep pasture, or a card holding space
/// such as C011 that can take any of the three animals).
pub fn b167_bundle_plans(
    player: &Player,
    card_set: &CardSet,
) -> Option<Vec<crate::engine::AnimalPlan>> {
    const ORDERS: [[Animal; 3]; 6] = [
        [Animal::Sheep, Animal::Boar, Animal::Cattle],
        [Animal::Sheep, Animal::Cattle, Animal::Boar],
        [Animal::Boar, Animal::Sheep, Animal::Cattle],
        [Animal::Boar, Animal::Cattle, Animal::Sheep],
        [Animal::Cattle, Animal::Sheep, Animal::Boar],
        [Animal::Cattle, Animal::Boar, Animal::Sheep],
    ];
    for order in ORDERS {
        let mut plans = Vec::with_capacity(3);
        if search_b167_plans(player, card_set, &order, &mut plans) {
            return Some(plans);
        }
    }
    None
}

/// Whether `B167` 厩舎長's optional pay-2-food bundle can be offered: the
/// owner holds 2 food and all three animals can be housed at once
/// (all-or-nothing, per-species homes).
pub fn b167_stable_master_available(player: &Player, card_set: &CardSet) -> bool {
    if player.supply.get(Good::Food) < 2 {
        return false;
    }
    b167_bundle_plans(player, card_set).is_some()
}

/// `B167` 厩舎長: pay 2 food to gain 1 sheep + 1 boar + 1 cattle ONLY IF all 3 can be housed.
pub fn apply_b167_stable_master(player: &mut Player, card_set: &CardSet) -> Result<bool, String> {
    if player.supply.get(Good::Food) < 2 {
        return Ok(false);
    }
    let Some(plans) = b167_bundle_plans(player, card_set) else {
        return Ok(false);
    };
    let mut trial = player.clone();
    if !try_pay(&mut trial, &[(Good::Food, 2)]) {
        return Ok(false);
    }
    for plan in &plans {
        crate::engine::place_animals(&mut trial, plan, 1, &card_set.definitions)?;
    }
    *player = trial;
    crate::card_events::award_animal_acquisition_bonuses(card_set, player)?;
    Ok(true)
}

/// `C095` カゴ編み: build Basketry from `market` paying 1 stone + 1 reed.
pub fn apply_c095_basket_weaver(player: &mut Player, market: &mut Vec<Improvement>) -> bool {
    let cost = [(Good::Stone, 1), (Good::Reed, 1)];
    let Some(pos) = market.iter().position(|&imp| imp == Improvement::Basketry) else {
        return false;
    };
    if !try_pay(player, &cost) {
        return false;
    }
    market.remove(pos);
    player.improvements.push(Improvement::Basketry);
    true
}

/// Whether `C127` 愛人 can resolve: the family may still grow and `food` covers
/// every unstarted round.
fn can_apply_c127_lover(family: u8, food: u32, round: u8) -> bool {
    family < 5 && food >= unstarted_rounds(round)
}

/// Whether `card`'s mandatory immediate effect can resolve with the `food` left
/// after its play fee. Both halves of `C127` 愛人 are mandatory, so an owner who
/// cannot pay or cannot grow may not play the card at all.
pub(crate) fn mandatory_on_play_executable(
    card: &CardDefinition,
    family: u8,
    food: u32,
    round: u8,
) -> bool {
    card.effects.iter().all(|effect| {
        let CardEffect::OnPlayImmediateAction { kind } = effect else {
            return true;
        };
        *kind != ImmediateOnPlayKind::C127LoverFamilyGrowth
            || can_apply_c127_lover(family, food, round)
    })
}

/// `C127` 愛人: pay `unstarted_rounds(round)` food to grow family without room.
pub fn apply_c127_lover(player: &mut Player, round: u8) -> bool {
    if !can_apply_c127_lover(player.family, player.supply.get(Good::Food), round) {
        return false;
    }
    if !try_pay(player, &[(Good::Food, unstarted_rounds(round))]) {
        return false;
    }
    player.family += 1;
    player.newborns += 1;
    true
}

/// `C165` 獲物捕り: pay `remaining_harvests(round)` food to gain 1 cattle + 1 boar.
pub fn apply_c165_game_catcher(
    player: &mut Player,
    card_set: &CardSet,
    round: u8,
) -> Result<bool, String> {
    let food_cost = remaining_harvests(round);
    if !try_pay(player, &[(Good::Food, food_cost)]) {
        return Ok(false);
    }
    grant_animals_best_effort(player, card_set, &[(Animal::Cattle, 1), (Animal::Boar, 1)])?;
    Ok(true)
}

/// Computes whether `imp` can be paid by `player` with at most 1 of each building resource
/// substituted with 1 food (`D095` 現場監督), returning the exact payment plan if affordable.
pub fn d095_payment_plan(player: &Player, imp: Improvement) -> Option<Vec<(Good, u32)>> {
    let mut plan = Vec::new();
    let mut food_needed = 0u32;
    for (good, need) in imp.cost() {
        let have = player.supply.get(good);
        if have >= need {
            plan.push((good, need));
        } else if matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
            && have + 1 >= need
        {
            if have > 0 {
                plan.push((good, have));
            }
            food_needed += 1;
        } else {
            return None;
        }
    }
    if food_needed > 0 {
        if player.supply.get(Good::Food) < food_needed {
            return None;
        }
        plan.push((Good::Food, food_needed));
    }
    Some(plan)
}

/// `D095` 現場監督: build the highest-VP affordable Major Improvement from `market`,
/// substituting up to 1 of each building resource with 1 food.
pub fn apply_d095_site_manager(
    player: &mut Player,
    market: &mut Vec<Improvement>,
) -> Option<Improvement> {
    let best = market
        .iter()
        .enumerate()
        .filter_map(|(idx, &imp)| d095_payment_plan(player, imp).map(|plan| (idx, imp, plan)))
        .max_by_key(|&(_, imp, _)| imp.points())?;
    let (pos, imp, plan) = best;
    if !try_pay(player, &plan) {
        return None;
    }
    market.remove(pos);
    player.improvements.push(imp);
    Some(imp)
}

/// `E078` 手品: requires at least 3 played occupations; on play, optionally
/// exchange up to `max_count` (4) building resources 1:1 into other building
/// resources. Atomic on error.
pub fn apply_e078_sleight_of_hand(
    player: &mut Player,
    played_occupations: u32,
    exchanges: &[(Good, Good)],
    max_count: usize,
) -> Result<usize, String> {
    if played_occupations < crate::on_play_immediate_ops::SLEIGHT_OF_HAND_MIN_OCCUPATIONS {
        return Err(format!(
            "E078 requires at least {} played occupations (has {})",
            crate::on_play_immediate_ops::SLEIGHT_OF_HAND_MIN_OCCUPATIONS,
            played_occupations
        ));
    }
    if exchanges.len() > max_count {
        return Err(format!("E078 allows at most {max_count} exchanges"));
    }
    let is_bldg = |g: Good| matches!(g, Good::Wood | Good::Clay | Good::Reed | Good::Stone);
    let mut trial = player.clone();
    for &(from, to) in exchanges {
        if !is_bldg(from) || !is_bldg(to) || from == to {
            return Err("E078 requires distinct building resources".into());
        }
        if trial.supply.pay(from, 1).is_err() {
            return Err("insufficient building resource for E078 exchange".into());
        }
        add_good(&mut trial, to, 1);
    }
    *player = trial;
    Ok(exchanges.len())
}

/// `E094` 預言者: perform immediate normal-cost Renovate (`1 Reed + rooms * (Clay|Stone)`).
///
/// Renovation step only. The printed follow-up Build Fences grant is deferred
/// until the shared grant_action base (PR #917) lands in main; the card is not
/// defined in `src/cards` yet (see the module docs).
pub fn apply_e094_prophet_renovate(player: &mut Player) -> bool {
    let rooms = player.rooms() as u32;
    let (next_house, mat) = match player.house {
        House::Wood => (House::Clay, Good::Clay),
        House::Clay => (House::Stone, Good::Stone),
        House::Stone => return false,
    };
    let cost = [(Good::Reed, 1), (mat, rooms)];
    if !try_pay(player, &cost) {
        return false;
    }
    player.house = next_house;
    true
}

/// `E097` 受益者: returns `true` if `player` has exactly 3 occupations in front (eligible for bonus play).
///
/// Prerequisite/eligibility check only. The printed extra occupation /
/// minor-improvement play grant is deferred until the shared grant_action
/// base (occupation-play grant, PR #917) lands in main; the card is not
/// defined in `src/cards` yet (see the module docs).
pub fn e097_is_third_occupation(card_set: &CardSet, player: &Player) -> bool {
    let occ_count = player
        .played_cards
        .iter()
        .filter(|id| {
            card_set
                .definition(id)
                .is_some_and(|c| c.kind == CardKind::Occupation)
        })
        .count();
    occ_count == 3
}

/// `E106` 急ぎの売り手: sell up to `player.family` building resources for food
/// (`Wood/Clay -> 2 Food`, `Reed/Stone -> 3 Food`).
pub fn apply_e106_hasty_seller(player: &mut Player, goods: &[Good]) -> Result<u32, String> {
    if goods.len() > usize::from(player.family) {
        return Err("E106 cannot sell more resources than family size".into());
    }
    let mut trial = player.clone();
    let mut food_gained = 0u32;
    for &g in goods {
        let rate = match g {
            Good::Wood | Good::Clay => 2u32,
            Good::Reed | Good::Stone => 3u32,
            _ => return Err("E106 only sells building resources".into()),
        };
        if trial.supply.pay(g, 1).is_err() {
            return Err("insufficient resource for E106 sale".into());
        }
        food_gained += rate;
    }
    add_good(&mut trial, Good::Food, food_gained);
    *player = trial;
    Ok(food_gained)
}

/// `E127` 勤勉な農夫: if at least 3 scoring categories are at maximum 4 points, build 1 free room.
pub fn apply_e127_diligent_farmer(player: &mut Player) -> Option<usize> {
    if max_four_point_categories(player) < 3 {
        return None;
    }
    let site = find_adjacent_room_site(player)?;
    player.farm[site].tile = Tile::Room;
    Some(site)
}

/// `E138` 家畜の専門家: if `round <= 11`, double the count of one animal species (auto-picks
/// the species with highest existing count, tie-break Cattle > Boar > Sheep).
pub fn apply_e138_livestock_expert(
    player: &mut Player,
    card_set: &CardSet,
    round: u8,
) -> Result<Option<(Animal, u32)>, String> {
    if round > 11 {
        return Ok(None);
    }
    let best = [Animal::Cattle, Animal::Boar, Animal::Sheep]
        .into_iter()
        .map(|a| (a, player.animal_count(a)))
        .filter(|&(_, n)| n > 0)
        .max_by_key(|&(_, n)| n);
    let Some((animal, count)) = best else {
        return Ok(None);
    };
    grant_animals_best_effort(player, card_set, &[(animal, count)])?;
    Ok(Some((animal, count)))
}

/// Optional on-play purchases (B123/B127) are offered once by the post-play
/// scan as an accept/decline decision instead of being applied greedily.
pub fn is_deferred_optional_on_play(kind: ImmediateOnPlayKind) -> bool {
    matches!(
        kind,
        ImmediateOnPlayKind::B123RooferStonePerRoom | ImmediateOnPlayKind::B127LotharioFamilyGrowth
    )
}

/// Unified dispatcher called from `card_events/resolve.rs` and `cards/mod.rs`.
pub fn resolve_immediate_on_play(
    player: &mut Player,
    card_set: &CardSet,
    market: Option<&mut Vec<Improvement>>,
    round: u8,
    kind: ImmediateOnPlayKind,
) -> Result<(), String> {
    match kind {
        ImmediateOnPlayKind::A027OvenSite => {
            if let Some(m) = market {
                apply_a027_oven_site(player, m);
            } else {
                add_good(player, Good::Wood, 2);
            }
        }
        // B088/E094/E097 have no `src/cards` definition yet (grant portions
        // deferred to the grant_action base, PR #917); the arms below only
        // run their renovate / eligibility steps.
        ImmediateOnPlayKind::B088AchieverRenovate => {
            apply_b088_achiever_renovate(player);
        }
        ImmediateOnPlayKind::B123RooferStonePerRoom => {
            apply_b123_roofer(player);
        }
        ImmediateOnPlayKind::B127LotharioFamilyGrowth => {
            apply_b127_lothario(player, round);
        }
        ImmediateOnPlayKind::B167StableMasterThreeAnimals => {
            // B167 厩舎長: the printed 「食料2を払えば」 bundle is optional, so
            // it is offered as a decision by `card_events/dispatch/play.rs`
            // and applied only on acceptance; the one-shot headless path
            // declines (never spend food without a decision).
        }
        ImmediateOnPlayKind::C095BasketWeaver => {
            if let Some(m) = market {
                apply_c095_basket_weaver(player, m);
            }
        }
        ImmediateOnPlayKind::C127LoverFamilyGrowth => {
            // Legality rejects this earlier; never keep the card for nothing.
            if !apply_c127_lover(player, round) {
                return Err(C127_NOT_EXECUTABLE.into());
            }
        }
        ImmediateOnPlayKind::C165GameCatcher => {
            if !apply_c165_game_catcher(player, card_set, round)? {
                return Err(format!(
                    "C165 requires {} food for the remaining harvests",
                    remaining_harvests(round)
                ));
            }
        }
        ImmediateOnPlayKind::D095SiteManager => {
            if let Some(m) = market {
                apply_d095_site_manager(player, m);
            }
        }
        ImmediateOnPlayKind::E078SleightOfHand => {
            // Optional player-chosen 1:1 building resource exchange (no-op in auto mode).
        }
        ImmediateOnPlayKind::E094ProphetRenovate => {
            apply_e094_prophet_renovate(player);
        }
        ImmediateOnPlayKind::E097BeneficiaryThirdOcc => {
            // Optional bonus occ/minor play when played as 3rd occupation (eligibility helper exposed).
            let _ = e097_is_third_occupation(card_set, player);
        }
        ImmediateOnPlayKind::E106HastySeller => {
            // Optional player-chosen resource sale (no-op in auto mode; explicit API provided).
        }
        ImmediateOnPlayKind::E127DiligentFarmerFreeRoom => {
            apply_e127_diligent_farmer(player);
        }
        ImmediateOnPlayKind::E138LivestockExpert => {
            apply_e138_livestock_expert(player, card_set, round)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Pasture;

    #[test]
    fn a027_prereq_and_discounted_oven_build() {
        let mut p = Player::new(0, 0);
        p.improvements.push(Improvement::Fireplace2);
        assert!(!has_fireplace_and_cooking_hearth(&p));
        p.improvements.push(Improvement::Hearth4);
        assert!(has_fireplace_and_cooking_hearth(&p));

        p.supply.set(Good::Clay, 1);
        p.supply.set(Good::Stone, 1);
        let mut market = vec![Improvement::ClayOven, Improvement::StoneOven];
        let built = apply_a027_oven_site(&mut p, &mut market);
        assert_eq!(built, Some(Improvement::StoneOven));
        assert_eq!(p.supply.get(Good::Wood), 2);
        assert_eq!(p.supply.get(Good::Clay), 0);
        assert_eq!(p.supply.get(Good::Stone), 0);
        assert!(p.improvements.contains(&Improvement::StoneOven));
    }

    #[test]
    fn b088_and_b123_and_b127_behavior() {
        let mut p = Player::new(0, 0);
        assert!(apply_b088_achiever_renovate(&mut p));
        assert_eq!(p.house, House::Clay);
        p.farm[1].tile = Tile::Room; // now 3 rooms -> B088 does not trigger
        assert!(!apply_b088_achiever_renovate(&mut p));

        p.supply.set(Good::Food, 1);
        assert_eq!(apply_b123_roofer(&mut p), 3);
        assert_eq!(p.supply.get(Good::Stone), 3);

        // B127: round 4 -> fails; round 5 with bundle + sheep -> succeeds
        p.supply.set(Good::Grain, 1);
        p.supply.set(Good::Vegetable, 1);
        p.pet = Some(Animal::Sheep);
        assert!(!apply_b127_lothario(&mut p, 4));
        assert!(apply_b127_lothario(&mut p, 5));
        assert_eq!(p.family, 3);
        assert_eq!(p.newborns, 1);
        assert_eq!(p.pet, None);
    }

    #[test]
    fn b167_requires_housing_for_all_three_animals() {
        let set = CardSet::default();
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Food, 2);
        // Only pet slot (1 animal capacity) -> cannot house all 3, must NOT pay food
        assert!(!apply_b167_stable_master(&mut p, &set).unwrap());
        assert_eq!(p.supply.get(Good::Food), 2);

        // Give 3 separate 1-cell pastures -> can house Sheep, Boar, Cattle
        for (i, cell) in [1usize, 2, 3].into_iter().enumerate() {
            let id = (i + 1) as u8;
            p.farm[cell].tile = Tile::Pasture { id };
            p.pastures.push(Pasture {
                id,
                cells: vec![cell],
                animal: None,
                quantity: 0,
            });
        }
        assert!(apply_b167_stable_master(&mut p, &set).unwrap());
        assert_eq!(p.supply.get(Good::Food), 0);
        assert_eq!(p.animal_count(Animal::Sheep), 1);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        assert_eq!(p.animal_count(Animal::Cattle), 1);
    }

    #[test]
    fn b167_finds_a_legal_layout_despite_pasture_order() {
        let set = CardSet::default();
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Food, 2);
        // The empty pasture is listed first; the owner's existing sheep pasture
        // is listed second and the pet slot is still free. A fixed
        // sheep-first order puts the sheep in the empty pasture and loses the
        // cattle, while boar-first fits: boar in the empty pasture, new sheep
        // in the sheep pasture, cattle in the pet slot.
        p.farm[1].tile = Tile::Pasture { id: 1 };
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![1],
            animal: None,
            quantity: 0,
        });
        p.farm[2].tile = Tile::Pasture { id: 2 };
        p.pastures.push(Pasture {
            id: 2,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        assert!(b167_stable_master_available(&p, &set));
        assert!(apply_b167_stable_master(&mut p, &set).unwrap());
        assert_eq!(p.supply.get(Good::Food), 0);
        assert_eq!(p.animal_count(Animal::Sheep), 2);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        assert_eq!(p.animal_count(Animal::Cattle), 1);
    }

    #[test]
    fn b167_counts_card_animal_holdings_as_housing() {
        let set = CardSet::default();
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Food, 2);
        p.pet = Some(Animal::Sheep);
        p.played_cards.push("C011".to_owned());
        p.card_animal_holdings
            .push(crate::card_animal_hold::CardAnimalHolding::new(
                "C011",
                crate::card_animal_hold::SlotKind::Mixed,
                crate::card_animal_hold::SlotCapacity::OnePerSpecies,
            ));
        assert!(b167_stable_master_available(&p, &set));
        assert!(apply_b167_stable_master(&mut p, &set).unwrap());
        assert_eq!(p.animal_count(Animal::Sheep), 2);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        assert_eq!(p.animal_count(Animal::Cattle), 1);
        assert_eq!(p.card_animal_holdings[0].animals.len(), 3);
    }

    #[test]
    fn c095_c127_c165_d095_behavior() {
        let set = CardSet::default();
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Stone, 1);
        p.supply.set(Good::Reed, 1);
        let mut market = vec![Improvement::Basketry, Improvement::Joinery];
        assert!(apply_c095_basket_weaver(&mut p, &mut market));
        assert!(p.improvements.contains(&Improvement::Basketry));

        // C127: round 11 -> 3 unstarted rounds -> costs 3 food
        p.supply.set(Good::Food, 3);
        assert!(apply_c127_lover(&mut p, 11));
        assert_eq!(p.family, 3);
        assert_eq!(p.supply.get(Good::Food), 0);

        // C165: round 13 -> 2 remaining harvests (13, 14) -> costs 2 food
        p.supply.set(Good::Food, 2);
        assert!(apply_c165_game_catcher(&mut p, &set, 13).unwrap());
        assert_eq!(p.supply.get(Good::Food), 0);

        // D095: Joinery costs Wood 2 + Stone 2; player has Wood 1 + Stone 1 + Food 2 -> affordable
        p.supply.set(Good::Wood, 1);
        p.supply.set(Good::Stone, 1);
        p.supply.set(Good::Food, 2);
        assert_eq!(
            apply_d095_site_manager(&mut p, &mut market),
            Some(Improvement::Joinery)
        );
        assert_eq!(p.supply.get(Good::Food), 0);
    }

    #[test]
    fn e078_sleight_of_hand_requires_three_played_occupations() {
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Wood, 4);
        assert_eq!(
            apply_e078_sleight_of_hand(&mut p, 2, &[(Good::Wood, Good::Stone)], 4),
            Err("E078 requires at least 3 played occupations (has 2)".to_owned())
        );
        assert_eq!(p.supply.get(Good::Wood), 4);
        assert_eq!(p.supply.get(Good::Stone), 0);

        assert_eq!(
            apply_e078_sleight_of_hand(
                &mut p,
                3,
                &[
                    (Good::Wood, Good::Stone),
                    (Good::Wood, Good::Clay),
                    (Good::Wood, Good::Reed),
                    (Good::Clay, Good::Stone),
                ],
                4,
            ),
            Ok(4)
        );
        assert_eq!(p.supply.get(Good::Wood), 1);
        assert_eq!(p.supply.get(Good::Clay), 0);
        assert_eq!(p.supply.get(Good::Reed), 1);
        assert_eq!(p.supply.get(Good::Stone), 2);
    }

    #[test]
    fn e078_e094_e106_e127_e138_behavior() {
        let set = CardSet::default();
        let mut p = Player::new(0, 0);
        p.supply.set(Good::Wood, 2);
        assert_eq!(
            apply_e078_sleight_of_hand(&mut p, 3, &[(Good::Wood, Good::Stone)], 4).unwrap(),
            1
        );
        assert_eq!(p.supply.get(Good::Stone), 1);

        // E106: sell 1 wood (2 food) + 1 stone (3 food) = 5 food (family=2)
        let food = apply_e106_hasty_seller(&mut p, &[Good::Wood, Good::Stone]).unwrap();
        assert_eq!(food, 5);
        assert_eq!(p.supply.get(Good::Food), 5);

        // E094: renovate Wood -> Clay for 1 reed + 2 clay
        p.supply.set(Good::Reed, 1);
        p.supply.set(Good::Clay, 2);
        assert!(apply_e094_prophet_renovate(&mut p));
        assert_eq!(p.house, House::Clay);

        // E127: 3 categories at 4 points (grain>=8, veg>=4, fields>=5) -> builds free room
        p.supply.set(Good::Grain, 8);
        p.supply.set(Good::Vegetable, 4);
        for idx in [10usize, 11, 12, 13, 14] {
            p.farm[idx].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        assert!(apply_e127_diligent_farmer(&mut p).is_some());
        assert_eq!(p.rooms(), 3);

        // E138: round 11 with 2 sheep in a 2-cell pasture -> doubles to 4 sheep
        p.farm[2].tile = Tile::Pasture { id: 1 };
        p.farm[3].tile = Tile::Pasture { id: 1 };
        p.pastures.push(Pasture {
            id: 1,
            cells: vec![2, 3],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        assert_eq!(
            apply_e138_livestock_expert(&mut p, &set, 11).unwrap(),
            Some((Animal::Sheep, 2))
        );
        assert_eq!(p.animal_count(Animal::Sheep), 4);
        assert_eq!(apply_e138_livestock_expert(&mut p, &set, 12).unwrap(), None);
    }
}
