//! Tier-2 action-space trigger cards (additional/replacement actions on space use)
//! (Kanban `t_11deb5dd` / Issue #580 — 17 remaining cards):
//! - `A095` 釣り師 (Angler)
//! - `A115` 森林官 (Chief Forester)
//! - `B015` 工作台 (Carpenter's Bench)
//! - `B026` 農地の柵 (Agrarian Fences)
//! - `B087` 小作人 (Cottager)
//! - `B128` 配管工 (Plumber)
//! - `B131` 装備職人 (Equipper)
//! - `C015` 格子垣 (Trellis)
//! - `C025` 蒸気機関 (Steam Machine)
//! - `C090` 畑番 (Field Watchman)
//! - `C091` 耕作の英雄 (Plow Hero)
//! - `C131` 家庭教師 (Private Teacher)
//! - `D016` 森の畜舎 (Woodland Barn)
//! - `D112` 農村の教師 (Rural Teacher)
//! - `E115` 種の奉公人 (Seed Servant)
//! - `E130` やり手 (Overachiever)
//! - `E131` 市場長 (Market Master)

use crate::model::{Good, Space, Supply};
use serde::{Deserialize, Serialize};

/// Identifies one of the 17 Tier-2 action-space trigger cards in Kanban `t_11deb5dd` / Issue #580.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpaceTriggerBatchCardKind {
    A095Angler,
    A115ChiefForester,
    B015CarpentersBench,
    B026AgrarianFences,
    B087Cottager,
    B128Plumber,
    B131Equipper,
    C015Trellis,
    C025SteamMachine,
    C090FieldWatchman,
    C091PlowHero,
    C131PrivateTeacher,
    D016WoodlandBarn,
    D112RuralTeacher,
    E115SeedServant,
    E130Overachiever,
    E131MarketMaster,
}

impl SpaceTriggerBatchCardKind {
    /// Returns the canonical BGA card identifier.
    pub const fn card_id(self) -> &'static str {
        match self {
            Self::A095Angler => "A095",
            Self::A115ChiefForester => "A115",
            Self::B015CarpentersBench => "B015",
            Self::B026AgrarianFences => "B026",
            Self::B087Cottager => "B087",
            Self::B128Plumber => "B128",
            Self::B131Equipper => "B131",
            Self::C015Trellis => "C015",
            Self::C025SteamMachine => "C025",
            Self::C090FieldWatchman => "C090",
            Self::C091PlowHero => "C091",
            Self::C131PrivateTeacher => "C131",
            Self::D016WoodlandBarn => "D016",
            Self::D112RuralTeacher => "D112",
            Self::E115SeedServant => "E115",
            Self::E130Overachiever => "E130",
            Self::E131MarketMaster => "E131",
        }
    }
}

/// Granted follow-up or pre-action kind for Tier-2 space trigger cards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpaceTriggerAction {
    BuildMajorOrMinorImprovement,
    BuildMinorImprovementFromHand,
    PlayOccupation { food_cost: u32 },
    Sow { max_fields: Option<u32> },
    BakeBread,
    BuildFences,
    BuildPastureWithWoodCap { max_wood: u32, free_fences: u32 },
    BuildRoomOrRenovate,
    RenovateWithDiscount { clay_or_stone_discount: u32 },
    PlowField { count: u32 },
    BuildFreeStable,
    BuildMajorOrMinorWithAnyResourceDiscount { discount: u32 },
}

/// Choice for `B026` Agrarian Fences when using `Space::GrainUtilization`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GrainUtilizationReplacement {
    KeepBoth,
    ReplaceSowWithBuildFences,
    ReplaceBakeWithBuildFences,
}

/// Returns `true` if `space` is a wood accumulation space (`Forest`, `Copse`, `Grove`).
pub const fn is_wood_accumulation_space(space: Space) -> bool {
    matches!(space, Space::Forest | Space::Copse | Space::Grove)
}

/// Returns `true` if `space` is an accumulation space for `C025` Steam Machine.
pub const fn is_accumulation_space(space: Space) -> bool {
    matches!(
        space,
        Space::Forest
            | Space::ClayPit
            | Space::ReedBank
            | Space::Fishing
            | Space::SheepMarket
            | Space::WesternQuarry
            | Space::PigMarket
            | Space::CattleMarket
            | Space::EasternQuarry
            | Space::Copse
            | Space::Grove
            | Space::Hollow
            | Space::TravelingPlayers
    )
}

