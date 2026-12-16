//! Accumulation-space direct placement, leave-behind, direct take, and
//! heterogeneous-goods foundation (Issue #906).
//!
//! Provides the shared vocabulary required by the 22 Choice-A accumulation
//! space cards (including `A056` かご, `A108` キノコ探し, and `A082` 労働証明書):
//!
//! 1. **Heterogeneous goods ledger** ([`AccumSpaceExtras`]): stores non-native
//!    goods placed on an accumulation space alongside `PublicState::accumulations`
//!    without modifying `PublicStateHashMaterialV5`.
//! 2. **Direct placement & leave-behind** ([`place_good_on_space`],
//!    [`leave_behind_on_space`]): places or leaves goods (e.g. `A056`/`A108`
//!    placing exchanged wood onto the accumulation space).
//! 3. **Direct worker-free take & threshold query** ([`take_direct_from_space`],
//!    [`building_resource_count_on_space`], [`spaces_with_min_building_resources`]):
//!    supports cards such as `A082` (take 1 building resource from an
//!    accumulation space holding at least 4 building resources).
//! 4. **Cross-space transfer & visitor collection** ([`move_good_between_spaces`],
//!    [`collect_extras_on_visit`]): atomically moves goods between spaces and
//!    collects all extra goods when a worker later visits the space.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Good, Space, Supply};

/// Returns `true` if `good` is one of the 4 Agricola building resources
/// (`Wood`, `Clay`, `Reed`, `Stone`).
pub fn is_building_resource(good: Good) -> bool {
    matches!(good, Good::Wood | Good::Clay | Good::Reed | Good::Stone)
}

/// Heterogeneous extra goods currently resting on accumulation spaces,
/// separate from each space's native `PublicState::accumulations` counter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccumSpaceExtras {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub by_space: BTreeMap<Space, BTreeMap<Good, u32>>,
}

impl AccumSpaceExtras {
    /// Returns `true` when no extra goods exist on any space.
    pub fn is_empty(&self) -> bool {
        self.by_space.is_empty()
    }

    /// Returns the amount of extra `good` on `space`.
    pub fn extra_count(&self, space: Space, good: Good) -> u32 {
        self.by_space
            .get(&space)
            .and_then(|m| m.get(&good))
            .copied()
            .unwrap_or(0)
    }

    /// Adds `amount` of extra `good` onto `space`.
    pub fn add_extra(&mut self, space: Space, good: Good, amount: u32) -> Result<(), String> {
        if amount == 0 {
            return Ok(());
        }
        let entry = self
            .by_space
            .entry(space)
            .or_default()
            .entry(good)
            .or_insert(0);
        *entry = entry.checked_add(amount).ok_or("extra good overflow")?;
        Ok(())
    }

    /// Removes `amount` of extra `good` from `space`, pruning empty entries.
    pub fn remove_extra(&mut self, space: Space, good: Good, amount: u32) -> Result<(), String> {
        if amount == 0 {
            return Ok(());
        }
        let have = self.extra_count(space, good);
        if have < amount {
            return Err(format!(
                "insufficient extra {:?} on {space:?} ({have} < {amount})",
                good
            ));
        }
        if let Some(map) = self.by_space.get_mut(&space) {
            let remaining = have - amount;
            if remaining == 0 {
                map.remove(&good);
            } else {
                map.insert(good, remaining);
            }
            if map.is_empty() {
                self.by_space.remove(&space);
            }
        }
        Ok(())
    }
}

/// Returns total amount of `good` currently on `space` (native + extra).
pub fn total_good_on_space(
    accumulations: &BTreeMap<Space, u32>,
    extras: &AccumSpaceExtras,
    space: Space,
    native_good: Option<Good>,
    good: Good,
) -> u32 {
    let native = if native_good == Some(good) {
        accumulations.get(&space).copied().unwrap_or(0)
    } else {
        0
    };
    native.saturating_add(extras.extra_count(space, good))
}

/// Returns total building resources (`Wood`, `Clay`, `Reed`, `Stone`) on `space`.
pub fn building_resource_count_on_space(
    accumulations: &BTreeMap<Space, u32>,
    extras: &AccumSpaceExtras,
    space: Space,
    native_good: Option<Good>,
) -> u32 {
    let mut total: u32 = 0;
    if let Some(ng) = native_good {
        if is_building_resource(ng) {
            total = total.saturating_add(accumulations.get(&space).copied().unwrap_or(0));
        }
    }
    if let Some(map) = extras.by_space.get(&space) {
        for (&good, &qty) in map {
            if is_building_resource(good) {
                total = total.saturating_add(qty);
            }
        }
    }
    total
}

