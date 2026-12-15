//! Tier-3 optional other-player action interrupts, trades, and reactions
//! (Kanban `t_bcf3ae94` Batch B — 10 cards):
//! - `C152` 人形使い (Puppeteer)
//! - `C153` 原型製作者 (Pattern Maker)
//! - `C167` 家畜買い取り人 (Cattle Buyer)
//! - `D128` 建設の獅子 (Building Tycoon)
//! - `D149` 臨時労働者 (Casual Worker)
//! - `D161` キャベツ買い (Cabbage Buyer)
//! - `E095` 製粉業者 (Miller)
//! - `E148` 怠け者 (Lazybones)
//! - `E149` 真夜中の柵作り (Midnight Fencer)
//! - `E167` 酪農家 (Dairy Crier)

use crate::model::{Good, Space, Supply};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Identifies one of the 10 Tier-3 cards in Kanban `t_bcf3ae94` Batch B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum OtherPlayerInterruptBatchBCardKind {
    /// C152 人形使い (Puppeteer): when another player uses Traveling Players,
    /// pay them 1 food to play 1 occupation for free.
    C152Puppeteer,
    /// C153 原型製作者 (Pattern Maker): when another player renovates,
    /// exchange exactly 2 wood for 1 grain, 1 food, and 1 bonus point.
    C153PatternMaker,
    /// C167 家畜買い取り人 (Cattle Buyer): when another player uses Fencing,
    /// optionally buy 1 sheep (1 food), 1 wild boar (2 food), or 1 cattle (2 food).
    C167CattleBuyer,
    /// D128 建設の獅子 (Building Tycoon): when another player builds 1+ rooms,
    /// pay them 1 food to immediately build exactly 1 room paying normal cost.
    D128BuildingTycoon,
    /// D149 臨時労働者 (Casual Worker): when another player uses a Quarry,
    /// either gain 1 food OR build 1 stable without paying wood cost.
    D149CasualWorker,
    /// D161 キャベツ買い (Cabbage Buyer): when any player renovates, buy 1 vegetable
    /// for 3 food (no improvement), 2 food (minor), or 1 food (major).
    D161CabbageBuyer,
    /// E095 製粉業者 (Miller): on play may build a baking improvement at normal cost;
    /// when another player uses Grain Seeds, get an immediate Bake Bread action.
    E095Miller,
    /// E148 怠け者 (Lazybones): on play place up to 1 unbuilt stable onto each of
    /// Grain Seeds, Farmland, Day Laborer, and Farm Expansion; build it free when
    /// another player uses that space.
    E148Lazybones,
    /// E149 真夜中の柵作り (Midnight Fencer): at Round 14 harvest start, take up to
    /// 2 unbuilt fences from each opponent and build them for free (>15 fences allowed).
    E149MidnightFencer,
    /// E167 酪農家 (Dairy Crier): on play every player chooses 2 sheep or 2 food;
    /// the owner also gains 1 cattle.
    E167DairyCrier,
}

impl OtherPlayerInterruptBatchBCardKind {
    /// Returns the canonical BGA card identifier.
    pub const fn card_id(self) -> &'static str {
        match self {
            Self::C152Puppeteer => "C152",
            Self::C153PatternMaker => "C153",
            Self::C167CattleBuyer => "C167",
            Self::D128BuildingTycoon => "D128",
            Self::D149CasualWorker => "D149",
            Self::D161CabbageBuyer => "D161",
            Self::E095Miller => "E095",
            Self::E148Lazybones => "E148",
            Self::E149MidnightFencer => "E149",
            Self::E167DairyCrier => "E167",
        }
    }
}

/// Livestock species purchased or granted by interrupt/on-play cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LivestockKind {
    Sheep,
    WildBoar,
    Cattle,
}

impl LivestockKind {
    /// Food cost for `C167` Cattle Buyer.
    pub const fn c167_food_cost(self) -> u32 {
        match self {
            Self::Sheep => 1,
            Self::WildBoar | Self::Cattle => 2,
        }
    }
}

