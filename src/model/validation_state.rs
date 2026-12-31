//! Public search-state and player-state invariant validation.
//! Split from `src/model.rs` with no behavior changes.

use super::*;

/// Lightweight public-state structure validation for `sample_game` and
/// other direct-construction paths. It checks only the public structural
/// invariants that can be verified without the private `card_set`, `cards`,
/// `hidden_round_deck`, or `rng`. This is a subset of `Game::validate`
/// designed to catch tampered `Observation` inputs fast.
///
/// Checks:
/// - `round` in 1..=14, `revealed.len() == round`
/// - `active_player < players`, `start_player < players`
/// - `players.len() == players`, `workers_placed.len() == players`, `work_quota.len() == players`
/// - Major improvements: market + all player tables multiset equals `Improvement::ALL`
/// - `used` spaces subset of `regular_for(players) ∪ revealed ∪ extra_for(players)` (+ Lessons/ExtraLessons if cards enabled)
/// - At most one mutually-exclusive additional space used
/// - `additional_action_space_enabled == additional`
/// - Revealed cards are in stage order (each stage count ≤ `RoundCard::ALL` for that stage)
pub fn validate_search_public(
    public: &PublicState,
    players: usize,
    additional: bool,
    cards_enabled: bool,
) -> Result<(), String> {
    if !(2..=4).contains(&players) || public.players.len() != players {
        return Err("player count mismatch".into());
    }
    if public.round < 1 || public.round > 14 {
        return Err("invalid round".into());
    }
    if public.revealed.len() != public.round as usize {
        return Err("round/revealed count mismatch".into());
    }
    if public.active_player >= players || public.start_player >= players {
        return Err("invalid active/start player".into());
    }
    if public.work_quota.len() != players || public.workers_placed.len() != players {
        return Err("worker array mismatch".into());
    }
    if public.additional_action_space_enabled != additional {
        return Err("additional_action_space_enabled mismatch".into());
    }

    // Major improvements: market + all player tables multiset equals Improvement::ALL
    let cards = public
        .improvement_market
        .iter()
        .copied()
        .chain(
            public
                .players
                .iter()
                .flat_map(|player| player.improvements.iter().copied()),
        )
        .collect::<Vec<_>>();
    if cards.len() != Improvement::ALL.len()
        || cards.iter().copied().collect::<BTreeSet<_>>() != Improvement::ALL.into_iter().collect()
    {
        return Err("major improvement duplicated or missing".into());
    }

    // Used spaces must be from the available set
    let mut available: BTreeSet<_> = Space::regular_for(players).into_iter().collect();
    if cards_enabled {
        available.insert(Space::Lessons);
        if players >= 3 {
            available.insert(Space::ExtraLessons);
            available.insert(Space::HardworkingMan);
        }
    }
    available.extend(public.revealed.iter().copied().map(Space::from));
    available.extend(public.card_action_spaces.registered_spaces());
    if additional {
        available.extend(Space::extra_for(players));
    }
    // Historical occupancy remains valid after another worker leaves Forest
    // or Clay Pit, and after play advances to a different seat.
    if cards_enabled && crate::card_action_space_ops::a162_is_in_play(public) {
        available.insert(Space::ForestClayGap);
    }
    if cards_enabled
        && crate::d023_pioneering_spirit_ops::structural_space_available(
            &public.players,
            public.round,
        )
    {
        available.insert(Space::PioneeringSpirit);
    }
    if !public.used.is_subset(&available) {
        return Err("a non-revealed action space was used".into());
    }
    if !crate::card_action_space_ops::a162_gap_history_is_valid(public) {
        return Err("invalid Forest Tallyman placement history".into());
    }
    // Mutually-exclusive additional spaces: at most one
    if public
        .used
        .iter()
        .filter(|s| s.additional_for(players))
        .count()
        > 1
    {
        return Err("multiple mutually-exclusive additional spaces used".into());
    }

    // Revealed cards stage order: each stage count ≤ RoundCard::ALL for that stage
    for stage in 1..=6 {
        let revealed_in_stage = public
            .revealed
            .iter()
            .filter(|c| c.stage() == stage)
            .count();
        let all_in_stage = RoundCard::ALL.iter().filter(|c| c.stage() == stage).count();
        if revealed_in_stage > all_in_stage {
            return Err(format!("too many revealed cards for stage {stage}"));
        }
    }

    // Player farm invariants (shared with full validate)
    for (i, player) in public.players.iter().enumerate() {
        let granted = public.granted_persons(i);
        validate_player_state_with_granted_persons(
            &public.work_quota,
            &public.workers_placed,
            granted,
            i,
            player,
        )?;
    }

    // Finished game checks
    if public.finished && (public.round != 14 || public.workers_placed != public.work_quota) {
        return Err("game ended before all workers were placed".into());
    }
    // Same shared-space rule as `Game::validate` (see the comment there):
    // an occupancy record makes the placement count authoritative, while
    // legacy states without one keep the strict `used.len()` count.
    let placed: usize = public.workers_placed.iter().map(|&n| usize::from(n)).sum();
    // C023 雇用契約 dual occupation: a `DualOccupied` record's secondary
    // space holds an occupant (and a used entry) without a second placed
    // worker, mirroring the adjustment in `Game::validate`.
    let dual_secondaries = public
        .round_placement_history
        .records
        .iter()
        .filter(|record| {
            matches!(
                record.status,
                crate::worker_relocation::PlacementStatus::DualOccupied { .. }
            )
        })
        .count();
    let placed = placed + dual_secondaries;
    let occupants: usize = public
        .space_occupants
        .values()
        .map(|&n| usize::from(n))
        .sum();
    let placements_ok = if public.space_occupants.is_empty() {
        public.used.len() == placed
    } else {
        occupants == placed && public.used.len() <= placed
    };
    if !placements_ok {
        return Err("worker placements do not match used spaces".into());
    }
    // Same shared-entry occupancy bounds as `Game::validate`: 1..=2 people
    // per recorded space (original occupant + at most one sharer).
    for (&space, &n) in &public.space_occupants {
        if n == 0 || usize::from(n) > public.players.len() {
            return Err(format!(
                "space_occupants[{space:?}]={n} outside 1..={}",
                public.players.len()
            ));
        }
    }

    Ok(())
}

