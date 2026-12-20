//! Two owner choices when Cottar triggers before Shelter's own effect.
use super::{check_construction_id, web_shelter_decision, web_shelter_resolution};
use crate::engine::Action;
use crate::harvest::FeedingPlan;
use crate::model::{Game, PublicState};
use crate::on_play_real_actions::{shelter_pending_sites, shelter_preceding_cottar};
use crate::pending::{GainOption, PendingDecision, PendingKind, PendingResolution, Transition};
use serde_json::{json, Value};

fn cottar_options<'a>(game: &Game, pending: &'a PendingDecision) -> Option<&'a [GainOption]> {
    if pending.player != 0 || !shelter_preceding_cottar(game, pending) {
        return None;
    }
    match &pending.kind {
        PendingKind::ChooseGain { options, .. } => Some(options),
        _ => None,
    }
}

pub(super) fn cottar_decision(
    game: &Game,
    pending: &PendingDecision,
    id: u64,
    cancellable: bool,
) -> Option<Value> {
    let options = cottar_options(game, pending)?;
    Some(json!({
        "type": "shelter_cottar", "player": pending.player, "source_card": "E122",
        "decision_id": id, "options": options, "cancellable": cancellable,
    }))
}

pub(super) fn cottar_resolution(
    game: &Game,
    pending: &PendingDecision,
    input: &Value,
    id: u64,
) -> Result<PendingResolution, String> {
    check_construction_id(input, id)?;
    if !input.as_object().is_some_and(|fields| fields.len() == 2) {
        return Err("現在の小作農の選択ではありません。".into());
    }
    let index = input["gain_index"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok());
    let chosen = cottar_options(game, pending)
        .and_then(|options| index.and_then(|i| options.get(i)))
        .ok_or("提示された小作農の資材を選んでください。")?
        .clone();
    Ok(PendingResolution::ChooseGain { chosen })
}

#[derive(Clone)]
pub(super) struct ShelterWork {
    pub(super) action: Action,
    answers: Vec<(u64, PendingResolution)>,
}

impl ShelterWork {
    fn validate_answer(game: &Game, id: u64, choice: &PendingResolution) -> Result<(), String> {
        let pending = game
            .pending()
            .filter(|p| p.id == id && p.player == 0)
            .ok_or("雨除けと小作農の選択を再現できません。")?;
        let valid = match choice {
            PendingResolution::ChooseGain { chosen } => {
                cottar_options(game, pending).is_some_and(|options| options.contains(chosen))
            }
            PendingResolution::BuildStable { .. } => shelter_pending_sites(game, pending).is_some(),
            _ => false,
        };
        if !valid {
            return Err("雨除けと小作農の選択を再現できません。".into());
        }
        Ok(())
    }

    pub(super) fn preview(
        &self,
        game: &Game,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState, String> {
        let mut projected = game.search_clone();
        let mut transition = projected.apply_with_decisions(self.action.clone())?;
        for (id, answer) in &self.answers {
            Self::validate_answer(&projected, *id, answer)?;
            transition = projected.preview_resume_shelter(answer.clone())?;
        }
        if !matches!(transition, Transition::Completed) {
            return Err("先に雨除けと小作農の選択を確定してください。".into());
        }
        projected.project_harvest_after_final_work(feeding)
    }

    pub(super) fn replay(
        &self,
        game: &mut Game,
        mut transition: Transition,
    ) -> Result<Transition, String> {
        for (id, answer) in &self.answers {
            Self::validate_answer(game, *id, answer)?;
            transition = game.resolve_pending_and_resume(answer.clone())?;
        }
        Ok(transition)
    }
}

#[derive(Clone)]
pub(super) struct ShelterSequence {
    game: Box<Game>,
    work: ShelterWork,
    pub(super) id: Option<u64>,
}

pub(super) enum SequenceAnswer {
    Cancelled,
    Awaiting(ShelterSequence),
    Ready(ShelterWork),
}

impl ShelterSequence {
    pub(super) fn new(action: Action, projected: Game) -> Self {
        Self {
            game: Box::new(projected),
            work: ShelterWork {
                action,
                answers: Vec::new(),
            },
            id: None,
        }
    }

    pub(super) fn decision(&self) -> Option<Value> {
        let id = self.id?;
        let pending = self.game.pending().filter(|p| p.player == 0)?;
        cottar_decision(&self.game, pending, id, true).or_else(|| {
            shelter_pending_sites(&self.game, pending)
                .map(|sites| web_shelter_decision(id, sites, true))
        })
    }

    pub(super) fn answer(&self, input: &Value) -> Result<SequenceAnswer, String> {
        let id = self.id.ok_or("現在のカード選択ではありません。")?;
        check_construction_id(input, id)?;
        if input["cancel"] == true && input.as_object().is_some_and(|fields| fields.len() == 2) {
            return Ok(SequenceAnswer::Cancelled);
        }
        let pending = self
            .game
            .pending()
            .filter(|p| p.player == 0)
            .ok_or("現在のカード選択ではありません。")?;
        let choice = if let Some(sites) = shelter_pending_sites(&self.game, pending) {
            web_shelter_resolution(input, id, sites)?
        } else {
            cottar_resolution(&self.game, pending, input, id)?
        };
        let engine_id = pending.id;
        let mut next = self.clone();
        let transition = next.game.preview_resume_shelter(choice.clone())?;
        next.work.answers.push((engine_id, choice));
        match transition {
            Transition::Completed => Ok(SequenceAnswer::Ready(next.work)),
            Transition::Paused(pending)
                if pending.player == 0
                    && shelter_pending_sites(&next.game, &pending).is_some() =>
            {
                next.id = None;
                Ok(SequenceAnswer::Awaiting(next))
            }
            Transition::Paused(_) => Err("未対応の追加選択です。この手を取り消せます。".into()),
        }
    }
}
