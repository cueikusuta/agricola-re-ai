//! Shared board-item foundation for Issue #794:
//! 1. **Heterogeneous Item Placement on Any Action Space** — allows placing
//!    goods other than a space's native accumulating good on accumulating
//!    spaces (e.g. C093 stone on Forest/ClayPit, C114 stone/clay cross-placement,
//!    C130 reed on Grove/Hollow, E015 stone on wood accumulation spaces) as well
//!    as placing goods on non-accumulating spaces (e.g. D101 food on Grain
//!    Utilization). When a player uses that space, they collect all extra goods
//!    placed on it alongside the space's normal effect.
//! 2. **Direct Take / Leave / Return / Move Operations** — atomic helpers for
//!    taking goods or animals directly from any action space, leaving or
//!    returning goods from a player's supply onto a space, removing items to the
//!    general supply, and moving goods between spaces (including paired spaces
//!    such as Fishing <-> Traveling Players for E166).
//!
//! `PublicState::space_extra_goods` uses
//! `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")]` and is
//! excluded from `PublicStateHashMaterialV5`, preserving `LOG_VERSION=5`
//! `state_hash`, legacy save compatibility, and MCTS digests when empty.

use crate::model::{Animal, Good, PublicState, Space};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Canonical bundle of goods keyed by [`Good`] with strictly positive counts
/// when stored on the board.
pub type ResourceBundle = BTreeMap<Good, u32>;

/// Origin of goods being placed onto an action space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemSource {
    /// Taken from the unlimited general supply (e.g. C093, C130).
    GeneralSupply,
    /// Paid from a specific player's personal [`crate::model::Supply`]
    /// (e.g. C114, D101, E015).
    PlayerSupply(usize),
}

/// Canonical two-space pair used by cards that target "the other space of the
/// pair" (e.g. `other_of_used_space_pair` in C093, C130, E166).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpacePair {
    /// Forest <-> Clay Pit (e.g. C093 Inner Districts Director).
    ForestClayPit,
    /// Grove <-> Hollow (e.g. C130).
    GroveHollow,
    /// Fishing <-> Traveling Players (e.g. E166).
    FishingTravelingPlayers,
    /// Arbitrary two-space pair for future cards.
    Custom(Space, Space),
}

impl SpacePair {
    /// Returns the two member spaces of this pair.
    pub fn spaces(self) -> (Space, Space) {
        match self {
            Self::ForestClayPit => (Space::Forest, Space::ClayPit),
            Self::GroveHollow => (Space::Grove, Space::Hollow),
            Self::FishingTravelingPlayers => (Space::Fishing, Space::TravelingPlayers),
            Self::Custom(a, b) => (a, b),
        }
    }

    /// Given `used` belonging to this pair, returns the other member space.
    /// Returns `None` if `used` is not in the pair.
    pub fn other_of(self, used: Space) -> Option<Space> {
        let (a, b) = self.spaces();
        if used == a {
            Some(b)
        } else if used == b {
            Some(a)
        } else {
            None
        }
    }
}

/// Unified read-only snapshot of all items currently sitting on an action space
/// (native accumulated good, native accumulated animal, and heterogeneous extra
/// goods).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpaceStockSnapshot {
    pub space: Option<Space>,
    pub native_good: Option<(Good, u32)>,
    pub native_animal: Option<(Animal, u32)>,
    pub extra_goods: ResourceBundle,
}

impl SpaceStockSnapshot {
    /// Total quantity of `good` sitting on this space (native + extra).
    pub fn good_count(&self, good: Good) -> u32 {
        let native = match self.native_good {
            Some((k, n)) if k == good => n,
            _ => 0,
        };
        let extra = self.extra_goods.get(&good).copied().unwrap_or(0);
        native.saturating_add(extra)
    }

    /// Total count of all goods (native + extra) on this space.
    pub fn total_goods(&self) -> u32 {
        let native = self.native_good.map(|(_, n)| n).unwrap_or(0);
        let extra: u32 = self.extra_goods.values().copied().sum();
        native.saturating_add(extra)
    }

    /// Total count of all items (goods + native animals) on this space.
    pub fn total_items(&self) -> u32 {
        let animals = self.native_animal.map(|(_, n)| n).unwrap_or(0);
        self.total_goods().saturating_add(animals)
    }

    /// Returns `true` if no goods or animals are currently on this space.
    pub fn is_empty(&self) -> bool {
        self.total_items() == 0
    }

    /// Returns `true` if the space holds any non-zero extra goods.
    pub fn has_extra_goods(&self) -> bool {
        self.extra_goods.values().any(|&n| n > 0)
    }