/// Lists all spaces from `candidates` that currently hold at least
/// `min_building_resources` building resources (e.g. `A082` threshold = 4).
pub fn spaces_with_min_building_resources(
    accumulations: &BTreeMap<Space, u32>,
    extras: &AccumSpaceExtras,
    candidates: &[(Space, Option<Good>)],
    min_building_resources: u32,
) -> Vec<Space> {
    candidates
        .iter()
        .filter(|&&(space, native)| {
            building_resource_count_on_space(accumulations, extras, space, native)
                >= min_building_resources
        })
        .map(|&(space, _)| space)
        .collect()
}

/// Places `amount` of `good` directly onto `space` (from the general supply).
pub fn place_good_on_space(
    accumulations: &mut BTreeMap<Space, u32>,
    extras: &mut AccumSpaceExtras,
    space: Space,
    native_good: Option<Good>,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    if native_good == Some(good) {
        let entry = accumulations.entry(space).or_insert(0);
        *entry = entry.checked_add(amount).ok_or("accumulation overflow")?;
        Ok(())
    } else {
        extras.add_extra(space, good, amount)
    }
}

/// Leaves `amount` of `good` from `player_supply` onto `space`
/// (e.g. `A056` かご / `A108` キノコ探し placing exchanged wood on the space).
pub fn leave_behind_on_space(
    player_supply: &mut Supply,
    accumulations: &mut BTreeMap<Space, u32>,
    extras: &mut AccumSpaceExtras,
    space: Space,
    native_good: Option<Good>,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    let have = player_supply.get(good);
    if have < amount {
        return Err(format!(
            "insufficient {:?} in supply to leave on {space:?} ({have} < {amount})",
            good
        ));
    }
    place_good_on_space(accumulations, extras, space, native_good, good, amount)?;
    player_supply.set(good, have - amount);
    Ok(())
}

/// Takes `amount` of `good` directly from `space` into `player_supply` without
/// placing a worker (e.g. `A082` 労働証明書).
///
/// Consumes from the space's native pile first when `native_good == Some(good)`,
/// falling back to heterogeneous `extras`. Atomic on failure.
pub fn take_direct_from_space(
    player_supply: &mut Supply,
    accumulations: &mut BTreeMap<Space, u32>,
    extras: &mut AccumSpaceExtras,
    space: Space,
    native_good: Option<Good>,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 {
        return Ok(());
    }
    let avail = total_good_on_space(accumulations, extras, space, native_good, good);
    if avail < amount {
        return Err(format!(
            "insufficient {:?} on {space:?} ({avail} < {amount})",
            good
        ));
    }
    let next_supply = player_supply
        .get(good)
        .checked_add(amount)
        .ok_or("player supply overflow")?;

    let mut remaining = amount;
    if native_good == Some(good) {
        let native_have = accumulations.get(&space).copied().unwrap_or(0);
        let take_native = native_have.min(remaining);
        if take_native > 0 {
            let left = native_have - take_native;
            if left == 0 {
                accumulations.remove(&space);
            } else {
                accumulations.insert(space, left);
            }
            remaining -= take_native;
        }
    }
    if remaining > 0 {
        extras.remove_extra(space, good, remaining)?;
    }
    player_supply.set(good, next_supply);
    Ok(())
}

/// Atomically moves `amount` of `good` from `from_space` to `to_space`.
#[allow(clippy::too_many_arguments)]
pub fn move_good_between_spaces(
    accumulations: &mut BTreeMap<Space, u32>,
    extras: &mut AccumSpaceExtras,
    from_space: Space,
    from_native: Option<Good>,
    to_space: Space,
    to_native: Option<Good>,
    good: Good,
    amount: u32,
) -> Result<(), String> {
    if amount == 0 || from_space == to_space {
        return Ok(());
    }
    let mut temp_supply = Supply::default();
    let accum_snap = accumulations.clone();
    let extras_snap = extras.clone();
    if let Err(err) = take_direct_from_space(
        &mut temp_supply,
        accumulations,
        extras,
        from_space,
        from_native,
        good,
        amount,
    ) {
        *accumulations = accum_snap;
        *extras = extras_snap;
        return Err(err);
    }
    if let Err(err) = place_good_on_space(accumulations, extras, to_space, to_native, good, amount)
    {
        *accumulations = accum_snap;
        *extras = extras_snap;
        return Err(err);
    }
    Ok(())
}

