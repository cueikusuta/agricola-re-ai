#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostActionKind {
    MinorImprovement,
    MajorImprovement,
    OccupationCost,
    RoomBuilding,
    StableBuilding,
    FenceBuilding,
    Renovation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostContext<'a> {
    pub action: CostActionKind,
    pub space: Option<Space>,
    pub round: u8,
    pub house_material: Option<House>,
    pub target_improvement: Option<Improvement>,
    pub target_card_id: Option<&'a str>,
    pub local_modifiers: &'a [CostModifier],
}