pub fn round_for_space(s: Space) -> RoundCard {
    match s {
        Space::SheepMarket => RoundCard::SheepMarket,
        Space::PigMarket => RoundCard::PigMarket,
        Space::CattleMarket => RoundCard::CattleMarket,
        _ => panic!("not an animal accumulation round space"),
    }
}

/// Per-player farm/animal/fence invariants shared by `Game::validate` and the
/// validation layers (`crate::validation`). Keeping one implementation
/// prevents the full and incremental validators from drifting apart.
///
/// Callers that cannot see round-only granted persons (every caller before
/// E093, and the standalone fixtures that build a quota by hand) keep the
/// strict `work_quota <= family` form through this wrapper; production
/// validation uses [`validate_player_state_with_granted_persons`].
pub fn validate_player_state(
    work_quota: &[u8],
    workers_placed: &[u8],
    index: usize,
    player: &Player,
) -> Result<(), String> {
    validate_player_state_with_granted_persons(work_quota, workers_placed, 0, index, player)
}

/// Same invariants as [`validate_player_state`], with the number of
/// round-only granted persons (`PublicState::temporary_workers` for that
/// seat) allowed on top of the family count.
///
/// E093 牽引役 (Motivator) adds one placeable person to a round without
/// growing the family (`docs/rule-decisions.md` 2026-12-24: the person acts
/// for that round only and returns to the supply in the returning-home
/// phase). The engine expresses that as `work_quota = family + granted`, so
/// the quota bound is the only invariant that has to know about the grant;
/// `workers_placed <= work_quota` and every other farm invariant stay exact.
pub fn validate_player_state_with_granted_persons(
    work_quota: &[u8],
    workers_placed: &[u8],
    granted_persons: u8,
    index: usize,
    player: &Player,
) -> Result<(), String> {
    if player.id != index || player.farm.len() != FARM_CELLS {
        return Err("farm shape/player mismatch".into());
    }
    if player.family < 2 || player.family > 5 || player.newborns > player.family {
        return Err("family limit".into());
    }
    if player.stables_budget_used() > 4 || player.fence_budget_used() > 15 {
        return Err("stable/fence limit".into());
    }
    // E148 怠け者 (Lazybones): reserved stables may only sit on the four
    // printed action spaces.
    if player.e148_reserved_spaces.iter().any(|s| {
        !matches!(
            s,
            Space::GrainSeeds | Space::Farmland | Space::DayLaborer | Space::FarmExpansion
        )
    }) {
        return Err("invalid E148 reserved space".into());
    }
    for (round, entries) in &player.round_space_deliveries {
        if !(1..=14).contains(round) || entries.is_empty() {
            return Err("invalid round-space schedule".into());
        }
        for entry in entries {
            if entry.card_id.is_empty()
                || matches!(
                    entry.payload,
                    RoundSpacePayload::Good { amount: 0, .. }
                        | RoundSpacePayload::Animal { amount: 0, .. }
                )
            {
                return Err("invalid round-space delivery".into());
            }
            if let Some(action) = &entry.action {
                Player::check_round_space_action(entry.payload, action)?;
            }
        }
    }
    // B068 (Beanfield): a vegetable-only field may be empty or grow vegetables.
    for &cell in &player.vegetable_only_fields {
        match player.farm.get(cell).map(|cell| &cell.tile) {
            Some(Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }) => return Err("grain on a vegetable-only field".into()),
            Some(Tile::Field { .. }) => {}
            _ => return Err("vegetable-only marker outside a field".into()),
        }
    }
    crate::card_field::validate_card_fields(player)?;
    if work_quota[index] > player.family.saturating_add(granted_persons)
        || workers_placed[index] > work_quota[index]
    {
        return Err("invalid worker count".into());
    }
    let mut covered = BTreeSet::new();
    let mut known_ids = BTreeSet::new();
    let mut required_fences = BTreeSet::new();
    for pasture in &player.pastures {
        if (pasture.quantity == 0) != pasture.animal.is_none() {
            return Err("pasture species and quantity inconsistent".into());
        }
        if pasture.cells.is_empty() || pasture.cells.iter().any(|&i| i >= FARM_CELLS) {
            return Err("pasture cells outside farm".into());
        }
        if !known_ids.insert(pasture.id) {
            return Err("duplicate pasture ID".into());
        }
        let region: BTreeSet<_> = pasture.cells.iter().copied().collect();
        let mut reached = BTreeSet::new();
        let mut pending = vec![pasture.cells[0]];
        while let Some(i) = pending.pop() {
            if !reached.insert(i) {
                continue;
            }
            pending.extend(neighbors(i).into_iter().filter(|j| region.contains(j)));
        }
        if reached.len() != region.len() {
            return Err("pasture is not orthogonally connected".into());
        }
        required_fences.extend(pasture_border(&pasture.cells));
        if pasture.quantity > player.pasture_capacity(pasture) {
            return Err("over capacity".into());
        }
        if pasture.quantity > 0 && pasture.animal.is_none() {
            return Err("missing pasture species".into());
        }
        for &cell in &pasture.cells {
            if cell >= FARM_CELLS
                || !covered.insert(cell)
                || player.farm[cell].tile != (Tile::Pasture { id: pasture.id })
            {
                return Err("pasture cell invalid".into());
            }
        }
    }
    if crate::farm_geometry::connected_components(&covered.iter().copied().collect::<Vec<_>>())
        .len()
        > 1
    {
        return Err("pastures are not edge-connected".into());
    }
    if crate::farm_geometry::room_components(player).len() > 1 {
        return Err("rooms are not connected".into());
    }
    if !crate::farm_geometry::field_connectivity_is_legal(player) {
        return Err("fields are not connected and have no allowed exception".into());
    }
    if player.fences != required_fences {
        return Err("pasture boundaries and placed fences disagree".into());
    }
    // E033 ビーバーの巣: one pasture with a stable must stay empty of animals.
    if player.must_have_empty_stable_pasture {
        let with_stable = player
            .pastures
            .iter()
            .filter(|pasture| {
                pasture
                    .cells
                    .iter()
                    .any(|&i| i < FARM_CELLS && player.farm[i].stable)
            })
            .count();
        let occupied_with_stable = player
            .pastures
            .iter()
            .filter(|pasture| {
                pasture.quantity > 0
                    && pasture
                        .cells
                        .iter()
                        .any(|&i| i < FARM_CELLS && player.farm[i].stable)
            })
            .count();
        if with_stable > 0 && occupied_with_stable >= with_stable {
            return Err("beaver colony: a stable pasture must stay empty".into());
        }
    }
    // E036 ハーブ園: at least one pasture must stay empty of animals.
    if player.must_have_empty_pasture > 0 {
        let empty = player
            .pastures
            .iter()
            .filter(|pasture| pasture.quantity == 0)
            .count() as u32;
        if !player.pastures.is_empty() && empty < player.must_have_empty_pasture {
            return Err("herbal garden: a pasture must stay empty".into());
        }
    }
    // B115 板金工の親方 adds one extra matching crop to each sown field, so
    // its owner's field stacks may reach one token above the printed cap.
    let b115_extra = u8::from(player.played_cards.iter().any(|id| id == "B115"));
    for (cell_index, cell) in player.farm.iter().enumerate() {
        if let Tile::Field { crop, remaining } = cell.tile {
            match crop {
                None if remaining != 0 => {
                    return Err("empty field carries crops".into());
                }
                Some(Crop::Grain) if remaining == 0 || remaining > 3 + b115_extra => {
                    return Err("invalid grain stack".into());
                }
                Some(Crop::Vegetable) if remaining == 0 || remaining > 2 + b115_extra => {
                    return Err("invalid vegetable stack".into());
                }
                _ => (),
            }
        }
        if matches!(cell.tile, Tile::Pasture { .. }) && !covered.contains(&cell_index) {
            return Err("pasture tile orphan".into());
        }
        if cell.stable && !matches!(cell.tile, Tile::Empty | Tile::Pasture { .. }) {
            return Err("stable placed on room/field".into());
        }
        if cell.stable_animal.is_some() && (!cell.stable || !matches!(cell.tile, Tile::Empty)) {
            return Err("invalid unfenced stable animal".into());
        }
        // C089 厩の親方: exactly one unfenced stable may hold up to 3
        // same-species animals (base E012 capacity 1, raised to 3).
        // E012 家畜の寝床: any unfenced stable may hold up to 2 same-species animals
        // (base 1, raised by 1).
        let has_e012 = player.played_cards.iter().any(|c| c == "E012");
        let stable_capacity = if player.c089_stable_master {
            player.unfenced_stable_capacity().max(3)
        } else if has_e012 {
            player.unfenced_stable_capacity().max(2)
        } else {
            player.unfenced_stable_capacity()
        };
        if cell.stable_extra > 0
            && (cell.stable_animal.is_none() || cell.stable_extra >= stable_capacity)
        {
            return Err("unfenced stable over capacity".into());
        }
    }
    // C089 厩の親方: at most one unfenced stable may hold extra animals
    // (stable_extra > 0). Two or more enhanced cells is invalid even if each
    // is individually within capacity.
    if player.c089_stable_master {
        let enhanced_count = player.farm.iter().filter(|c| c.stable_extra > 0).count();
        if enhanced_count > 1 {
            return Err("C089: only one unfenced stable may hold extra animals".into());
        }
    }
    Ok(())
}