/// Collects all heterogeneous extra goods resting on `space` into
/// `player_supply` when a worker visits `space`.
pub fn collect_extras_on_visit(
    player_supply: &mut Supply,
    extras: &mut AccumSpaceExtras,
    space: Space,
) -> Result<BTreeMap<Good, u32>, String> {
    let Some(map) = extras.by_space.remove(&space) else {
        return Ok(BTreeMap::new());
    };
    for (&good, &qty) in &map {
        let next = player_supply
            .get(good)
            .checked_add(qty)
            .ok_or("supply overflow collecting space extras")?;
        player_supply.set(good, next);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Config, Game};

    #[test]
    fn a056_a108_leave_behind_wood_on_accumulation_space_and_collect_heterogeneous() {
        let mut accum = BTreeMap::new();
        accum.insert(Space::ClayPit, 2);
        let mut extras = AccumSpaceExtras::default();
        let mut supply = Supply {
            wood: 3,
            ..Supply::default()
        };

        // Leave 1 wood on ClayPit (heterogeneous extra good).
        leave_behind_on_space(
            &mut supply,
            &mut accum,
            &mut extras,
            Space::ClayPit,
            Some(Good::Clay),
            Good::Wood,
            1,
        )
        .expect("leave behind ok");
        assert_eq!(supply.wood, 2);
        assert_eq!(extras.extra_count(Space::ClayPit, Good::Wood), 1);
        assert_eq!(
            building_resource_count_on_space(&accum, &extras, Space::ClayPit, Some(Good::Clay)),
            3
        );

        // Next visitor collects heterogeneous extra wood on ClayPit.
        let mut visitor = Supply::default();
        let collected =
            collect_extras_on_visit(&mut visitor, &mut extras, Space::ClayPit).expect("collect ok");
        assert_eq!(collected.get(&Good::Wood).copied(), Some(1));
        assert_eq!(visitor.wood, 1);
        assert!(extras.is_empty());
    }

    #[test]
    fn a082_threshold_query_and_direct_take_without_worker() {
        let mut accum = BTreeMap::new();
        accum.insert(Space::Forest, 6);
        accum.insert(Space::ClayPit, 3);
        accum.insert(Space::Fishing, 5);
        let mut extras = AccumSpaceExtras::default();
        // Adding 1 reed onto ClayPit brings ClayPit's building resources to 4.
        place_good_on_space(
            &mut accum,
            &mut extras,
            Space::ClayPit,
            Some(Good::Clay),
            Good::Reed,
            1,
        )
        .expect("place reed ok");

        let candidates = [
            (Space::Forest, Some(Good::Wood)),
            (Space::ClayPit, Some(Good::Clay)),
            (Space::Fishing, Some(Good::Food)),
        ];
        let eligible = spaces_with_min_building_resources(&accum, &extras, &candidates, 4);
        assert_eq!(eligible, vec![Space::Forest, Space::ClayPit]);

        // Take 1 wood directly from Forest.
        let mut supply = Supply::default();
        take_direct_from_space(
            &mut supply,
            &mut accum,
            &mut extras,
            Space::Forest,
            Some(Good::Wood),
            Good::Wood,
            1,
        )
        .expect("direct take ok");
        assert_eq!(supply.wood, 1);
        assert_eq!(accum.get(&Space::Forest).copied(), Some(5));
    }

    #[test]
    fn move_good_between_spaces_is_atomic_and_v5_hash_invariant() {
        let game = Game::new(Config::default());
        let hash_before = game.state_hash();

        let mut accum = BTreeMap::new();
        accum.insert(Space::Forest, 3);
        let mut extras = AccumSpaceExtras::default();

        move_good_between_spaces(
            &mut accum,
            &mut extras,
            Space::Forest,
            Some(Good::Wood),
            Space::ReedBank,
            Some(Good::Reed),
            Good::Wood,
            2,
        )
        .expect("move ok");
        assert_eq!(accum.get(&Space::Forest).copied(), Some(1));
        assert_eq!(extras.extra_count(Space::ReedBank, Good::Wood), 2);

        // Moving more than available fails without mutating either space.
        assert!(move_good_between_spaces(
            &mut accum,
            &mut extras,
            Space::Forest,
            Some(Good::Wood),
            Space::ReedBank,
            Some(Good::Reed),
            Good::Wood,
            5,
        )
        .is_err());
        assert_eq!(accum.get(&Space::Forest).copied(), Some(1));
        assert_eq!(extras.extra_count(Space::ReedBank, Good::Wood), 2);

        let json = serde_json::to_string(&extras).expect("serialize");
        let parsed: AccumSpaceExtras = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(parsed, extras);
        assert_eq!(game.state_hash(), hash_before);
    }
}