/// Mutually exclusive choice for `D149` Casual Worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CasualWorkerChoice {
    GainFood,
    BuildFreeStable,
}

/// Improvement played alongside a renovation for `D161` Cabbage Buyer pricing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RenovationImprovementKind {
    None,
    Minor,
    Major,
}

impl RenovationImprovementKind {
    /// Food cost for buying 1 vegetable via `D161` Cabbage Buyer.
    pub const fn d161_food_cost(self) -> u32 {
        match self {
            Self::None => 3,
            Self::Minor => 2,
            Self::Major => 1,
        }
    }
}

/// Per-player choice when `E167` Dairy Crier is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DairyCrierChoice {
    TwoSheep,
    TwoFood,
}

/// Result of resolving `E167` Dairy Crier for all players.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DairyCrierOutcome {
    pub sheep_gained_by_player: Vec<u32>,
    pub food_gained_by_player: Vec<u32>,
    pub owner_cattle_gained: u32,
}

/// Tracks unbuilt stables placed on the 4 action spaces by `E148` Lazybones.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct LazybonesBoardState {
    pub owner: usize,
    pub stables_on_spaces: BTreeSet<Space>,
}

/// The 4 fixed action spaces eligible for `E148` Lazybones.
pub const E148_LAZYBONES_SPACES: [Space; 4] = [
    Space::GrainSeeds,
    Space::Farmland,
    Space::DayLaborer,
    Space::FarmExpansion,
];

impl LazybonesBoardState {
    /// Initializes `E148` on play by placing up to 1 unbuilt stable per eligible space,
    /// bounded by the owner's available unbuilt stables and requested target spaces.
    pub fn on_play(
        owner: usize,
        available_unbuilt_stables: u32,
        chosen_spaces: &[Space],
    ) -> Result<(Self, u32), String> {
        let mut placed = BTreeSet::new();
        for &space in chosen_spaces {
            if !E148_LAZYBONES_SPACES.contains(&space) {
                return Err(format!("E148 does not allow placing a stable on {space:?}"));
            }
            if placed.len() as u32 >= available_unbuilt_stables {
                break;
            }
            placed.insert(space);
        }
        let count = placed.len() as u32;
        Ok((
            Self {
                owner,
                stables_on_spaces: placed,
            },
            count,
        ))
    }

    /// Triggers when another player uses `used_space`: if a stable was placed there,
    /// removes it and returns `true` so the owner builds it for free.
    pub fn trigger_on_space(&mut self, acting_player: usize, used_space: Space) -> bool {
        if acting_player == self.owner {
            return false;
        }
        self.stables_on_spaces.remove(&used_space)
    }
}

/// Outcome returned by single-event Batch B resolvers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BatchBInterruptOutcome {
    pub triggered: bool,
    pub bonus_points_awarded: u32,
    pub free_occupation_granted: bool,
    pub exact_one_room_build_granted: bool,
    pub free_stable_built: bool,
    pub free_bake_bread_granted: bool,
    pub baking_improvement_build_granted: bool,
    pub purchased_livestock: Option<LivestockKind>,
}

/// Outcome returned by `E149` Midnight Fencer at Round 14 harvest start.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidnightFencerOutcome {
    pub taken_per_opponent: Vec<(usize, u32)>,
    pub total_free_fences_built: u32,
    pub allow_over_15_fences: bool,
}

fn add_good(supply: &mut Supply, good: Good, amount: u32) {
    supply.set(good, supply.get(good).saturating_add(amount));
}

