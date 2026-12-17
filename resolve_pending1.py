with open('src/pending.rs', 'r') as f:
    content = f.read()

# Conflict 1: PendingKind enum - keep both
old1 = '''<<<<<<< HEAD
    /// Card-triggered additional worker placement (e.g., B094 Stock Protector,
    /// C042 Ravenous Hunger, D151 Spin Doctor, A094 Sleepy Farmhand).
    /// `offered_spaces` freezes the legal candidate spaces when the decision
    /// is created; resolution re-checks availability/occupancy against current
    /// board state. Appended at the enum tail for save compatibility.
    PlaceAdditionalWorker {
        source_card: String,
        player: usize,
        offered_spaces: Vec<crate::model::Space>,
        allow_occupied: bool,
        execute_space_action: bool,
        consume_quota: bool,
=======
    /// D066: before baking, choose whether to make one printed exchange.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    BeforeBakeBreadOptionalExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// C061: after baking, choose whether to make one printed exchange.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    AfterBakeBreadOptionalExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// Harvest-phase optional decision window (Issue #871, e.g. D129 Lumber
    /// Virtuoso): optionally discard resources down to `keep_max` and/or take
    /// an exclusive follow-up action at normal cost.
    HarvestDecisionWindow(Box<crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload>),
    /// D003: legal choices for one optional planting.
    FurrowsSow {
        options: Vec<crate::engine::Plant>,
    },
    /// A wood-for-reed option is affordable. Never spend wood as a default.
    RenovationPayment {
        source_card: String,
        cost: crate::cards::RenovateCost,
        target_house: Option<crate::model::House>,
        ordinary: bool,
    },
    /// Confirm feeding plans for the actual post-exchange board.
    HarvestFeedingPlans,
    /// Confirm birth destinations for the actual post-feeding board.
    HarvestBreedingPlans,
    /// D095: the purchase is required when an option exists.
    SiteManagerPurchase {
        options: Vec<SiteManagerOption>,
    },
    FinalHarvestBonus {
        card_id: String,
        maximum: u32,
    },
    /// A095 釣り師 (Angler): the granted "Major or Minor Improvement" action.
    /// Unlike [`PendingKind::ImprovementAction`] (A023), which can only offer
    /// market majors, this decision offers BOTH kinds in one list: majors
    /// standing in the improvement market and minor improvements sitting in
    /// the owner's hand (minors are `CardDefinition`s, not market entries).
    /// `None` (an explicit decline) is a legal answer only when
    /// `declinable` is set — the spec's `optional: false` action is
    /// mandatory, but an action with no legal candidate must still resolve
    /// without pausing (A023 precedent). Appended at the enum tail so
    /// pre-A095 saves keep loading.
    MajorOrMinorImprovementAction {
        /// Source card ID (always `"A095"`).
        source_card: String,
        /// Majors from the market and minors from the owner's hand, in offer
        /// order. The chosen position addresses this list; the entry itself
        /// names its improvement by stable ID / hand card ID, so a stale
        /// decision can never play a different improvement.
        options: Vec<MajorOrMinorOption>,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
        /// Whether an empty answer (decline) is accepted.
        declinable: bool,
>>>>>>> origin/main'''

new1 = '''    /// Card-triggered additional worker placement (e.g., B094 Stock Protector,
    /// C042 Ravenous Hunger, D151 Spin Doctor, A094 Sleepy Farmhand).
    /// `offered_spaces` freezes the legal candidate spaces when the decision
    /// is created; resolution re-checks availability/occupancy against current
    /// board state. Appended at the enum tail for save compatibility.
    PlaceAdditionalWorker {
        source_card: String,
        player: usize,
        offered_spaces: Vec<crate::model::Space>,
        allow_occupied: bool,
        execute_space_action: bool,
        consume_quota: bool,
    },
    /// D066: before baking, choose whether to make one printed exchange.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    BeforeBakeBreadOptionalExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// C061: after baking, choose whether to make one printed exchange.
    /// Appended at the enum tail so existing saves keep their variant bytes.
    AfterBakeBreadOptionalExchange {
        source_card: String,
        give: Good,
        give_amount: u32,
        receive: Good,
        receive_amount: u32,
        bonus_points: i32,
    },
    /// Harvest-phase optional decision window (Issue #871, e.g. D129 Lumber
    /// Virtuoso): optionally discard resources down to `keep_max` and/or take
    /// an exclusive follow-up action at normal cost.
    HarvestDecisionWindow(Box<crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload>),
    /// D003: legal choices for one optional planting.
    FurrowsSow {
        options: Vec<crate::engine::Plant>,
    },
    /// A wood-for-reed option is affordable. Never spend wood as a default.
    RenovationPayment {
        source_card: String,
        cost: crate::cards::RenovateCost,
        target_house: Option<crate::model::House>,
        ordinary: bool,
    },
    /// Confirm feeding plans for the actual post-exchange board.
    HarvestFeedingPlans,
    /// Confirm birth destinations for the actual post-feeding board.
    HarvestBreedingPlans,
    /// D095: the purchase is required when an option exists.
    SiteManagerPurchase {
        options: Vec<SiteManagerOption>,
    },
    FinalHarvestBonus {
        card_id: String,
        maximum: u32,
    },
    /// A095 釣り師 (Angler): the granted "Major or Minor Improvement" action.
    /// Unlike [`PendingKind::ImprovementAction`] (A023), which can only offer
    /// market majors, this decision offers BOTH kinds in one list: majors
    /// standing in the improvement market and minor improvements sitting in
    /// the owner's hand (minors are `CardDefinition`s, not market entries).
    /// `None` (an explicit decline) is a legal answer only when
    /// `declinable` is set — the spec's `optional: false` action is
    /// mandatory, but an action with no legal candidate must still resolve
    /// without pausing (A023 precedent). Appended at the enum tail so
    /// pre-A095 saves keep loading.
    MajorOrMinorImprovementAction {
        /// Source card ID (always `"A095"`).
        source_card: String,
        /// Majors from the market and minors from the owner's hand, in offer
        /// order. The chosen position addresses this list; the entry itself
        /// names its improvement by stable ID / hand card ID, so a stale
        /// decision can never play a different improvement.
        options: Vec<MajorOrMinorOption>,
        /// The space that triggered this effect.
        trigger_space: crate::model::Space,
        /// Whether an empty answer (decline) is accepted.
        declinable: bool,'''

if old1 in content:
    content = content.replace(old1, new1)
    print('Conflict 1 resolved')
else:
    print('Conflict 1 NOT FOUND')

with open('src/pending.rs', 'w') as f:
    f.write(content)

print('Done conflict 1')