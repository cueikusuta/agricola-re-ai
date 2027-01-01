//! `Improvement`, `RoundCard`, `Space`, and board adjacency helpers.
//! Split from `src/model.rs` with no behavior changes.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Improvement {
    Fireplace2,
    Fireplace3,
    Hearth4,
    Hearth5,
    ClayOven,
    StoneOven,
    Well,
    Joinery,
    Pottery,
    Basketry,
    /// D060 大製陶所 (Large Pottery): a card-based improvement. It is
    /// deliberately NOT part of `Improvement::ALL` (the base major-improvement
    /// market, which must stay at 10 entries). The played D060 card
    /// represents this improvement without adding a second physical piece.
    LargePottery,
}
impl Improvement {
    pub const ALL: [Self; 10] = [
        Self::Fireplace2,
        Self::Fireplace3,
        Self::Hearth4,
        Self::Hearth5,
        Self::ClayOven,
        Self::StoneOven,
        Self::Well,
        Self::Joinery,
        Self::Pottery,
        Self::Basketry,
    ];
    pub fn points(self) -> i32 {
        match self {
            Self::Fireplace2 | Self::Fireplace3 | Self::Hearth4 | Self::Hearth5 => 1,
            Self::ClayOven | Self::Joinery | Self::Pottery | Self::Basketry => 2,
            Self::StoneOven => 3,
            Self::Well => 4,
            // D060 大製陶所 is worth 3 printed victory points. It is not a
            // base major improvement, so it is not scored through this path
            // because the played card already supplies those points.
            Self::LargePottery => 3,
        }
    }
    pub fn cost(self) -> Vec<(Good, u32)> {
        match self {
            Self::Fireplace2 => vec![(Good::Clay, 2)],
            Self::Fireplace3 => vec![(Good::Clay, 3)],
            Self::Hearth4 => vec![(Good::Clay, 4)],
            Self::Hearth5 => vec![(Good::Clay, 5)],
            Self::ClayOven => vec![(Good::Clay, 3), (Good::Stone, 1)],
            Self::StoneOven => vec![(Good::Clay, 1), (Good::Stone, 3)],
            Self::Well => vec![(Good::Wood, 1), (Good::Stone, 3)],
            Self::Joinery => vec![(Good::Wood, 2), (Good::Stone, 2)],
            Self::Pottery => vec![(Good::Clay, 2), (Good::Stone, 2)],
            Self::Basketry => vec![(Good::Reed, 2), (Good::Stone, 2)],
            // D060 大製陶所's printed cost is "return Pottery + 1 clay + 1
            // stone". The goods portion is expressed here; the required return
            // of Pottery is not representable in `Vec<(Good, u32)>` and is
            // handled after the play dispatcher confirms the prerequisite.
            Self::LargePottery => vec![(Good::Clay, 1), (Good::Stone, 1)],
        }
    }

