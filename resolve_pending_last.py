with open('src/pending.rs', 'r') as f:
    content = f.read()

# Last conflict: PendingResolution enum - keep both PlaceAdditionalWorker and MAIN's variants
old = '''<<<<<<< HEAD
    /// Card-triggered additional worker placement: `Some(action)` places a
    /// worker on `action.space` with `action.detail`; `None` declines.
    PlaceAdditionalWorker {
        action: Option<Action>,
    },
=======
    BeforeBakeBreadOptionalExchange {
        confirmed: bool,
    },
    AfterBakeBreadOptionalExchange {
        confirmed: bool,
    },
    /// Resolution for `PendingKind::HarvestDecisionWindow` (Issue #871).
    HarvestDecisionWindow {
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chosen_follow_up: Option<crate::harvest_window_and_adjacency::HarvestFollowUpAction>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sites: Vec<usize>,
    },
    /// Choose one offered planting or decline Furrows without spending seed.
    FurrowsSow {
        planting: Option<crate::engine::Plant>,
    },
    BuildRoomsWithWood {
        sites: Vec<usize>,
        wood_sites: Vec<usize>,
    },
    RenovateWithWood,
    /// Resolve a field bonus offer and explicitly request fresh harvest inputs.
    /// The old HarvestDecisionWindow response keeps the previously fixed plans.
    HarvestBonusAndRefreshPlans {
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    },
    HarvestFeedingPlans {
        plans: Vec<crate::harvest::FeedingPlan>,
    },
    HarvestBreedingPlans {
        plans: Vec<crate::breeding::BreedingPlan>,
    },
    SiteManagerPurchase {
        option_index: usize,
        baking: Vec<crate::engine::BakeAllocation>,
    },
    FinalHarvestBonus {
        count: u32,
    },
}

}

/// Optional single-field offers this Web editor can present. The formal engine
/// still validates the selected farm cell and payment at resolution time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OwnerPlowSource {
    SeedAlmanac,
    MolePlow,
    ReclamationPlow,
}

impl OwnerPlowSource {
    pub(crate) fn offer(pending: &PendingDecision) -> Option<(Self, &[usize])> {
        let PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            once_per_game,
            trigger_space,
            cost,
        } = &pending.kind
        else {
            return None;
        };
        if valid_sites.is_empty() {
            return None;
        }
        let source = match (source_card.as_str(), cost, trigger_space, once_per_game) {
            ("E018", Some(crate::field_sow_special_ops::SEED_ALMANAC_PAYMENT), _, false) => {
                Self::SeedAlmanac
            }
            ("C020", None, Space::Farmland | Space::Cultivation, false) => Self::MolePlow,
            ("A017", None, Space::SheepMarket | Space::PigMarket | Space::CattleMarket, true) => {
                Self::ReclamationPlow
            }
            _ => return None,
        };
        Some((source, valid_sites))
    }
}

impl PendingDecision {
    /// A B109 occupation hook produces its offer while executing the action,
    /// before the engine has a completed action and state hash to stamp it.
    pub(crate) fn is_b109_occupation_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "B109"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("after_worker_optional")
                    && payload.get("action").and_then(serde_json::Value::as_str)
                        == Some("optional_food_per_occupation")
        )
    }

    /// The batch policy may decline C142's voluntary bundle. Check both the
    /// source and the dispatch context; an unrelated custom choice still has
    /// no default. Interactive callers continue to receive the decision.
    pub(crate) fn b166_purchase(&self) -> Option[(u32, Vec<crate::engine::AnimalPlan>)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card != "B166" || payload.get("type")?.as_str()? != "b166_cattle_purchase" {
            return None;
        }
        let cost = u32::try_from(payload.get("cost")?.as_u64()?).ok()?;
        let options = serde_json::from_value(payload.get("options")?.clone()).ok()?;
        Some((cost, options))
    }

    pub(crate) fn is_stock_protector_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B094" && payload["type"] == "b094_followup")
    }

    pub(crate) fn headless_default_resolution(&self) -> Option<PendingResolution> {
        if self.is_stock_protector_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }

        if self.b166_purchase().is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"option":null}),
            });
        }

        if crate::round_boundary::acquirer_offer(self).is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "choice": "decline" }),
            });
        }
        if self.is_b109_occupation_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        if matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "C142")
            && self.context.get("type").and_then(serde_json::Value::as_str)
                == Some("after_worker_optional_bundle_gain")
        {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        self.kind.default_resolution()
    }

    pub(crate) fn is_b060_fishing_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B060"
                && payload.get("type").and_then(serde_json::Value::as_str) == Some("after_worker_optional")
                && payload.get("action").and_then(serde_json::Value::as_str) == Some("pay_to_schedule_food")
                && payload.get("space").and_then(serde_json::Value::as_str) == Some("fishing"))
    }

    pub(crate) fn is_a149_room_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::BuildRooms {
                source_card,
                trigger_space: Space::TravelingPlayers,
                ..
            } if source_card == "A149"
        )
    }

    /// A committed grant belongs to the actor of its real work continuation.
    pub(crate) fn is_a149_room_grant(&self) -> bool {
        self.is_a149_room_offer()
            && matches!(
                &self.continuation,
                Continuation::PostWork { player, completion, .. }
                    if *player == self.player
                        && completion.action.space == Space::TravelingPlayers
            )
    }
>>>>>>> origin/main'''