    /// Returns a merged [`ResourceBundle`] combining native good (if > 0) and
    /// all extra goods on this space.
    pub fn all_goods(&self) -> ResourceBundle {
        let mut merged = ResourceBundle::new();
        if let Some((good, n)) = self.native_good {
            if n > 0 {
                bundle_add(&mut merged, good, n);
            }
        }
        for (&good, &n) in &self.extra_goods {
            if n > 0 {
                bundle_add(&mut merged, good, n);
            }
        }
        merged
    }
}

/// Summary of items collected or taken from an action space.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeResult {
    pub taken_goods: ResourceBundle,
    pub taken_animals: BTreeMap<Animal, u32>,
}

impl TakeResult {
    pub fn is_empty(&self) -> bool {
        self.taken_goods.is_empty() && self.taken_animals.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Bundle helpers
// ---------------------------------------------------------------------------

/// Adds `amount` of `good` to `bundle`, ignoring zero amounts.
pub fn bundle_add(bundle: &mut ResourceBundle, good: Good, amount: u32) {
    if amount == 0 {
        return;
    }
    let entry = bundle.entry(good).or_insert(0);
    *entry = entry
        .checked_add(amount)
        .expect("resource bundle counter overflow");
}

/// Total number of resource units across all goods in `bundle`.
pub fn bundle_total(bundle: &ResourceBundle) -> u32 {
    bundle.values().copied().sum()
}

// ---------------------------------------------------------------------------
// Query / Inspection
// ---------------------------------------------------------------------------

/// Returns the native accumulating [`Animal`] species for animal market spaces,
/// or `None` for all other spaces.
pub fn native_animal_for(space: Space) -> Option<Animal> {
    match space {
        Space::SheepMarket => Some(Animal::Sheep),
        Space::PigMarket => Some(Animal::Boar),
        Space::CattleMarket => Some(Animal::Cattle),
        _ => None,
    }
}

/// Returns a unified snapshot of native and extra items currently on `space`.
pub fn space_stock(public: &PublicState, players: usize, space: Space) -> SpaceStockSnapshot {
    let native_good = space.accumulation_for(players).map(|(good, _)| {
        let count = public.accumulations.get(&space).copied().unwrap_or(0);
        (good, count)
    });
    let native_animal = native_animal_for(space).map(|animal| {
        let count = public
            .animal_accumulations
            .get(&space)
            .copied()
            .unwrap_or(0);
        (animal, count)
    });
    let extra_goods = extra_goods_on_space(public, space);
    SpaceStockSnapshot {
        space: Some(space),
        native_good,
        native_animal,
        extra_goods,
    }
}

/// Returns the total quantity of `good` currently on `space` (counting both
/// native accumulation stock and any extra goods).
pub fn good_on_space(public: &PublicState, players: usize, space: Space, good: Good) -> u32 {
    good_on_space_maps(
        &public.accumulations,
        &public.space_extra_goods,
        players,
        space,
        good,
    )
}

/// Map-level form of [`good_on_space`] for dispatchers that borrow the two
/// public ledgers separately from `PublicState` (e.g. the work-phase-start
/// dispatch, whose `DispatchContext` cannot hold a second `PublicState`).
pub fn good_on_space_maps(
    accumulations: &BTreeMap<Space, u32>,
    space_extra_goods: &BTreeMap<Space, BTreeMap<Good, u32>>,
    players: usize,
    space: Space,
    good: Good,
) -> u32 {
    let native = match space.accumulation_for(players) {
        Some((native_good, _)) if native_good == good => {
            accumulations.get(&space).copied().unwrap_or(0)
        }
        _ => 0,
    };
    let extra = space_extra_goods
        .get(&space)
        .and_then(|m| m.get(&good))
        .copied()
        .unwrap_or(0);
    native.saturating_add(extra)
}

/// Returns the quantity of `animal` currently accumulated on `space`.
pub fn animal_on_space(public: &PublicState, space: Space, animal: Animal) -> u32 {
    match native_animal_for(space) {
        Some(native) if native == animal => public
            .animal_accumulations
            .get(&space)
            .copied()
            .unwrap_or(0),
        _ => 0,
    }
}

/// Returns a copy of all non-zero extra goods currently placed on `space`.
pub fn extra_goods_on_space(public: &PublicState, space: Space) -> ResourceBundle {
    let mut out = ResourceBundle::new();
    if let Some(goods) = public.space_extra_goods.get(&space) {
        for (&good, &count) in goods {
            if count > 0 {
                out.insert(good, count);
            }
        }
    }
    out
}

/// Returns `true` if `space` currently has any non-zero extra goods.
pub fn has_extra_goods(public: &PublicState, space: Space) -> bool {
    public
        .space_extra_goods
        .get(&space)
        .map(|goods| goods.values().any(|&n| n > 0))
        .unwrap_or(false)
}

/// Returns all spaces currently holding at least 1 unit of `good`, paired with
/// the total amount of `good` on each space, in deterministic [`Space`] order.
pub fn spaces_with_good(public: &PublicState, players: usize, good: Good) -> Vec<(Space, u32)> {
    let mut totals: BTreeMap<Space, u32> = BTreeMap::new();
    for (&space, &count) in &public.accumulations {
        if count > 0 {
            if let Some((native_good, _)) = space.accumulation_for(players) {
                if native_good == good {
                    *totals.entry(space).or_insert(0) += count;
                }
            }
        }
    }
    for (&space, goods) in &public.space_extra_goods {
        if let Some(&count) = goods.get(&good) {
            if count > 0 {
                *totals.entry(space).or_insert(0) += count;
            }
        }
    }
    totals.into_iter().collect()
}

// ---------------------------------------------------------------------------
// Internal canonical storage helpers
// ---------------------------------------------------------------------------

/// An addition that has been checked against the exact storage bucket.
struct GoodStorageCredit {
    good: Good,
    native: bool,
    total: u32,
}

impl GoodStorageCredit {
    fn project(
        public: &PublicState,
        players: usize,
        space: Space,
        good: Good,
        amount: u32,
    ) -> Result<Self, String> {
        let native = space
            .accumulation_for(players)
            .is_some_and(|(native_good, _)| native_good == good);
        let current = if native {
            public.accumulations.get(&space).copied()
        } else {
            public
                .space_extra_goods
                .get(&space)
                .and_then(|goods| goods.get(&good))
                .copied()
        };
        let total = current.unwrap_or(0).checked_add(amount).ok_or_else(|| {
            if native {
                "accumulation counter overflow".to_string()
            } else {
                "space extra goods counter overflow".to_string()
            }
        })?;
        Ok(Self {
            good,
            native,
            total,
        })
    }

    fn commit(self, public: &mut PublicState, space: Space) {
        if self.native {
            public.accumulations.insert(space, self.total);
        } else {
            public
                .space_extra_goods
                .entry(space)
                .or_default()
                .insert(self.good, self.total);
        }
    }
}

/// Drains exactly `amount` of `good` from `space` (native accumulation first,
/// then `space_extra_goods`), cleaning up zero entries and empty inner maps.
/// Assumes caller has already verified `good_on_space >= amount`.
fn drain_good_storage(
    public: &mut PublicState,
    players: usize,
    space: Space,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    drain_good_from_space_maps(
        &mut public.accumulations,
        &mut public.space_extra_goods,
        players,
        space,
        good,
        amount,
    )
}

/// Map-level form of the drain in [`drain_good_storage`] for dispatchers that
/// borrow the public ledgers separately from `PublicState`. Same native-first
/// order, validation and zero-entry cleanup.
pub fn drain_good_from_space_maps(
    accumulations: &mut BTreeMap<Space, u32>,
    space_extra_goods: &mut BTreeMap<Space, BTreeMap<Good, u32>>,
    players: usize,
    space: Space,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    let available = good_on_space_maps(accumulations, space_extra_goods, players, space, good);
    if available < amount {
        return Err(format!(
            "insufficient {:?} on {:?}: requested {}, available {}",
            good, space, amount, available
        ));
    }

    let mut remaining = amount;
    let is_native = match space.accumulation_for(players) {
        Some((native_good, _)) => native_good == good,
        None => false,
    };
    if is_native {
        if let Some(native_count) = accumulations.get(&space).copied() {
            let take_native = remaining.min(native_count);
            let left = native_count - take_native;
            if left == 0 {
                accumulations.remove(&space);
            } else {
                accumulations.insert(space, left);
            }
            remaining -= take_native;
        }
    }

    if remaining > 0 {
        let mut remove_space = false;
        if let Some(goods) = space_extra_goods.get_mut(&space) {
            if let Some(extra_count) = goods.get(&good).copied() {
                let take_extra = remaining.min(extra_count);
                let left = extra_count - take_extra;
                if left == 0 {
                    goods.remove(&good);
                } else {
                    goods.insert(good, left);
                }
                remaining -= take_extra;
            }
            remove_space = goods.is_empty();
        }
        if remove_space {
            space_extra_goods.remove(&space);
        }
    }

    if remaining != 0 {
        return Err("internal accounting error while draining space goods".to_string());
    }
    Ok(())
}

fn validate_player_idx(public: &PublicState, player_idx: usize) -> Result<(), String> {
    if player_idx >= public.players.len() {
        return Err(format!(
            "invalid player index {} (players: {})",
            player_idx,
            public.players.len()
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Placement Operations
// ---------------------------------------------------------------------------

/// Places `amount` of `good` onto `space` (accumulating or non-accumulating)
/// from `source`.
///
/// - If `good` matches `space.accumulation_for(players)`, the amount is added
///   to `public.accumulations[space]` so existing accumulation-count queries
///   observe the combined total.
/// - Otherwise (heterogeneous good or non-accumulating space such as
///   `Space::GrainUtilization`), the amount is stored in
///   `public.space_extra_goods[space][good]`.
/// - When `source` is [`ItemSource::PlayerSupply`], payment is validated and
///   deducted before mutating board state.
pub fn place_good_on_space(
    public: &mut PublicState,
    players: usize,
    space: Space,
    good: Good,
    amount: u32,
    source: ItemSource,
) -> Result<(), String> {
    if let ItemSource::PlayerSupply(player_idx) = source {
        validate_player_idx(public, player_idx)?;
    }
    if amount == 0 {
        return Ok(());
    }
    let credit = GoodStorageCredit::project(public, players, space, good, amount)?;
    if let ItemSource::PlayerSupply(player_idx) = source {
        public.players[player_idx].supply.pay(good, amount)?;
    }
    credit.commit(public, space);
    Ok(())
}

/// Atomically places every non-zero entry in `bundle` onto `space` from
/// `source`. If `source` is [`ItemSource::PlayerSupply`], all resource balances
/// are validated before any deduction or board mutation occurs.
pub fn place_bundle_on_space(
    public: &mut PublicState,
    players: usize,
    space: Space,
    bundle: &ResourceBundle,
    source: ItemSource,
) -> Result<(), String> {
    if let ItemSource::PlayerSupply(player_idx) = source {
        validate_player_idx(public, player_idx)?;
        for (&good, &amount) in bundle {
            if amount > 0 {
                let have = public.players[player_idx].supply.get(good);
                if have < amount {
                    return Err(format!(
                        "player {} lacks {:?}: need {}, have {}",
                        player_idx, good, amount, have
                    ));
                }
            }
        }
    }

    let credits = bundle
        .iter()
        .filter(|(_, amount)| **amount != 0)
        .map(|(&good, &amount)| {
            GoodStorageCredit::project(public, players, space, good, amount)
                .map(|credit| (credit, amount))
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (credit, amount) in credits {
        if let ItemSource::PlayerSupply(player_idx) = source {
            let supply = &mut public.players[player_idx].supply;
            // Each good occurs only once and all payments were checked above.
            supply.set(credit.good, supply.get(credit.good) - amount);
        }
        credit.commit(public, space);
    }
    Ok(())
}

/// Places `amount` of `animal` onto its native animal market space
/// (`SheepMarket`, `PigMarket`, or `CattleMarket`).
pub fn place_animal_on_space(
    public: &mut PublicState,
    space: Space,
    animal: Animal,
    amount: u32,
) -> Result<(), String> {
    match native_animal_for(space) {
        Some(native) if native == animal => {}
        _ => {
            return Err(format!(
                "{:?} does not accept native animal {:?}",
                space, animal
            ));
        }
    }
    if amount == 0 {
        return Ok(());
    }
    let entry = public.animal_accumulations.entry(space).or_insert(0);
    *entry = entry
        .checked_add(amount)
        .ok_or_else(|| "animal accumulation counter overflow".to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Collection on Space Use
// ---------------------------------------------------------------------------

/// Collects and removes all extra goods placed on `space` into
/// `public.players[player_idx].supply`, returning the collected bundle.
///
/// Called by `Game::execute_work` whenever a worker uses any action space.
/// Fast-paths immediately when `public.space_extra_goods` is empty.
pub fn collect_space_extra_goods(
    public: &mut PublicState,
    player_idx: usize,
    space: Space,
) -> ResourceBundle {
    if public.space_extra_goods.is_empty() || player_idx >= public.players.len() {
        return ResourceBundle::new();
    }
    let Some(goods) = public.space_extra_goods.remove(&space) else {
        return ResourceBundle::new();
    };
    let mut collected = ResourceBundle::new();
    for (good, amount) in goods {
        if amount > 0 {
            public.players[player_idx].supply.gain(good, amount);
            bundle_add(&mut collected, good, amount);
        }
    }
    collected
}

/// Collects BOTH native accumulated goods (if any) and extra goods on `space`
/// directly into `public.players[player_idx].supply`, returning the merged
/// bundle. Does not collect animals (use [`take_animal_from_space`] for animal
/// markets so farm housing rules apply).
pub fn collect_all_goods_on_space(
    public: &mut PublicState,
    players: usize,
    player_idx: usize,
    space: Space,
) -> Result<ResourceBundle, String> {
    validate_player_idx(public, player_idx)?;
    let mut collected = ResourceBundle::new();
    if let Some((native_good, _)) = space.accumulation_for(players) {
        let native_n = public.accumulations.remove(&space).unwrap_or(0);
        if native_n > 0 {
            public.players[player_idx]
                .supply
                .gain(native_good, native_n);
            bundle_add(&mut collected, native_good, native_n);
        }
    }
    let extra = collect_space_extra_goods(public, player_idx, space);
    for (good, amount) in extra {
        bundle_add(&mut collected, good, amount);
    }
    Ok(collected)
}

// ---------------------------------------------------------------------------
// Direct Take (抜き取り) Operations
// ---------------------------------------------------------------------------

/// Takes exactly `amount` of `good` directly from `space` and grants it to
/// `public.players[player_idx].supply`. Refuses the entire take if `space` holds fewer
/// than `amount` units of `good` or the recipient cannot hold the full amount.
pub fn take_good_from_space(
    public: &mut PublicState,
    players: usize,
    player_idx: usize,
    space: Space,
    good: Good,
    amount: u32,
) -> Result<u32, String> {
    validate_player_idx(public, player_idx)?;
    if amount == 0 {
        return Ok(0);
    }
    let total = public.players[player_idx]
        .supply
        .get(good)
        .checked_add(amount)
        .ok_or("resource counter overflow")?;
    drain_good_storage(public, players, space, good, amount)?;
    public.players[player_idx].supply.set(good, total);
    Ok(amount)
}

/// Takes up to `max_amount` of `good` directly from `space` into
/// `public.players[player_idx].supply`, returning the actual amount taken.
pub fn take_up_to_good_from_space(
    public: &mut PublicState,
    players: usize,
    player_idx: usize,
    space: Space,
    good: Good,
    max_amount: u32,
) -> Result<u32, String> {
    let to_take = good_on_space(public, players, space, good).min(max_amount);
    take_good_from_space(public, players, player_idx, space, good, to_take)
}

/// Takes exactly `amount` of `animal` directly from an animal market space
/// (`SheepMarket`, `PigMarket`, or `CattleMarket`), removing the map entry if
/// it reaches zero. The caller is responsible for routing the taken animals
/// through the player's farm/pasture/card-hold placement logic.
pub fn take_animal_from_space(
    public: &mut PublicState,
    space: Space,
    animal: Animal,
    amount: u32,
) -> Result<u32, String> {
    match native_animal_for(space) {
        Some(native) if native == animal => {}
        _ => {
            return Err(format!(
                "{:?} does not hold native animal {:?}",
                space, animal
            ));
        }
    }
    if amount == 0 {
        return Ok(0);
    }
    let available = public
        .animal_accumulations
        .get(&space)
        .copied()
        .unwrap_or(0);
    if available < amount {
        return Err(format!(
            "insufficient {:?} on {:?}: requested {}, available {}",
            animal, space, amount, available
        ));
    }
    let left = available - amount;
    if left == 0 {
        public.animal_accumulations.remove(&space);
    } else {
        public.animal_accumulations.insert(space, left);
    }
    Ok(amount)
}

// ---------------------------------------------------------------------------
// Leave Behind / Return (残置・戻し) & General Supply Removal Operations
// ---------------------------------------------------------------------------

/// Leaves or returns `amount` of `good` from `player_idx`'s personal supply
/// onto `space` (accumulating or non-accumulating).
pub fn leave_good_on_space(
    public: &mut PublicState,
    players: usize,
    player_idx: usize,
    space: Space,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    place_good_on_space(
        public,
        players,
        space,
        good,
        amount,
        ItemSource::PlayerSupply(player_idx),
    )
}

/// Atomically leaves or returns a [`ResourceBundle`] from `player_idx`'s
/// personal supply onto `space`.
pub fn leave_bundle_on_space(
    public: &mut PublicState,
    players: usize,
    player_idx: usize,
    space: Space,
    bundle: &ResourceBundle,
) -> Result<(), String> {
    place_bundle_on_space(
        public,
        players,
        space,
        bundle,
        ItemSource::PlayerSupply(player_idx),
    )
}

/// Ensures at least `keep_at_least_on_space` units of `space`'s native
/// accumulating good remain on `space` by returning the shortfall from
/// `player_idx`'s supply. Returns the number of units actually returned.
pub fn return_native_to_space_leaving(
    public: &mut PublicState,
    players: usize,
    player_idx: usize,
    space: Space,
    keep_at_least_on_space: u32,
) -> Result<u32, String> {
    validate_player_idx(public, player_idx)?;
    let (native_good, _) = space
        .accumulation_for(players)
        .ok_or_else(|| format!("{:?} is not a resource accumulation space", space))?;
    let current = good_on_space(public, players, space, native_good);
    if current >= keep_at_least_on_space {
        return Ok(0);
    }
    let needed = keep_at_least_on_space - current;
    leave_good_on_space(public, players, player_idx, space, native_good, needed)?;
    Ok(needed)
}

/// Removes `amount` of `good` from `space` back to the general supply.
pub fn remove_good_from_space_to_supply(
    public: &mut PublicState,
    players: usize,
    space: Space,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    drain_good_storage(public, players, space, good, amount)
}

// ---------------------------------------------------------------------------
// Direct Move Between Spaces (スペース間移動) & Paired-Space Helpers
// ---------------------------------------------------------------------------

/// Atomically moves `amount` of `good` directly from `from_space` to
/// `to_space`. Checks the source stock and destination capacity before mutation.
pub fn move_good_between_spaces(
    public: &mut PublicState,
    players: usize,
    from_space: Space,
    to_space: Space,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    let available = good_on_space(public, players, from_space, good);
    if available < amount {
        return Err(format!(
            "cannot move {} {:?} from {:?}: only {} available",
            amount, good, from_space, available
        ));
    }
    if from_space == to_space {
        return Ok(());
    }
    let credit = GoodStorageCredit::project(public, players, to_space, good, amount)?;
    drain_good_storage(public, players, from_space, good, amount)?;
    credit.commit(public, to_space);
    Ok(())
}

/// Moves `amount` of `good` from `used_space` to the other space of `pair`
/// (e.g. E166 moving 1 food between Fishing and Traveling Players). Returns the
/// destination [`Space`].
pub fn move_good_across_pair(
    public: &mut PublicState,
    players: usize,
    pair: SpacePair,
    used_space: Space,
    good: Good,
    amount: u32,
) -> Result<Space, String> {
    let target = pair
        .other_of(used_space)
        .ok_or_else(|| format!("{:?} is not a member of pair {:?}", used_space, pair))?;
    move_good_between_spaces(public, players, used_space, target, good, amount)?;
    Ok(target)
}

/// Places `amount` of `good` from `source` onto the other space of `pair`
/// relative to `used_space` (e.g. C093 placing 1 stone on Forest/ClayPit; C130
/// placing 2 reed on Grove/Hollow). Returns the destination [`Space`].
pub fn place_good_on_pair_other(
    public: &mut PublicState,
    players: usize,
    pair: SpacePair,
    used_space: Space,
    good: Good,
    amount: u32,
    source: ItemSource,
) -> Result<Space, String> {
    let target = pair
        .other_of(used_space)
        .ok_or_else(|| format!("{:?} is not a member of pair {:?}", used_space, pair))?;
    place_good_on_space(public, players, target, good, amount, source)?;
    Ok(target)
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    fn two_player_game() -> Game {
        Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 2,
        })
    }

    fn four_player_game() -> Game {
        Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 4,
        })
    }

    #[test]
    fn heterogeneous_good_on_accumulating_space_collected_with_native_on_worker_use() {
        let mut game = two_player_game();
        let active = game.public.active_player;
        let forest_wood_before = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(forest_wood_before > 0);

        // C093-style: place 1 stone from general supply onto Forest.
        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::Forest,
            Good::Stone,
            1,
            ItemSource::GeneralSupply,
        )
        .unwrap();

        assert!(has_extra_goods(&game.public, Space::Forest));
        let snap = space_stock(&game.public, game.config.players, Space::Forest);
        assert_eq!(snap.good_count(Good::Wood), forest_wood_before);
        assert_eq!(snap.good_count(Good::Stone), 1);
        assert_eq!(snap.total_goods(), forest_wood_before + 1);

        let wood_before = game.public.players[active].supply.wood;
        let stone_before = game.public.players[active].supply.stone;

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();

        assert_eq!(
            game.public.players[active].supply.wood,
            wood_before + forest_wood_before
        );
        assert_eq!(game.public.players[active].supply.stone, stone_before + 1);
        assert!(!has_extra_goods(&game.public, Space::Forest));
        assert!(game.public.space_extra_goods.is_empty());
    }

    #[test]
    fn non_accumulating_space_extra_good_collected_by_next_visitor() {
        let mut game = two_player_game();
        let p0 = game.public.active_player;
        let food_p0_before = game.public.players[p0].supply.food;

        // D101-style: pay 1 food from player supply onto a non-accumulating space.
        // Verify GrainUtilization storage directly, then exercise Game::apply on
        // DayLaborer (always available in round 1).
        leave_good_on_space(
            &mut game.public,
            game.config.players,
            p0,
            Space::GrainUtilization,
            Good::Food,
            1,
        )
        .unwrap();
        assert_eq!(game.public.players[p0].supply.food, food_p0_before - 1);
        assert_eq!(
            good_on_space(
                &game.public,
                game.config.players,
                Space::GrainUtilization,
                Good::Food
            ),
            1
        );

        // Place 1 reed on DayLaborer (non-accumulating space that normally grants 2 food).
        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::DayLaborer,
            Good::Reed,
            1,
            ItemSource::GeneralSupply,
        )
        .unwrap();

        let reed_before = game.public.players[p0].supply.reed;
        let food_before_action = game.public.players[p0].supply.food;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();

        assert_eq!(game.public.players[p0].supply.food, food_before_action + 2);
        assert_eq!(game.public.players[p0].supply.reed, reed_before + 1);
        assert!(!has_extra_goods(&game.public, Space::DayLaborer));
    }

    #[test]
    fn native_good_placement_routes_to_accumulations_and_merges_cleanly() {
        let mut game = two_player_game();
        let before = game
            .public
            .accumulations
            .get(&Space::ClayPit)
            .copied()
            .unwrap_or(0);

        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::ClayPit,
            Good::Clay,
            2,
            ItemSource::GeneralSupply,
        )
        .unwrap();

        assert_eq!(
            game.public.accumulations.get(&Space::ClayPit).copied(),
            Some(before + 2)
        );
        assert!(game.public.space_extra_goods.is_empty());
        assert_eq!(
            good_on_space(
                &game.public,
                game.config.players,
                Space::ClayPit,
                Good::Clay
            ),
            before + 2
        );
    }

    #[test]
    fn direct_take_and_take_up_to_drain_and_cleanup_zero_entries() {
        let mut game = two_player_game();
        let p0 = 0;
        let clay_before = game.public.players[p0].supply.clay;

        // Ensure ClayPit has 1 native clay and 2 extra stone.
        game.public.accumulations.insert(Space::ClayPit, 1);
        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::ClayPit,
            Good::Stone,
            2,
            ItemSource::GeneralSupply,
        )
        .unwrap();

        // Direct take fails closed if requesting more than available.
        let err = take_good_from_space(
            &mut game.public,
            game.config.players,
            p0,
            Space::ClayPit,
            Good::Clay,
            2,
        );
        assert!(err.is_err());

        // Exact take removes native entry cleanly.
        let taken = take_good_from_space(
            &mut game.public,
            game.config.players,
            p0,
            Space::ClayPit,
            Good::Clay,
            1,
        )
        .unwrap();
        assert_eq!(taken, 1);
        assert_eq!(game.public.players[p0].supply.clay, clay_before + 1);
        assert!(!game.public.accumulations.contains_key(&Space::ClayPit));

        // take_up_to takes all remaining 2 stone when asking for 5, and cleans up the map.
        let taken_stone = take_up_to_good_from_space(
            &mut game.public,
            game.config.players,
            p0,
            Space::ClayPit,
            Good::Stone,
            5,
        )
        .unwrap();
        assert_eq!(taken_stone, 2);
        assert_eq!(game.public.players[p0].supply.stone, 2);
        assert!(game.public.space_extra_goods.is_empty());
    }

    #[test]
    fn animal_place_and_direct_take_validate_species_and_bounds() {
        let mut game = two_player_game();
        game.public.animal_accumulations.remove(&Space::SheepMarket);

        // Wrong species rejected.
        assert!(
            place_animal_on_space(&mut game.public, Space::SheepMarket, Animal::Boar, 1).is_err()
        );
        assert!(place_animal_on_space(&mut game.public, Space::Forest, Animal::Sheep, 1).is_err());

        place_animal_on_space(&mut game.public, Space::SheepMarket, Animal::Sheep, 3).unwrap();
        assert_eq!(
            animal_on_space(&game.public, Space::SheepMarket, Animal::Sheep),
            3
        );

        assert!(
            take_animal_from_space(&mut game.public, Space::SheepMarket, Animal::Sheep, 4).is_err()
        );
        let taken =
            take_animal_from_space(&mut game.public, Space::SheepMarket, Animal::Sheep, 3).unwrap();
        assert_eq!(taken, 3);
        assert!(!game
            .public
            .animal_accumulations
            .contains_key(&Space::SheepMarket));
    }

    #[test]
    fn bundle_leave_is_atomic_when_player_lacks_one_resource() {
        let mut game = two_player_game();
        game.public.players[0].supply.wood = 2;
        game.public.players[0].supply.stone = 0;

        let mut bundle = ResourceBundle::new();
        bundle_add(&mut bundle, Good::Wood, 2);
        bundle_add(&mut bundle, Good::Stone, 1);

        let res = leave_bundle_on_space(
            &mut game.public,
            game.config.players,
            0,
            Space::ClayPit,
            &bundle,
        );
        assert!(res.is_err());
        // Wood must NOT have been deducted and board must NOT have changed.
        assert_eq!(game.public.players[0].supply.wood, 2);
        assert!(game.public.space_extra_goods.is_empty());
    }

    #[test]
    fn return_native_to_space_leaving_tops_up_shortfall() {
        let mut game = two_player_game();
        game.public.accumulations.remove(&Space::Forest);
        game.public.players[0].supply.wood = 5;

        let returned = return_native_to_space_leaving(
            &mut game.public,
            game.config.players,
            0,
            Space::Forest,
            2,
        )
        .unwrap();
        assert_eq!(returned, 2);
        assert_eq!(game.public.players[0].supply.wood, 3);
        assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&2));

        // Already at >= 2: no-op.
        let returned_again = return_native_to_space_leaving(
            &mut game.public,
            game.config.players,
            0,
            Space::Forest,
            2,
        )
        .unwrap();
        assert_eq!(returned_again, 0);
        assert_eq!(game.public.players[0].supply.wood, 3);
    }