/// `A095` 釣り師 (Angler): evaluate `Space::Fishing` food count BEFORE collecting.
/// If `<= 2`, grants a Major-or-Minor Improvement action after the space action.
pub const fn resolve_a095_angler(
    used_space: Space,
    fishing_food_before_collect: u32,
) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::Fishing) && fishing_food_before_collect <= 2 {
        Some(SpaceTriggerAction::BuildMajorOrMinorImprovement)
    } else {
        None
    }
}

/// `A115` 森林官 (Chief Forester): after using a wood accumulation space,
/// grants an extra Sow action for exact 1 field.
pub const fn resolve_a115_chief_forester(used_space: Space) -> Option<SpaceTriggerAction> {
    if is_wood_accumulation_space(used_space) {
        Some(SpaceTriggerAction::Sow {
            max_fields: Some(1),
        })
    } else {
        None
    }
}

/// `B015` 工作台 (Carpenter's Bench): after using a wood accumulation space,
/// owner may build 1 pasture using only the wood taken from that space (+1 free fence).
pub const fn resolve_b015_carpenters_bench(
    used_space: Space,
    wood_taken: u32,
) -> Option<SpaceTriggerAction> {
    if is_wood_accumulation_space(used_space) && wood_taken > 0 {
        Some(SpaceTriggerAction::BuildPastureWithWoodCap {
            max_wood: wood_taken,
            free_fences: 1,
        })
    } else {
        None
    }
}

/// `B026` 農地の柵 (Agrarian Fences): on `Space::GrainUtilization`, may replace
/// either Sow or Bake Bread with a Build Fences action at normal cost.
pub const fn resolve_b026_agrarian_fences(
    used_space: Space,
    choice: GrainUtilizationReplacement,
) -> Option<SpaceTriggerAction> {
    if !matches!(used_space, Space::GrainUtilization) {
        return None;
    }
    match choice {
        GrainUtilizationReplacement::KeepBoth => None,
        GrainUtilizationReplacement::ReplaceSowWithBuildFences
        | GrainUtilizationReplacement::ReplaceBakeWithBuildFences => {
            Some(SpaceTriggerAction::BuildFences)
        }
    }
}

/// `B087` 小作人 (Cottager): each time owner uses `Space::DayLaborer`,
/// may build 1 room or renovate (paying normal cost).
pub const fn resolve_b087_cottager(used_space: Space) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::DayLaborer) {
        Some(SpaceTriggerAction::BuildRoomOrRenovate)
    } else {
        None
    }
}

/// `B128` 配管工 (Plumber): each time owner uses `Space::MajorImprovement`,
/// may take a Renovation action with cost reduced by 2 clay OR 2 stone (one material only).
pub const fn resolve_b128_plumber(used_space: Space) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::MajorImprovement) {
        Some(SpaceTriggerAction::RenovateWithDiscount {
            clay_or_stone_discount: 2,
        })
    } else {
        None
    }
}

/// `B131` 装備職人 (Equipper): after using a wood accumulation space,
/// owner may play 1 minor improvement from hand (normal cost & prerequisites).
pub const fn resolve_b131_equipper(used_space: Space) -> Option<SpaceTriggerAction> {
    if is_wood_accumulation_space(used_space) {
        Some(SpaceTriggerAction::BuildMinorImprovementFromHand)
    } else {
        None
    }
}

/// `C015` 格子垣 (Trellis): before taking `Space::PigMarket`, owner may first
/// take 1 Build Fences action at normal cost.
pub const fn resolve_c015_trellis(used_space: Space) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::PigMarket) {
        Some(SpaceTriggerAction::BuildFences)
    } else {
        None
    }
}

/// `C025` 蒸気機関 (Steam Machine): in work phase, when the last action space you used
/// was an accumulation space, immediately take a Bake Bread action.
pub const fn resolve_c025_steam_machine(
    is_work_phase: bool,
    used_space: Space,
) -> Option<SpaceTriggerAction> {
    if is_work_phase && is_accumulation_space(used_space) {
        Some(SpaceTriggerAction::BakeBread)
    } else {
        None
    }
}

/// `C090` 畑番 (Field Watchman): each time `Space::GrainSeeds` is used,
/// owner may additionally plow 1 field (no good gained).
pub const fn resolve_c090_field_watchman(used_space: Space) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::GrainSeeds) {
        Some(SpaceTriggerAction::PlowField { count: 1 })
    } else {
        None
    }
}