/// orthogonal neighbors in 5 columns x 3 rows, 0-indexed.
pub fn neighbors(cell: usize) -> Vec<usize> {
    let x = cell % 5;
    let y = cell / 5;
    let mut out = Vec::new();
    if x > 0 {
        out.push(cell - 1);
    }
    if x < 4 {
        out.push(cell + 1);
    }
    if y > 0 {
        out.push(cell - 5);
    }
    if y < 2 {
        out.push(cell + 5);
    }
    out
}

/// Set of existing fence segments around a group of farm cells.
pub fn pasture_border(cells: &[usize]) -> BTreeSet<(u8, u8)> {
    let mut result = BTreeSet::new();
    for &cell in cells {
        if cell >= FARM_CELLS {
            continue;
        }
        let x = (cell % 5) as u8;
        let y = (cell / 5) as u8;
        let a = y * 6 + x;
        let b = a + 1;
        let c = a + 6;
        let d = c + 1;
        for (u, v) in [(a, b), (a, c), (b, d), (c, d)] {
            if !result.insert((u, v)) {
                result.remove(&(u, v));
            }
        }
    }
    result
}

/// The four fence edges (top, bottom, left, right) of one farm cell, in the
/// same vertex encoding used by [`pasture_border`].
pub fn cell_edges(cell: usize) -> [(u8, u8); 4] {
    let x = (cell % 5) as u8;
    let y = (cell / 5) as u8;
    let a = y * 6 + x;
    let b = a + 1;
    let c = a + 6;
    let d = c + 1;
    [(a, b), (a, c), (b, d), (c, d)]
}

/// Every fence edge on the outer perimeter of the 3x5 farm board (the edges
/// that touch the board border). B030/E016/C016 cost rules are defined against
/// this set.
pub fn perimeter_edges() -> BTreeSet<(u8, u8)> {
    let mut out = BTreeSet::new();
    for x in 0..5u8 {
        // top edge of cell (x, 0)
        out.insert((x, x + 1));
        // bottom edge of cell (x, 2)
        out.insert((18 + x, 19 + x));
    }
    for y in 0..3u8 {
        // left edge of cell (0, y)
        out.insert((6 * y, 6 * y + 6));
        // right edge of cell (4, y)
        out.insert((6 * y + 5, 6 * y + 11));
    }
    out
}

/// Whether a fence edge lies on the outer perimeter of the farm board.
pub fn is_perimeter_edge(edge: (u8, u8)) -> bool {
    perimeter_edges().contains(&edge)
}