    #[test]
    fn pair_operations_cover_c093_c130_and_e166() {
        let mut game = four_player_game();

        // C093: used Forest -> place 1 stone on ClayPit.
        let dest = place_good_on_pair_other(
            &mut game.public,
            game.config.players,
            SpacePair::ForestClayPit,
            Space::Forest,
            Good::Stone,
            1,
            ItemSource::GeneralSupply,
        )
        .unwrap();
        assert_eq!(dest, Space::ClayPit);
        assert_eq!(
            good_on_space(
                &game.public,
                game.config.players,
                Space::ClayPit,
                Good::Stone
            ),
            1
        );

        // C130: used Grove -> place 2 reed on Hollow.
        let dest = place_good_on_pair_other(
            &mut game.public,
            game.config.players,
            SpacePair::GroveHollow,
            Space::Grove,
            Good::Reed,
            2,
            ItemSource::GeneralSupply,
        )
        .unwrap();
        assert_eq!(dest, Space::Hollow);
        assert_eq!(
            good_on_space(&game.public, game.config.players, Space::Hollow, Good::Reed),
            2
        );

        // E166: move 1 food from Fishing -> TravelingPlayers.
        game.public.accumulations.insert(Space::Fishing, 2);
        game.public.accumulations.insert(Space::TravelingPlayers, 1);
        let dest = move_good_across_pair(
            &mut game.public,
            game.config.players,
            SpacePair::FishingTravelingPlayers,
            Space::Fishing,
            Good::Food,
            1,
        )
        .unwrap();
        assert_eq!(dest, Space::TravelingPlayers);
        assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&1));
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers),
            Some(&2)
        );
    }

    #[test]
    fn collect_all_goods_and_spaces_with_good_include_both_native_and_extra() {
        let mut game = two_player_game();
        game.public.accumulations.insert(Space::Forest, 3);
        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::Forest,
            Good::Stone,
            2,
            ItemSource::GeneralSupply,
        )
        .unwrap();
        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::ClayPit,
            Good::Stone,
            1,
            ItemSource::GeneralSupply,
        )
        .unwrap();

        let stone_spaces = spaces_with_good(&game.public, game.config.players, Good::Stone);
        assert_eq!(stone_spaces, vec![(Space::Forest, 2), (Space::ClayPit, 1)]);

        let collected =
            collect_all_goods_on_space(&mut game.public, game.config.players, 0, Space::Forest)
                .unwrap();
        assert_eq!(collected.get(&Good::Wood), Some(&3));
        assert_eq!(collected.get(&Good::Stone), Some(&2));
        assert_eq!(game.public.players[0].supply.wood, 3);
        assert_eq!(game.public.players[0].supply.stone, 2);
        assert!(!game.public.accumulations.contains_key(&Space::Forest));
        assert!(!has_extra_goods(&game.public, Space::Forest));
    }

    #[test]
    fn serde_round_trip_and_v5_state_hash_compatibility() {
        let mut game = two_player_game();
        let hash_before = game.state_hash();

        // When empty, `space_extra_goods` must be omitted from JSON.
        let json_empty = serde_json::to_string(&game.public).unwrap();
        assert!(!json_empty.contains("space_extra_goods"));

        // Adding extra goods must serialize/deserialize cleanly without altering v5 state_hash.
        place_good_on_space(
            &mut game.public,
            game.config.players,
            Space::GrainUtilization,
            Good::Food,
            2,
            ItemSource::GeneralSupply,
        )
        .unwrap();
        let json_non_empty = serde_json::to_string(&game.public).unwrap();
        assert!(json_non_empty.contains("space_extra_goods"));

        let decoded: PublicState = serde_json::from_str(&json_non_empty).unwrap();
        assert_eq!(decoded.space_extra_goods, game.public.space_extra_goods);

        // v5 state_hash excludes `space_extra_goods` just like `card_accumulations`.
        assert_eq!(game.state_hash(), hash_before);
    }
}