    /// Stable, typed identifier for this improvement (used in A023's typed
    /// pending payload instead of a `Debug` string).
    pub fn id(&self) -> &'static str {
        match self {
            Self::Fireplace2 => "Fireplace2",
            Self::Fireplace3 => "Fireplace3",
            Self::Hearth4 => "Hearth4",
            Self::Hearth5 => "Hearth5",
            Self::ClayOven => "ClayOven",
            Self::StoneOven => "StoneOven",
            Self::Well => "Well",
            Self::Joinery => "Joinery",
            Self::Pottery => "Pottery",
            Self::Basketry => "Basketry",
            Self::LargePottery => "LargePottery",
        }
    }
    pub fn is_cooking(self) -> bool {
        matches!(
            self,
            Self::Fireplace2 | Self::Fireplace3 | Self::Hearth4 | Self::Hearth5
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundCard {
    MajorImprovement,
    Fencing,
    GrainUtilization,
    SheepMarket,
    FamilyGrowthWithRoom,
    HouseRedevelopment,
    WesternQuarry,
    VegetableSeeds,
    PigMarket,
    CattleMarket,
    EasternQuarry,
    FamilyGrowthNoRoom,
    Cultivation,
    FarmRedevelopment,
}
impl RoundCard {
    pub const ALL: [Self; 14] = [
        Self::MajorImprovement,
        Self::Fencing,
        Self::GrainUtilization,
        Self::SheepMarket,
        Self::FamilyGrowthWithRoom,
        Self::HouseRedevelopment,
        Self::WesternQuarry,
        Self::VegetableSeeds,
        Self::PigMarket,
        Self::CattleMarket,
        Self::EasternQuarry,
        Self::FamilyGrowthNoRoom,
        Self::Cultivation,
        Self::FarmRedevelopment,
    ];
    pub fn stage(self) -> u8 {
        match self {
            Self::MajorImprovement | Self::Fencing | Self::GrainUtilization | Self::SheepMarket => {
                1
            }
            Self::FamilyGrowthWithRoom | Self::HouseRedevelopment | Self::WesternQuarry => 2,
            Self::VegetableSeeds | Self::PigMarket => 3,
            Self::CattleMarket | Self::EasternQuarry => 4,
            Self::FamilyGrowthNoRoom | Self::Cultivation => 5,
            Self::FarmRedevelopment => 6,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Space {
    Forest,
    ClayPit,
    ReedBank,
    Fishing,
    DayLaborer,
    GrainSeeds,
    Farmland,
    FarmExpansion,
    MeetingPlace,
    Lessons,
    ExtraLessons,
    MajorImprovement,
    Fencing,
    GrainUtilization,
    SheepMarket,
    FamilyGrowthWithRoom,
    HouseRedevelopment,
    WesternQuarry,
    VegetableSeeds,
    PigMarket,
    CattleMarket,
    EasternQuarry,
    FamilyGrowthNoRoom,
    Cultivation,
    FarmRedevelopment,
    Copse,
    ResourceMarket,
    AnimalMarket,
    ModestFamilyGrowth,
    Grove,
    Hollow,
    TravelingPlayers,
    ForestClayGap,
    HardworkingMan,
    /// A039 Chapel: a card-hosted action space shared by all players.
    Chapel,
    /// B042 Forest Inn: a card-hosted action space shared by all players.
    ForestInn,
    /// D051 Archway: a card-hosted action space shared by all players.
    Archway,
    /// D023 開拓者の魂 (Pioneering Spirit): owner-only personal action space
    /// with round-dependent effects (R3–5 Renovation, R6–8 vegetable/boar/cattle).
    PioneeringSpirit,
    /// E081 錬金術師の研究室 (Alchemists Lab): a card-hosted action space
    /// shared by all players (Issue #3733).
    AlchemistsLab,
    /// C162 森林所有者 (Forest Owner): a card-hosted action space shared by
    /// all players (owner 4 wood, visitor 3 wood plus 1 wood to the owner).
    ForestOwner,
    Collector,
    /// D116 樹木検査人 (Tree Inspector): an owner-only personal accumulation
    /// space (+1 wood per round, reset when a Quarry is newly revealed).
    TreeInspector,
    /// E161 Elder Baker: owner-only personal space granting 3 grain.
    ElderBaker,
}
impl From<RoundCard> for Space {
    fn from(x: RoundCard) -> Self {
        match x {
            RoundCard::MajorImprovement => Self::MajorImprovement,
            RoundCard::Fencing => Self::Fencing,
            RoundCard::GrainUtilization => Self::GrainUtilization,
            RoundCard::SheepMarket => Self::SheepMarket,
            RoundCard::FamilyGrowthWithRoom => Self::FamilyGrowthWithRoom,
            RoundCard::HouseRedevelopment => Self::HouseRedevelopment,
            RoundCard::WesternQuarry => Self::WesternQuarry,
            RoundCard::VegetableSeeds => Self::VegetableSeeds,
            RoundCard::PigMarket => Self::PigMarket,
            RoundCard::CattleMarket => Self::CattleMarket,
            RoundCard::EasternQuarry => Self::EasternQuarry,
            RoundCard::FamilyGrowthNoRoom => Self::FamilyGrowthNoRoom,
            RoundCard::Cultivation => Self::Cultivation,
            RoundCard::FarmRedevelopment => Self::FarmRedevelopment,
        }
    }
}
impl Space {
    pub const BASE: [Self; 9] = [
        Self::Forest,
        Self::ClayPit,
        Self::ReedBank,
        Self::Fishing,
        Self::DayLaborer,
        Self::GrainSeeds,
        Self::Farmland,
        Self::FarmExpansion,
        Self::MeetingPlace,
    ];
    pub fn additional(self) -> bool {
        matches!(
            self,
            Self::Copse | Self::ResourceMarket | Self::AnimalMarket | Self::ModestFamilyGrowth
        )
    }
    /// Spaces printed on the multiplayer boards (occupation-only Lessons
    /// are not playable without cards).
    pub fn regular_for(players: usize) -> Vec<Self> {
        let mut result = Self::BASE.to_vec();
        match players {
            3 => result.extend([Self::Grove, Self::Hollow, Self::ResourceMarket]),
            4 => result.extend([
                Self::Copse,
                Self::Grove,
                Self::Hollow,
                Self::ResourceMarket,
                Self::TravelingPlayers,
            ]),
            _ => {}
        }
        result
    }
    pub fn extra_for(players: usize) -> Vec<Self> {
        match players {
            2 => vec![
                Self::Copse,
                Self::ResourceMarket,
                Self::AnimalMarket,
                Self::ModestFamilyGrowth,
            ],
            3 | 4 => vec![Self::AnimalMarket, Self::ModestFamilyGrowth],
            _ => vec![],
        }
    }
    pub fn additional_for(self, players: usize) -> bool {
        Self::extra_for(players).contains(&self)
    }

    /// Stable card ID for the finite card-hosted space variants.
    ///
    /// These are unit variants deliberately: `Space` is a `Copy` key in the
    /// occupancy maps and is serialized as a JSON map key. A payload-bearing
    /// `String` variant would break both contracts. The card ID, owner, access
    /// and payment live in the card definition/registry instead.
    pub fn card_action_space_id(self) -> Option<&'static str> {
        match self {
            Self::Chapel => Some("A039"),
            Self::ForestInn => Some("B042"),
            Self::Archway => Some("D051"),
            Self::AlchemistsLab => Some("E081"),
            Self::ForestOwner => Some("C162"),
            Self::Collector => Some("C104"),
            Self::TreeInspector => Some("D116"),
            Self::ElderBaker => Some("E161"),
            _ => None,
        }
    }

    /// Whether this is one of the shared card-hosted space identifiers.
    /// Legacy registry-only spaces (such as A162) are intentionally not
    /// included; their existing action protocol remains unchanged.
    pub fn is_card_action_space(self) -> bool {
        self.card_action_space_id().is_some()
    }

    /// Whether this is a card-provided virtual action space that must stay
    /// out of every shared/occupancy bookkeeping and gate: the three shared
    /// card-hosted spaces (Chapel / Forest Inn / Archway) plus the owner-only
    /// personal spaces (D023 Pioneering Spirit, PR #3215). A personal space
    /// another player uses alone is never a legal share target (A025 乳母車
    /// reads "the first non-accumulating space another player uses alone"
    /// through ordinary board spaces only), and B151's "every space except
    /// the Meeting Place" must not reopen it either.
    /// `is_card_action_space()` stays the typed `Detail::UseCardActionSpace`
    /// protocol check; recording and sharing gates consult this predicate
    /// instead (docs/vocab-design/virtual-action-spaces.md §8.2-4).
    pub fn is_virtual_action_space(self) -> bool {
        self.is_card_action_space() || self == Self::PioneeringSpirit
    }

    /// Resolve the typed identifier for a declarative card-space effect.
    pub fn from_card_action_space_id(card_id: &str) -> Option<Self> {
        match card_id {
            "A039" => Some(Self::Chapel),
            "B042" => Some(Self::ForestInn),
            "D051" => Some(Self::Archway),
            "E081" => Some(Self::AlchemistsLab),
            "C162" => Some(Self::ForestOwner),
            "C104" => Some(Self::Collector),
            "D116" => Some(Self::TreeInspector),
            "E161" => Some(Self::ElderBaker),
            _ => None,
        }
    }

    pub fn accumulation_for(self, players: usize) -> Option<(Good, u32)> {
        match self {
            Self::Hollow if players == 4 => Some((Good::Clay, 2)),
            _ => self.accumulation(),
        }
    }
    pub fn accumulation(self) -> Option<(Good, u32)> {
        match self {
            Self::Forest => Some((Good::Wood, 3)),
            Self::ClayPit => Some((Good::Clay, 1)),
            Self::ReedBank => Some((Good::Reed, 1)),
            Self::Fishing | Self::MeetingPlace => Some((Good::Food, 1)),
            Self::SheepMarket | Self::PigMarket | Self::CattleMarket => None,
            Self::WesternQuarry | Self::EasternQuarry => Some((Good::Stone, 1)),
            Self::Copse => Some((Good::Wood, 1)),
            Self::Grove => Some((Good::Wood, 2)),
            Self::Hollow => Some((Good::Clay, 1)),
            Self::TravelingPlayers => Some((Good::Food, 1)),
            _ => None,
        }
    }

    /// True if `self` is an accumulation space (either good accumulation or
    /// animal accumulation) under the given player count and card-set mode.
    /// In card-enabled Revised Edition, `MeetingPlace` does not accumulate food.
    pub fn is_accumulation_space(self, players: usize, cards_enabled: bool) -> bool {
        if matches!(
            self,
            Self::SheepMarket | Self::PigMarket | Self::CattleMarket
        ) {
            return true;
        }
        if self == Self::MeetingPlace && cards_enabled {
            return false;
        }
        self.accumulation_for(players).is_some()
    }
}

/// Action board layout: orthogonal adjacency for C117 補助作業員 (Legworker).
/// The board is arranged in rows. Base spaces (2p):
/// Row 0: Forest, ClayPit, ReedBank
/// Row 1: Fishing, DayLaborer, GrainSeeds
/// Row 2: Farmland, FarmExpansion, MeetingPlace
/// 3p adds: Grove (row 0, col 3), Hollow (row 1, col 3), ResourceMarket (row 2, col 3)
/// 4p adds: Copse (row 0, col 4), Grove (row 0, col 3), Hollow (row 1, col 3), ResourceMarket (row 2, col 3), TravelingPlayers (row 3, col 0-1 span)
/// Additional spaces (when enabled): Copse, ResourceMarket, AnimalMarket, ModestFamilyGrowth
///
/// Returns orthogonal neighbors (up/down/left/right) for the given space at the given player count.
pub fn action_board_orthogonal_neighbors(
    space: Space,
    players: usize,
    additional_enabled: bool,
) -> Vec<Space> {
    use Space::*;
    let mut spaces = Space::regular_for(players);
    if additional_enabled {
        spaces.extend(Space::extra_for(players));
    }
    // Add Lessons/ExtraLessons which are always available with cards
    spaces.push(Lessons);
    if players >= 3 {
        spaces.push(ExtraLessons);
    }

    // Build a grid mapping. We'll use a fixed layout based on the standard Agricola board.
    // Layout coordinates (row, col):
    let layout: Vec<(Space, (usize, usize))> = vec![
        (Forest, (0, 0)),
        (ClayPit, (0, 1)),
        (ReedBank, (0, 2)),
        (Fishing, (1, 0)),
        (DayLaborer, (1, 1)),
        (GrainSeeds, (1, 2)),
        (Farmland, (2, 0)),
        (FarmExpansion, (2, 1)),
        (MeetingPlace, (2, 2)),
        (Grove, (0, 3)),
        (Hollow, (1, 3)),
        (ResourceMarket, (2, 3)),
        (Copse, (0, 4)),
        (TravelingPlayers, (3, 0)), // spans 2 cols but we'll treat as (3,0)
        (AnimalMarket, (3, 1)),
        (ModestFamilyGrowth, (3, 2)),
        (Lessons, (4, 0)),
        (ExtraLessons, (4, 1)),
    ];

    // Build coord -> space map
    let mut coord_to_space: std::collections::BTreeMap<(usize, usize), Space> =
        std::collections::BTreeMap::new();
    for (s, coord) in &layout {
        if spaces.contains(s) {
            coord_to_space.insert(*coord, *s);
        }
    }

    // Find the coordinate of the given space
    let Some(&(r, c)) = layout
        .iter()
        .find_map(|(s, coord)| if *s == space { Some(coord) } else { None })
    else {
        return Vec::new();
    };

    // Check orthogonal neighbors
    let mut neighbors = Vec::new();
    for (dr, dc) in [(-1isize, 0), (1, 0), (0, -1isize), (0, 1)] {
        let nr = r as isize + dr;
        let nc = c as isize + dc;
        if nr >= 0 && nc >= 0 {
            if let Some(&neighbor_space) = coord_to_space.get(&(nr as usize, nc as usize)) {
                neighbors.push(neighbor_space);
            }
        }
    }
    neighbors
}

pub(super) fn fence_reserves_match(saved: &[Player], replayed: &[Player]) -> bool {
    saved.len() == replayed.len()
        && saved
            .iter()
            .zip(replayed)
            .all(|(left, right)| left.fences_paid == right.fences_paid)
}