/// `C152` 人形使い (Puppeteer): when another player uses `Space::TravelingPlayers`,
/// owner pays that player 1 food to immediately play 1 occupation for free.
pub fn resolve_c152_puppeteer(
    owner: usize,
    acting_player: usize,
    used_space: Space,
    owner_supply: &mut Supply,
    actor_supply: &mut Supply,
) -> Result<BatchBInterruptOutcome, String> {
    if acting_player == owner || used_space != Space::TravelingPlayers {
        return Ok(BatchBInterruptOutcome::default());
    }
    owner_supply.pay(Good::Food, 1)?;
    add_good(actor_supply, Good::Food, 1);
    Ok(BatchBInterruptOutcome {
        triggered: true,
        free_occupation_granted: true,
        ..BatchBInterruptOutcome::default()
    })
}

/// `C153` 原型製作者 (Pattern Maker): when another player renovates, owner may
/// exchange exactly 2 wood for 1 grain, 1 food, and 1 bonus point.
pub fn resolve_c153_pattern_maker(
    owner: usize,
    acting_player: usize,
    owner_supply: &mut Supply,
) -> Result<BatchBInterruptOutcome, String> {
    if acting_player == owner {
        return Ok(BatchBInterruptOutcome::default());
    }
    owner_supply.pay(Good::Wood, 2)?;
    add_good(owner_supply, Good::Grain, 1);
    add_good(owner_supply, Good::Food, 1);
    Ok(BatchBInterruptOutcome {
        triggered: true,
        bonus_points_awarded: 1,
        ..BatchBInterruptOutcome::default()
    })
}

/// `C167` 家畜買い取り人 (Cattle Buyer): when another player uses `Space::Fencing`,
/// owner may buy exactly 1 sheep (1 food), 1 wild boar (2 food), or 1 cattle (2 food).
pub fn resolve_c167_cattle_buyer(
    owner: usize,
    acting_player: usize,
    used_space: Space,
    choice: LivestockKind,
    owner_supply: &mut Supply,
) -> Result<BatchBInterruptOutcome, String> {
    if acting_player == owner || used_space != Space::Fencing {
        return Ok(BatchBInterruptOutcome::default());
    }
    owner_supply.pay(Good::Food, choice.c167_food_cost())?;
    Ok(BatchBInterruptOutcome {
        triggered: true,
        purchased_livestock: Some(choice),
        ..BatchBInterruptOutcome::default()
    })
}

/// `D128` 建設の獅子 (Building Tycoon): when another player builds 1+ rooms,
/// owner may pay that player 1 food to immediately build exactly 1 room at normal cost.
pub fn resolve_d128_building_tycoon(
    owner: usize,
    acting_player: usize,
    rooms_built_by_actor: u32,
    owner_supply: &mut Supply,
    actor_supply: &mut Supply,
) -> Result<BatchBInterruptOutcome, String> {
    if acting_player == owner || rooms_built_by_actor == 0 {
        return Ok(BatchBInterruptOutcome::default());
    }
    owner_supply.pay(Good::Food, 1)?;
    add_good(actor_supply, Good::Food, 1);
    Ok(BatchBInterruptOutcome {
        triggered: true,
        exact_one_room_build_granted: true,
        ..BatchBInterruptOutcome::default()
    })
}

/// `D149` 臨時労働者 (Casual Worker): when another player uses either Quarry
/// (`WesternQuarry` or `EasternQuarry`), owner chooses either +1 food OR 1 free stable.
pub fn resolve_d149_casual_worker(
    owner: usize,
    acting_player: usize,
    used_space: Space,
    choice: CasualWorkerChoice,
    owner_supply: &mut Supply,
) -> BatchBInterruptOutcome {
    let is_quarry = matches!(used_space, Space::WesternQuarry | Space::EasternQuarry);
    if acting_player == owner || !is_quarry {
        return BatchBInterruptOutcome::default();
    }
    match choice {
        CasualWorkerChoice::GainFood => {
            add_good(owner_supply, Good::Food, 1);
            BatchBInterruptOutcome {
                triggered: true,
                ..BatchBInterruptOutcome::default()
            }
        }
        CasualWorkerChoice::BuildFreeStable => BatchBInterruptOutcome {
            triggered: true,
            free_stable_built: true,
            ..BatchBInterruptOutcome::default()
        },
    }
}