/// `C091` 耕作の英雄 (Plow Hero): when the first person placed this round uses
/// `Space::Farmland` or `Space::Cultivation`, owner may pay 1 food to plow 1 additional field.
pub fn resolve_c091_plow_hero(
    used_space: Space,
    is_first_person_of_round: bool,
    owner_supply: &mut Supply,
) -> Result<Option<SpaceTriggerAction>, String> {
    let is_plow_space = matches!(used_space, Space::Farmland | Space::Cultivation);
    if !is_first_person_of_round || !is_plow_space {
        return Ok(None);
    }
    owner_supply.pay(Good::Food, 1)?;
    Ok(Some(SpaceTriggerAction::PlowField { count: 1 }))
}

/// `C131` 家庭教師 (Private Teacher): each time owner uses `Space::GrainSeeds` while any
/// Lessons space (`Lessons` or `ExtraLessons`) is occupied, may play 1 occupation at normal cost.
pub const fn resolve_c131_private_teacher(
    used_space: Space,
    any_lessons_occupied: bool,
) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::GrainSeeds) && any_lessons_occupied {
        Some(SpaceTriggerAction::PlayOccupation { food_cost: 1 })
    } else {
        None
    }
}

/// `D016` 森の畜舎 (Woodland Barn): before using `Space::SheepMarket` or `Space::CattleMarket`,
/// owner may build 1 stable for free (0 wood).
pub const fn resolve_d016_woodland_barn(used_space: Space) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::SheepMarket | Space::CattleMarket) {
        Some(SpaceTriggerAction::BuildFreeStable)
    } else {
        None
    }
}

/// `D112` 農村の教師 (Rural Teacher): each time owner uses `Space::MajorImprovement`,
/// gain 1 grain and optionally take a Sow action afterward.
pub fn resolve_d112_rural_teacher(
    used_space: Space,
    owner_supply: &mut Supply,
) -> Option<SpaceTriggerAction> {
    if matches!(used_space, Space::MajorImprovement) {
        owner_supply.set(Good::Grain, owner_supply.get(Good::Grain).saturating_add(1));
        Some(SpaceTriggerAction::Sow { max_fields: None })
    } else {
        None
    }
}

/// `E115` 種の奉公人 (Seed Servant): after `Space::GrainSeeds` (not `GrainUtilization`) ->
/// optional Bake Bread; after `Space::VegetableSeeds` -> optional Sow.
pub const fn resolve_e115_seed_servant(used_space: Space) -> Option<SpaceTriggerAction> {
    match used_space {
        Space::GrainSeeds => Some(SpaceTriggerAction::BakeBread),
        Space::VegetableSeeds => Some(SpaceTriggerAction::Sow { max_fields: None }),
        _ => None,
    }
}

/// `E130` やり手 (Overachiever): before taking Wish for Children (`FamilyGrowthWithRoom`,
/// `FamilyGrowthNoRoom`, `ModestFamilyGrowth`) own actions, may play/build 1 additional
/// major or minor improvement with cost reduced by 1 resource of choice.
pub const fn resolve_e130_overachiever(used_space: Space) -> Option<SpaceTriggerAction> {
    if matches!(
        used_space,
        Space::FamilyGrowthWithRoom | Space::FamilyGrowthNoRoom | Space::ModestFamilyGrowth
    ) {
        Some(SpaceTriggerAction::BuildMajorOrMinorWithAnyResourceDiscount { discount: 1 })
    } else {
        None
    }
}