new = '''    /// Card-triggered additional worker placement: `Some(action)` places a
    /// worker on `action.space` with `action.detail`; `None` declines.
    PlaceAdditionalWorker {
        action: Option<Action>,
    },
    BeforeBakeBreadOptionalExchange {
        confirmed: bool,
    },
    AfterBakeBreadOptionalExchange {
        confirmed: bool,
    },
    /// Resolution for `PendingKind::HarvestDecisionWindow` (Issue #871).
    HarvestDecisionWindow {
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        chosen_follow_up: Option<crate::harvest_window_and_adjacency::HarvestFollowUpAction>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sites: Vec<usize>,
    },
    /// Choose one offered planting or decline Furrows without spending seed.
    FurrowsSow {
        planting: Option<crate::engine::Plant>,
    },
    BuildRoomsWithWood {
        sites: Vec<usize>,
        wood_sites: Vec<usize>,
    },
    RenovateWithWood,
    /// Resolve a field bonus offer and explicitly request fresh harvest inputs.
    /// The old HarvestDecisionWindow response keeps the previously fixed plans.
    HarvestBonusAndRefreshPlans {
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    },
    HarvestFeedingPlans {
        plans: Vec<crate::harvest::FeedingPlan>,
    },
    HarvestBreedingPlans {
        plans: Vec<crate::breeding::BreedingPlan>,
    },
    SiteManagerPurchase {
        option_index: usize,
        baking: Vec<crate::engine::BakeAllocation>,
    },
    FinalHarvestBonus {
        count: u32,
    },
}

}

/// Optional single-field offers this Web editor can present. The formal engine
/// still validates the selected farm cell and payment at resolution time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OwnerPlowSource {
    SeedAlmanac,
    MolePlow,
    ReclamationPlow,
}

impl OwnerPlowSource {
    pub(crate) fn offer(pending: &PendingDecision) -> Option[(Self, &[usize])> {
        let PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            once_per_game,
            trigger_space,
            cost,
        } = &pending.kind
        else {
            return None;
        };
        if valid_sites.is_empty() {
            return None;
        }
        let source = match (source_card.as_str(), cost, trigger_space, once_per_game) {
            ("E018", Some(crate::field_sow_special_ops::SEED_ALMANAC_PAYMENT), _, false) => {
                Self::SeedAlmanac
            }
            ("C020", None, Space::Farmland | Space::Cultivation, false) => Self::MolePlow,
            ("A017", None, Space::SheepMarket | Space::PigMarket | Space::CattleMarket, true) => {
                Self::ReclamationPlow
            }
            _ => return None,
        };
        Some((source, valid_sites))
    }
}

impl PendingDecision {
    /// A B109 occupation hook produces its offer while executing the action,
    /// before the engine has a completed action and state hash to stamp it.
    pub(crate) fn is_b109_occupation_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::Custom { source_card, payload }
                if source_card == "B109"
                    && payload.get("type").and_then(serde_json::Value::as_str)
                        == Some("after_worker_optional")
                    && payload.get("action").and_then(serde_json::Value::as_str)
                        == Some("optional_food_per_occupation")
        )
    }

    /// The batch policy may decline C142's voluntary bundle. Check both the
    /// source and the dispatch context; an unrelated custom choice still has
    /// no default. Interactive callers continue to receive the decision.
    pub(crate) fn b166_purchase(&self) -> Option[(u32, Vec<crate::engine::AnimalPlan>)> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &self.kind
        else {
            return None;
        };
        if source_card != "B166" || payload.get("type")?.as_str()? != "b166_cattle_purchase" {
            return None;
        }
        let cost = u32::try_from(payload.get("cost")?.as_u64()?).ok()?;
        let options = serde_json::from_value(payload.get("options")?.clone()).ok()?;
        Some((cost, options))
    }

    pub(crate) fn is_stock_protector_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B094" && payload["type"] == "b094_followup")
    }

    pub(crate) fn headless_default_resolution(&self) -> Option<PendingResolution> {
        if self.is_stock_protector_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            });
        }

        if self.b166_purchase().is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({"option":null}),
            });
        }

        if crate::round_boundary::acquirer_offer(self).is_some() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "choice": "decline" }),
            });
        }
        if self.is_b109_occupation_offer() {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        if matches!(&self.kind, PendingKind::Custom { source_card, .. } if source_card == "C142")
            && self.context.get("type").and_then(serde_json::Value::as_str)
                == Some("after_worker_optional_bundle_gain")
        {
            return Some(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            });
        }
        self.kind.default_resolution()
    }

    pub(crate) fn is_b060_fishing_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == "B060"
                && payload.get("type").and_then(serde_json::Value::as_str) == Some("after_worker_optional")
                && payload.get("action").and_then(serde_json::Value::as_str) == Some("pay_to_schedule_food")
                && payload.get("space").and_then(serde_json::Value::as_str) == Some("fishing"))
    }

    pub(crate) fn is_a149_room_offer(&self) -> bool {
        matches!(
            &self.kind,
            PendingKind::BuildRooms {
                source_card,
                trigger_space: Space::TravelingPlayers,
                ..
            } if source_card == "A149"
        )
    }

    /// A committed grant belongs to the actor of its real work continuation.
    pub(crate) fn is_a149_room_grant(&self) -> bool {
        self.is_a149_room_offer()
            && matches!(
                &self.continuation,
                Continuation::PostWork { player, completion, .. }
                    if *player == self.player
                        && completion.action.space == Space::TravelingPlayers
            )
    }
'''

if old in content:
    content = content.replace(old, new)
    print('Last conflict resolved')
else:
    print('Pattern NOT FOUND')

with open('src/pending.rs', 'w') as f:
    f.write(content)

print('Done')