/// `D161` キャベツ買い (Cabbage Buyer): when any player (including owner) renovates,
/// owner may buy 1 vegetable for 3 food (no improvement), 2 food (minor), or 1 food (major).
pub fn resolve_d161_cabbage_buyer(
    improvement_played: RenovationImprovementKind,
    owner_supply: &mut Supply,
) -> Result<BatchBInterruptOutcome, String> {
    owner_supply.pay(Good::Food, improvement_played.d161_food_cost())?;
    add_good(owner_supply, Good::Vegetable, 1);
    Ok(BatchBInterruptOutcome {
        triggered: true,
        ..BatchBInterruptOutcome::default()
    })
}

/// `E095` 製粉業者 (Miller) on-play: owner may build a baking improvement at normal cost.
pub fn resolve_e095_miller_on_play(
    choose_build_baking_improvement: bool,
) -> BatchBInterruptOutcome {
    BatchBInterruptOutcome {
        triggered: choose_build_baking_improvement,
        baking_improvement_build_granted: choose_build_baking_improvement,
        ..BatchBInterruptOutcome::default()
    }
}

/// `E095` 製粉業者 (Miller) reaction: when another player uses `Space::GrainSeeds`,
/// owner gains an immediate Bake Bread action.
pub fn resolve_e095_miller_on_grain_seeds(
    owner: usize,
    acting_player: usize,
    used_space: Space,
) -> BatchBInterruptOutcome {
    if acting_player == owner || used_space != Space::GrainSeeds {
        return BatchBInterruptOutcome::default();
    }
    BatchBInterruptOutcome {
        triggered: true,
        free_bake_bread_granted: true,
        ..BatchBInterruptOutcome::default()
    }
}

/// `E149` 真夜中の柵作り (Midnight Fencer): at Round 14 harvest start, take up to
/// 2 unbuilt fences from each opponent and build them for free (>15 fences allowed).
pub fn resolve_e149_midnight_fencer(
    owner: usize,
    round: u8,
    opponent_unbuilt_fences: &mut [u32],
    requested_per_player: &[u32],
) -> MidnightFencerOutcome {
    if round != 14 {
        return MidnightFencerOutcome::default();
    }
    let mut taken_per_opponent = Vec::new();
    let mut total = 0u32;
    for (player_idx, unbuilt) in opponent_unbuilt_fences.iter_mut().enumerate() {
        if player_idx == owner {
            continue;
        }
        let wanted = requested_per_player.get(player_idx).copied().unwrap_or(2);
        let take = wanted.min(2).min(*unbuilt);
        *unbuilt -= take;
        if take > 0 {
            taken_per_opponent.push((player_idx, take));
            total += take;
        }
    }
    MidnightFencerOutcome {
        taken_per_opponent,
        total_free_fences_built: total,
        allow_over_15_fences: total > 0,
    }
}

