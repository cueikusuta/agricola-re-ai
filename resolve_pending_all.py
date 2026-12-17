with open('src/pending.rs', 'r') as f:
    content = f.read()

# Conflict 1: PendingResolution enum - keep both
old1 = '''<<<<<<< HEAD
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
    pub(crate) fn b166_purchase(&self) -> Option<(u32, Vec<crate::engine::AnimalPlan>)> {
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

    pub(crate) fn headless_default_resolution(&self) -> Option[PendingResolution] {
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

new1 = '''    /// Card-triggered additional worker placement: `Some(action)` places a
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
    pub(crate) fn b166_purchase(&self) -> Option<(u32, Vec<crate::engine::AnimalPlan>)> {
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

    pub(crate) fn headless_default_resolution(&self) -> Option[PendingResolution] {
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

if old1 in content:
    content = content.replace(old1, new1)
    print('Conflict 1 resolved')
else:
    print('Conflict 1 NOT FOUND')

# Conflict 2: default_resolution() - keep both
old2 = '''<<<<<<< HEAD
            // Additional worker placement defaults to declining (`None`) so
            // headless one-shot `apply` never breaks existing games or guesses
            // a space/detail choice.
            Self::PlaceAdditionalWorker { .. } => {
                Some(PendingResolution::PlaceAdditionalWorker { action: None })
=======
            Self::RenovationPayment { ordinary, .. } => Some(PendingResolution::Renovate {
                confirmed: *ordinary,
            }),
            // No player input: decline rather than choose a crop or field.
            Self::FurrowsSow { .. } => Some(PendingResolution::FurrowsSow { planting: None }),
            Self::FinalHarvestBonus { .. } => {
                Some(PendingResolution::FinalHarvestBonus { count: 0 })
            }
            Self::HarvestDecisionWindow(payload) if payload.offer.optional => {
                Some(PendingResolution::HarvestDecisionWindow {
                    choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice::Decline,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                })
            }
            // A095: the mandatory "Major or Minor Improvement" action grants
            // one improvement. The handler only ever offers candidates the
            // owner can actually pay for, so the ONE-SHOT headless path takes
            // the first candidate (the A023 precedent). A decline is not the
            // headless default: the printed action is not optional, so a
            // legal candidate must be taken. An empty list never reaches this
            // method (the handler resolves it without pausing).
            Self::MajorOrMinorImprovementAction { .. } => {
                Some(PendingResolution::MajorOrMinorImprovementAction { option: Some(0) })
>>>>>>> origin/main'''

new2 = '''            // Additional worker placement defaults to declining (`None`) so
            // headless one-shot `apply` never breaks existing games or guesses
            // a space/detail choice.
            Self::PlaceAdditionalWorker { .. } => {
                Some(PendingResolution::PlaceAdditionalWorker { action: None })
            }
            Self::RenovationPayment { ordinary, .. } => Some(PendingResolution::Renovate {
                confirmed: *ordinary,
            }),
            // No player input: decline rather than choose a crop or field.
            Self::FurrowsSow { .. } => Some(PendingResolution::FurrowsSow { planting: None }),
            Self::FinalHarvestBonus { .. } => {
                Some(PendingResolution::FinalHarvestBonus { count: 0 })
            }
            Self::HarvestDecisionWindow(payload) if payload.offer.optional => {
                Some(PendingResolution::HarvestDecisionWindow {
                    choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice::Decline,
                    chosen_follow_up: None,
                    sites: Vec::new(),
                })
            }
            // A095: the mandatory "Major or Minor Improvement" action grants
            // one improvement. The handler only ever offers candidates the
            // owner can actually pay for, so the ONE-SHOT headless path takes
            // the first candidate (the A023 precedent). A decline is not the
            // headless default: the printed action is not optional, so a
            // legal candidate must be taken. An empty list never reaches this
            // method (the handler resolves it without pausing).
            Self::MajorOrMinorImprovementAction { .. } => {
                Some(PendingResolution::MajorOrMinorImprovementAction { option: Some(0) })
            }'''

if old2 in content:
    content = content.replace(old2, new2)
    print('Conflict 2 resolved')
else:
    print('Conflict 2 NOT FOUND')

# Conflict 3: validate_resolution() - keep both
old3 = '''<<<<<<< HEAD
                PendingKind::PlaceAdditionalWorker { offered_spaces, .. },
                PendingResolution::PlaceAdditionalWorker { action },
            ) => match action {
                None => Ok(()),
                Some(act) if offered_spaces.contains(&act.space) => Ok(()),
                Some(_) => {
                    Err("chosen space was not offered by the additional worker decision".into())
                }
            },
=======
                PendingKind::FinalHarvestBonus { maximum, .. },
                PendingResolution::FinalHarvestBonus { count },
            ) if count <= maximum => Ok(()),
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestBonusAndRefreshPlans { .. },
            ) if payload.offer.follow_up
                == Some(
                    crate::harvest_window_and_adjacency::HarvestFollowUpAction::BonusPointExchange,
                ) =>
            {
                Ok(())
            }
            (PendingKind::HarvestFeedingPlans, PendingResolution::HarvestFeedingPlans { .. })
            | (PendingKind::HarvestBreedingPlans, PendingResolution::HarvestBreedingPlans { .. }) => {
                Ok(())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up,
                    sites,
                },
            ) => {
                let offer = &payload.offer;
                let follow_up_choices = &payload.follow_up_choices;
                let valid_room_sites = &payload.valid_room_sites;
                let valid_stable_sites = &payload.valid_stable_sites;
                use crate::harvest_window_and_adjacency::{
                    HarvestDecisionChoice, HarvestFollowUpAction,
                };
                if *choice == HarvestDecisionChoice::Decline {
                    if !offer.optional {
                        return Err(format!(
                            "harvest decision offer '{}' ({}) is mandatory and cannot be declined",
                            offer.offer_id, offer.card_id
                        ));
                    }
                    if chosen_follow_up.is_some() || !sites.is_empty() {
                        return Err(
                            "declined harvest decision cannot specify a follow-up or sites".into(),
                        );
                    }
                    return Ok(());
                }
                let effective_follow_up = if !follow_up_choices.is_empty() {
                    let Some(chosen) = chosen_follow_up.as_ref() else {
                        return Err(
                            "accepted harvest decision must choose one follow-up action".into()
                        );
                    };
                    if !follow_up_choices.contains(chosen) {
                        return Err("chosen harvest follow-up action was not offered".into());
                    }
                    Some(chosen)
                } else if let Some(chosen) = chosen_follow_up.as_ref() {
                    if offer.follow_up.as_ref() != Some(chosen) {
                        return Err("chosen harvest follow-up action does not match offer".into());
                    }
                    Some(chosen)
                } else {
                    offer.follow_up.as_ref()
                };
                let mut seen = Vec::with_capacity(sites.len());
                for &site in sites {
                    if seen.contains(&site) {
                        return Err("duplicate site in harvest decision follow-up".into());
                    }
                    seen.push(site);
                }
                match effective_follow_up {
                    None => {
                        if !sites.is_empty() {
                            return Err(
                                "harvest decision without follow-up action cannot specify sites"
                                    .into(),
                            );
                        }
                    }
                    Some(HarvestFollowUpAction::BuildStables) => {
                        if sites.is_empty() {
                            return Err(
                                "BuildStables follow-up requires at least one stable site".into()
                            );
                        }
                        for site in sites {
                            if !valid_stable_sites.contains(site) {
                                return Err(
                                    "chosen stable site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
                    }
                    Some(HarvestFollowUpAction::BuildRoom) => {
                        if sites.is_empty() {
                            return Err(
                                "BuildRoom follow-up requires at least one room site".into()
                            );
                        }
                        for site in sites {
                            if !valid_room_sites.contains(site) {
                                return Err(
                                    "chosen room site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
                    }
                    Some(HarvestFollowUpAction::BonusPointExchange) if !sites.is_empty() => {
                        return Err("a bonus-point exchange does not take farm sites".into());
                    }
                    Some(_) => {}
                }
                Ok(())
            }
            (
                PendingKind::BeforeBakeBreadOptionalExchange { .. },
                PendingResolution::BeforeBakeBreadOptionalExchange { .. },
            )
            | (
                PendingKind::AfterBakeBreadOptionalExchange { .. },
                PendingResolution::AfterBakeBreadOptionalExchange { .. },
            ) => Ok(()),
>>>>>>> origin/main'''

new3 = '''                PendingKind::PlaceAdditionalWorker { offered_spaces, .. },
                PendingResolution::PlaceAdditionalWorker { action },
            ) => match action {
                None => Ok(()),
                Some(act) if offered_spaces.contains(&act.space) => Ok(()),
                Some(_) => {
                    Err("chosen space was not offered by the additional worker decision".into())
                }
            },
            (
                PendingKind::FinalHarvestBonus { maximum, .. },
                PendingResolution::FinalHarvestBonus { count },
            ) if count <= maximum => Ok(()),
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestBonusAndRefreshPlans { .. },
            ) if payload.offer.follow_up
                == Some(
                    crate::harvest_window_and_adjacency::HarvestFollowUpAction::BonusPointExchange,
                ) =>
            {
                Ok(())
            }
            (PendingKind::HarvestFeedingPlans, PendingResolution::HarvestFeedingPlans { .. })
            | (PendingKind::HarvestBreedingPlans, PendingResolution::HarvestBreedingPlans { .. }) => {
                Ok(())
            }
            (
                PendingKind::HarvestDecisionWindow(payload),
                PendingResolution::HarvestDecisionWindow {
                    choice,
                    chosen_follow_up,
                    sites,
                },
            ) => {
                let offer = &payload.offer;
                let follow_up_choices = &payload.follow_up_choices;
                let valid_room_sites = &payload.valid_room_sites;
                let valid_stable_sites = &payload.valid_stable_sites;
                use crate::harvest_window_and_adjacency::{
                    HarvestDecisionChoice, HarvestFollowUpAction,
                };
                if *choice == HarvestDecisionChoice::Decline {
                    if !offer.optional {
                        return Err(format!(
                            "harvest decision offer '{}' ({}) is mandatory and cannot be declined",
                            offer.offer_id, offer.card_id
                        ));
                    }
                    if chosen_follow_up.is_some() || !sites.is_empty() {
                        return Err(
                            "declined harvest decision cannot specify a follow-up or sites".into(),
                        );
                    }
                    return Ok(());
                }
                let effective_follow_up = if !follow_up_choices.is_empty() {
                    let Some(chosen) = chosen_follow_up.as_ref() else {
                        return Err(
                            "accepted harvest decision must choose one follow-up action".into()
                        );
                    };
                    if !follow_up_choices.contains(chosen) {
                        return Err("chosen harvest follow-up action was not offered".into());
                    }
                    Some(chosen)
                } else if let Some(chosen) = chosen_follow_up.as_ref() {
                    if offer.follow_up.as_ref() != Some(chosen) {
                        return Err("chosen harvest follow-up action does not match offer".into());
                    }
                    Some(chosen)
                } else {
                    offer.follow_up.as_ref()
                };
                let mut seen = Vec::with_capacity(sites.len());
                for &site in sites {
                    if seen.contains(&site) {
                        return Err("duplicate site in harvest decision follow-up".into());
                    }
                    seen.push(site);
                }
                match effective_follow_up {
                    None => {
                        if !sites.is_empty() {
                            return Err(
                                "harvest decision without follow-up action cannot specify sites"
                                    .into(),
                            );
                        }
                    }
                    Some(HarvestFollowUpAction::BuildStables) => {
                        if sites.is_empty() {
                            return Err(
                                "BuildStables follow-up requires at least one stable site".into()
                            );
                        }
                        for site in sites {
                            if !valid_stable_sites.contains(site) {
                                return Err(
                                    "chosen stable site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
                    }
                    Some(HarvestFollowUpAction::BuildRoom) => {
                        if sites.is_empty() {
                            return Err(
                                "BuildRoom follow-up requires at least one room site".into()
                            );
                        }
                        for site in sites {
                            if !valid_room_sites.contains(site) {
                                return Err(
                                    "chosen room site was not offered by the harvest decision"
                                        .into(),
                                );
                            }
                        }
                    }
                    Some(HarvestFollowUpAction::BonusPointExchange) if !sites.is_empty() => {
                        return Err("a bonus-point exchange does not take farm sites".into());
                    }
                    Some(_) => {}
                }
                Ok(())
            }
            (
                PendingKind::BeforeBakeBreadOptionalExchange { .. },
                PendingResolution::BeforeBakeBreadOptionalExchange { .. },
            )
            | (
                PendingKind::AfterBakeBreadOptionalExchange { .. },
                PendingResolution::AfterBakeBreadOptionalExchange { .. },
            ) => Ok(()),'''

if old3 in content:
    content = content.replace(old3, new3)
    print('Conflict 3 resolved')
else:
    print('Conflict 3 NOT FOUND')

with open('src/pending.rs', 'w') as f:
    f.write(content)

print('Done all pending.rs conflicts')