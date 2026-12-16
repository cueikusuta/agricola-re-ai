//! A paid plow belongs to the human who played the improvement. The offer
//! only holds the work and the legal cells; adopting a working copy is always
//! the last step, after the player chooses a cell or explicitly declines.
use super::*;
use crate::field_sow_special_ops::SEED_ALMANAC_PAYMENT;
use crate::pending::PendingDecision;

#[derive(Clone)]
pub(super) struct PaidPlowOffer {
    work: Option<Box<HarvestWork>>,
    cells: Vec<usize>,
    pub(super) id: Option<u64>,
}

pub(super) fn plow_sites(pending: &PendingDecision) -> Option<&[usize]> {
    match &pending.kind {
        PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            once_per_game: false,
            cost: Some(SEED_ALMANAC_PAYMENT),
            ..
        } if source_card == "E018" && !valid_sites.is_empty() => Some(valid_sites),
        _ => None,
    }
}

impl PaidPlowOffer {
    pub(super) fn from_pending(
        pending: &PendingDecision,
        work: Option<HarvestWork>,
    ) -> Option<Self> {
        if pending.player != 0 {
            return None;
        }
        Some(Self {
            cells: plow_sites(pending)?.to_vec(),
            work: work.map(Box::new),
            id: None,
        })
    }

    pub(super) fn view(&self) -> Option<Value> {
        self.id.map(|id| {
            json!({
                "type":"paid_plow", "decision_id": id, "player":0, "source_card":"E018",
                "valid_sites":self.cells, "food_cost":SEED_ALMANAC_PAYMENT.1,
            })
        })
    }
}

impl Session {
    pub(super) fn cancel_plow_id(&self) -> Option<u64> {
        match self.pending.as_ref()? {
            PendingHarvest::Furrows { decision_id, .. } if self.owns_almanac() => {
                Some(*decision_id)
            }
            PendingHarvest::PaidPlow(offer) if offer.work.is_some() => offer.id,
            PendingHarvest::Feeding(HarvestWork::PaidPlow { id, .. })
            | PendingHarvest::Breeding(HarvestWork::PaidPlow { id, .. }, _) => Some(*id),
            _ => None,
        }
    }
}

impl HarvestWork {
    /// Replay the exact choices preceding the harvest. In particular, the
    /// pass-left from D002/D003 happens before checking the paid offer.
    pub(super) fn answer_cards(
        &self,
        game: &mut Game,
        step: Transition,
    ) -> Result<Transition, String> {
        match self {
            Self::Ordinary(_) => Ok(step),
            Self::Construction {
                decision_id,
                choice,
                ..
            } => resolve_web_construction(game, *decision_id, (**choice).clone()),
            Self::Furrows { planting, .. } => {
                if !matches!(&step, Transition::Paused(p) if crate::on_play_real_actions::is_furrows_pending(game,p,0))
                {
                    return Err("あぜの溝の選択を再現できません。".into());
                }
                game.resolve_pending_and_resume(PendingResolution::FurrowsSow {
                    planting: planting.clone(),
                })
            }
            Self::PaidPlow {
                prior, position, ..
            } => {
                let step = prior.answer_cards(game, step)?;
                if !matches!(&step, Transition::Paused(p) if p.player==0 && plow_sites(p).is_some())
                {
                    return Err("種子図鑑の選択を再現できません。".into());
                }
                game.resolve_pending_and_resume(PendingResolution::PlowFields {
                    site_indices: position.as_slice().to_vec(),
                })
            }
        }
    }
}

impl Session {
    pub(super) fn owns_almanac(&self) -> bool {
        self.game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "E018")
            && self.game.card_set.definition("E018").is_some_and(|card| {
                card.effects.iter().any(|eff| {
                    matches!(
                        eff,
                        crate::cards::CardEffect::PlowField {
                            trigger: crate::cards::PlowFieldTrigger::AfterMinorFromHand,
                            ..
                        }
                    )
                })
            })
    }

    /// A preceding human choice must be applied on a disposable position,
    /// not by the one-shot method that defaults later optional payments.
    pub(super) fn after_card_answer(&mut self, work: HarvestWork) -> Result<(), String> {
        let harvest = self.game.will_harvest_after_work();
        if !harvest || self.owns_almanac() {
            let mut trial = self.game.clone();
            let first = trial.apply_with_decisions(work.action().clone())?;
            let step = work.answer_cards(&mut trial, first)?;
            if let Transition::Paused(p) = &step {
                if let Some(offer) = PaidPlowOffer::from_pending(p, Some(work.clone())) {
                    self.pending = Some(PendingHarvest::PaidPlow(offer));
                    self.bind_stage_id();
                    return Ok(());
                }
            }
            if !harvest {
                finish_web_followups(&mut trial, step)?;
                let mut next = self.clone();
                next.game = trial;
                next.pending = None;
                next.advance_cpu()?;
                *self = next;
                return Ok(());
            }
        }
        self.queue_harvest(work)?;
        self.bind_stage_id();
        Ok(())
    }

    pub(super) fn resolve_paid_plow(&mut self, input: &Value) -> Result<(), String> {
        let err = "現在の種子図鑑の選択を指定してください。";
        let id = input
            .get("decision_id")
            .and_then(Value::as_u64)
            .ok_or(err)?;
        if input.get("paid_plow").and_then(Value::as_bool) != Some(true)
            || input.as_object().is_none_or(|o| o.len() != 3)
            || self.game.public.finished
        {
            return Err(err.into());
        }
        if input.get("cancel").and_then(Value::as_bool) == Some(true)
            && self.cancel_plow_id() == Some(id)
            && self.game.public.active_player == 0
        {
            self.pending = None;
            return Ok(());
        }
        let Some(PendingHarvest::PaidPlow(offer)) = &self.pending else {
            return Err(err.into());
        };
        if offer.id != Some(id) || (offer.work.is_some() && self.game.public.active_player != 0) {
            return Err(err.into());
        }
        // The UI addresses a farm cell. PlowFields instead addresses the
        // position in the server's valid-sites list, never a raw farm index.
        let position = match input.get("cell").ok_or(err)? {
            Value::Null => None,
            n => {
                let cell = n
                    .as_u64()
                    .and_then(|c| usize::try_from(c).ok())
                    .ok_or(err)?;
                Some(
                    offer
                        .cells
                        .iter()
                        .position(|c| *c == cell)
                        .ok_or("この場所には畑を作れません。")?,
                )
            }
        };
        if let Some(prior) = &offer.work {
            return self.after_card_answer(HarvestWork::PaidPlow {
                prior: prior.clone(),
                position,
                id,
            });
        }
        // A loaded real pending (including a reserved minor already played)
        // cannot cancel its committed parent. The player still owns the choice.
        let mut next = self.clone();
        if !next
            .game
            .pending()
            .is_some_and(|p| p.player == 0 && plow_sites(p) == Some(offer.cells.as_slice()))
        {
            return Err(err.into());
        }
        next.game
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: position.as_slice().to_vec(),
            })?;
        next.pending = None;
        next.advance_cpu()?;
        *self = next;
        Ok(())
    }
}