/// `E167` 酪農家 (Dairy Crier): on play, every player (including owner) chooses
/// 2 sheep or 2 food; the owner also gains 1 cattle.
pub fn resolve_e167_dairy_crier(
    owner: usize,
    choices: &[DairyCrierChoice],
    supplies: &mut [Supply],
) -> Result<DairyCrierOutcome, String> {
    if choices.len() != supplies.len() || owner >= supplies.len() {
        return Err("E167 choices/supplies length mismatch or invalid owner".to_string());
    }
    let mut sheep_gained_by_player = vec![0u32; supplies.len()];
    let mut food_gained_by_player = vec![0u32; supplies.len()];
    for (idx, (&choice, supply)) in choices.iter().zip(supplies.iter_mut()).enumerate() {
        match choice {
            DairyCrierChoice::TwoSheep => sheep_gained_by_player[idx] = 2,
            DairyCrierChoice::TwoFood => {
                add_good(supply, Good::Food, 2);
                food_gained_by_player[idx] = 2;
            }
        }
    }
    Ok(DairyCrierOutcome {
        sheep_gained_by_player,
        food_gained_by_player,
        owner_cattle_gained: 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c152_puppeteer_pays_actor_1_food_for_free_occupation_only_on_other_traveling_players() {
        let mut owner = Supply::default();
        owner.set(Good::Food, 2);
        let mut actor = Supply::default();

        // Owner's own Traveling Players does not trigger.
        let own =
            resolve_c152_puppeteer(0, 0, Space::TravelingPlayers, &mut owner, &mut actor).unwrap();
        assert!(!own.triggered);
        assert_eq!(owner.get(Good::Food), 2);

        // Other player on Fishing does not trigger.
        let wrong = resolve_c152_puppeteer(0, 1, Space::Fishing, &mut owner, &mut actor).unwrap();
        assert!(!wrong.triggered);

        // Other player on Traveling Players triggers.
        let ok =
            resolve_c152_puppeteer(0, 1, Space::TravelingPlayers, &mut owner, &mut actor).unwrap();
        assert!(ok.triggered);
        assert!(ok.free_occupation_granted);
        assert_eq!(owner.get(Good::Food), 1);
        assert_eq!(actor.get(Good::Food), 1);
    }

    #[test]
    fn c153_pattern_maker_exchanges_2_wood_for_grain_food_and_1_bp() {
        let mut owner = Supply::default();
        owner.set(Good::Wood, 2);

        assert!(
            !resolve_c153_pattern_maker(0, 0, &mut owner)
                .unwrap()
                .triggered
        );

        let res = resolve_c153_pattern_maker(0, 1, &mut owner).unwrap();
        assert!(res.triggered);
        assert_eq!(res.bonus_points_awarded, 1);
        assert_eq!(owner.get(Good::Wood), 0);
        assert_eq!(owner.get(Good::Grain), 1);
        assert_eq!(owner.get(Good::Food), 1);
    }

    #[test]
    fn c167_cattle_buyer_pricing_and_space_filter() {
        let mut owner = Supply::default();
        owner.set(Good::Food, 5);

        let sheep =
            resolve_c167_cattle_buyer(0, 1, Space::Fencing, LivestockKind::Sheep, &mut owner)
                .unwrap();
        assert_eq!(sheep.purchased_livestock, Some(LivestockKind::Sheep));
        assert_eq!(owner.get(Good::Food), 4);

        let boar =
            resolve_c167_cattle_buyer(0, 1, Space::Fencing, LivestockKind::WildBoar, &mut owner)
                .unwrap();
        assert_eq!(boar.purchased_livestock, Some(LivestockKind::WildBoar));
        assert_eq!(owner.get(Good::Food), 2);

        let cattle =
            resolve_c167_cattle_buyer(0, 1, Space::Fencing, LivestockKind::Cattle, &mut owner)
                .unwrap();
        assert_eq!(cattle.purchased_livestock, Some(LivestockKind::Cattle));
        assert_eq!(owner.get(Good::Food), 0);
    }

    #[test]
    fn d128_building_tycoon_grants_exact_one_room_on_other_room_build() {
        let mut owner = Supply::default();
        owner.set(Good::Food, 1);
        let mut actor = Supply::default();

        assert!(
            !resolve_d128_building_tycoon(0, 1, 0, &mut owner, &mut actor)
                .unwrap()
                .triggered
        );
        let res = resolve_d128_building_tycoon(0, 1, 2, &mut owner, &mut actor).unwrap();
        assert!(res.triggered);
        assert!(res.exact_one_room_build_granted);
        assert_eq!(owner.get(Good::Food), 0);
        assert_eq!(actor.get(Good::Food), 1);
    }

    #[test]
    fn d149_casual_worker_exclusive_food_or_free_stable_on_either_quarry() {
        let mut owner = Supply::default();

        let food = resolve_d149_casual_worker(
            0,
            1,
            Space::WesternQuarry,
            CasualWorkerChoice::GainFood,
            &mut owner,
        );
        assert!(food.triggered);
        assert!(!food.free_stable_built);
        assert_eq!(owner.get(Good::Food), 1);

        let stable = resolve_d149_casual_worker(
            0,
            1,
            Space::EasternQuarry,
            CasualWorkerChoice::BuildFreeStable,
            &mut owner,
        );
        assert!(stable.triggered);
        assert!(stable.free_stable_built);
        assert_eq!(owner.get(Good::Food), 1);
    }

    #[test]
    fn d161_cabbage_buyer_tiered_food_cost_for_any_player_renovation() {
        let mut owner = Supply::default();
        owner.set(Good::Food, 6);

        resolve_d161_cabbage_buyer(RenovationImprovementKind::None, &mut owner).unwrap();
        assert_eq!(owner.get(Good::Food), 3);
        assert_eq!(owner.get(Good::Vegetable), 1);

        resolve_d161_cabbage_buyer(RenovationImprovementKind::Minor, &mut owner).unwrap();
        assert_eq!(owner.get(Good::Food), 1);
        assert_eq!(owner.get(Good::Vegetable), 2);

        resolve_d161_cabbage_buyer(RenovationImprovementKind::Major, &mut owner).unwrap();
        assert_eq!(owner.get(Good::Food), 0);
        assert_eq!(owner.get(Good::Vegetable), 3);
    }

    #[test]
    fn e095_miller_on_play_and_grain_seeds_bake_bread() {
        let on_play = resolve_e095_miller_on_play(true);
        assert!(on_play.baking_improvement_build_granted);

        assert!(!resolve_e095_miller_on_grain_seeds(0, 0, Space::GrainSeeds).triggered);
        let bake = resolve_e095_miller_on_grain_seeds(0, 1, Space::GrainSeeds);
        assert!(bake.triggered);
        assert!(bake.free_bake_bread_granted);
    }

    #[test]
    fn e148_lazybones_places_and_triggers_stables_once_per_space() {
        let (mut state, placed) =
            LazybonesBoardState::on_play(0, 3, &E148_LAZYBONES_SPACES).unwrap();
        assert_eq!(placed, 3);
        assert!(!state.trigger_on_space(0, Space::GrainSeeds));
        assert!(state.trigger_on_space(1, Space::GrainSeeds));
        assert!(!state.trigger_on_space(1, Space::GrainSeeds));
        assert!(state.trigger_on_space(2, Space::Farmland));
    }

    #[test]
    fn e149_midnight_fencer_takes_up_to_2_unbuilt_fences_per_opponent_in_round_14() {
        let mut fences = vec![5, 3, 1, 0];
        let early = resolve_e149_midnight_fencer(0, 13, &mut fences, &[2, 2, 2, 2]);
        assert_eq!(early.total_free_fences_built, 0);

        let r14 = resolve_e149_midnight_fencer(0, 14, &mut fences, &[2, 2, 2, 2]);
        assert_eq!(r14.total_free_fences_built, 3);
        assert!(r14.allow_over_15_fences);
        assert_eq!(r14.taken_per_opponent, vec![(1, 2), (2, 1)]);
        assert_eq!(fences, vec![5, 1, 0, 0]);
    }

    #[test]
    fn e167_dairy_crier_grants_all_players_choice_and_owner_cattle() {
        let mut supplies = vec![Supply::default(), Supply::default(), Supply::default()];
        let choices = vec![
            DairyCrierChoice::TwoSheep,
            DairyCrierChoice::TwoFood,
            DairyCrierChoice::TwoSheep,
        ];
        let out = resolve_e167_dairy_crier(0, &choices, &mut supplies).unwrap();
        assert_eq!(out.sheep_gained_by_player, vec![2, 0, 2]);
        assert_eq!(out.food_gained_by_player, vec![0, 2, 0]);
        assert_eq!(out.owner_cattle_gained, 1);
        assert_eq!(supplies[1].get(Good::Food), 2);
    }
}