/// `E131` 市場長 (Market Master): when placing the last person of the round on
/// `Space::TravelingPlayers` (or `Space::ResourceMarket` in 3-player recommended errata),
/// owner may pay 1 food to play 1 occupation.
pub fn resolve_e131_market_master(
    player_count: usize,
    used_space: Space,
    is_last_person_of_round: bool,
    owner_supply: &mut Supply,
) -> Result<Option<SpaceTriggerAction>, String> {
    let eligible_space = matches!(used_space, Space::TravelingPlayers)
        || (player_count == 3 && matches!(used_space, Space::ResourceMarket));
    if !is_last_person_of_round || !eligible_space {
        return Ok(None);
    }
    owner_supply.pay(Good::Food, 1)?;
    Ok(Some(SpaceTriggerAction::PlayOccupation { food_cost: 0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a095_angler_checks_fishing_pile_before_collection() {
        assert_eq!(
            resolve_a095_angler(Space::Fishing, 2),
            Some(SpaceTriggerAction::BuildMajorOrMinorImprovement)
        );
        assert_eq!(resolve_a095_angler(Space::Fishing, 3), None);
        assert_eq!(resolve_a095_angler(Space::DayLaborer, 1), None);
    }

    #[test]
    fn a115_and_b131_and_b015_fire_on_wood_accumulation_spaces() {
        for space in [Space::Forest, Space::Copse, Space::Grove] {
            assert_eq!(
                resolve_a115_chief_forester(space),
                Some(SpaceTriggerAction::Sow {
                    max_fields: Some(1)
                })
            );
            assert_eq!(
                resolve_b131_equipper(space),
                Some(SpaceTriggerAction::BuildMinorImprovementFromHand)
            );
            assert_eq!(
                resolve_b015_carpenters_bench(space, 3),
                Some(SpaceTriggerAction::BuildPastureWithWoodCap {
                    max_wood: 3,
                    free_fences: 1
                })
            );
        }
        assert_eq!(resolve_a115_chief_forester(Space::ClayPit), None);
        assert_eq!(resolve_b015_carpenters_bench(Space::Forest, 0), None);
    }

    #[test]
    fn b026_b087_b128_c015_c025_space_triggers() {
        assert_eq!(
            resolve_b026_agrarian_fences(
                Space::GrainUtilization,
                GrainUtilizationReplacement::ReplaceBakeWithBuildFences
            ),
            Some(SpaceTriggerAction::BuildFences)
        );
        assert_eq!(
            resolve_b026_agrarian_fences(Space::GrainSeeds, GrainUtilizationReplacement::KeepBoth),
            None
        );

        assert_eq!(
            resolve_b087_cottager(Space::DayLaborer),
            Some(SpaceTriggerAction::BuildRoomOrRenovate)
        );
        assert_eq!(
            resolve_b128_plumber(Space::MajorImprovement),
            Some(SpaceTriggerAction::RenovateWithDiscount {
                clay_or_stone_discount: 2
            })
        );
        assert_eq!(
            resolve_c015_trellis(Space::PigMarket),
            Some(SpaceTriggerAction::BuildFences)
        );
        assert_eq!(
            resolve_c025_steam_machine(true, Space::ClayPit),
            Some(SpaceTriggerAction::BakeBread)
        );
        assert_eq!(resolve_c025_steam_machine(false, Space::ClayPit), None);
    }

    #[test]
    fn c090_c091_c131_d016_d112_e115_e130_e131_triggers() {
        assert_eq!(
            resolve_c090_field_watchman(Space::GrainSeeds),
            Some(SpaceTriggerAction::PlowField { count: 1 })
        );

        let mut supply = Supply::default();
        supply.set(Good::Food, 2);
        assert_eq!(
            resolve_c091_plow_hero(Space::Cultivation, false, &mut supply).unwrap(),
            None
        );
        assert_eq!(
            resolve_c091_plow_hero(Space::Farmland, true, &mut supply).unwrap(),
            Some(SpaceTriggerAction::PlowField { count: 1 })
        );
        assert_eq!(supply.get(Good::Food), 1);

        assert_eq!(
            resolve_c131_private_teacher(Space::GrainSeeds, true),
            Some(SpaceTriggerAction::PlayOccupation { food_cost: 1 })
        );
        assert_eq!(resolve_c131_private_teacher(Space::GrainSeeds, false), None);

        assert_eq!(
            resolve_d016_woodland_barn(Space::SheepMarket),
            Some(SpaceTriggerAction::BuildFreeStable)
        );
        assert_eq!(
            resolve_d016_woodland_barn(Space::CattleMarket),
            Some(SpaceTriggerAction::BuildFreeStable)
        );

        assert_eq!(
            resolve_d112_rural_teacher(Space::MajorImprovement, &mut supply),
            Some(SpaceTriggerAction::Sow { max_fields: None })
        );
        assert_eq!(supply.get(Good::Grain), 1);

        assert_eq!(
            resolve_e115_seed_servant(Space::GrainSeeds),
            Some(SpaceTriggerAction::BakeBread)
        );
        assert_eq!(
            resolve_e115_seed_servant(Space::VegetableSeeds),
            Some(SpaceTriggerAction::Sow { max_fields: None })
        );
        assert_eq!(resolve_e115_seed_servant(Space::GrainUtilization), None);

        assert_eq!(
            resolve_e130_overachiever(Space::FamilyGrowthWithRoom),
            Some(SpaceTriggerAction::BuildMajorOrMinorWithAnyResourceDiscount { discount: 1 })
        );
        assert_eq!(
            resolve_e131_market_master(3, Space::ResourceMarket, true, &mut supply).unwrap(),
            Some(SpaceTriggerAction::PlayOccupation { food_cost: 0 })
        );
        assert_eq!(supply.get(Good::Food), 0);
    }
}
