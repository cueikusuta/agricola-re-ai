//! A108's optional return of wood belongs to the worker's owner, including
//! on the last worker before the manual feeding/breeding screens.
use super::{crop_reaction_view, finish_web_followups, HarvestWork, PendingHarvest, Session};
use crate::engine::Action;
use crate::harvest::FeedingPlan;
use crate::model::{Game, Good, PublicState, Space};
use crate::pending::{Continuation, PendingDecision, PendingKind, PendingResolution, Transition};
use serde_json::{json, Value};

#[derive(Clone)]
pub(super) struct MushroomWork {
    pub(super) action: Action,
    answers: Vec<PendingResolution>,
}

#[derive(Clone)]
pub(super) struct MushroomSequence {
    work: MushroomWork,
    game: Box<Game>,
    pub(super) id: Option<u64>,
}

enum Offer<'a> {
    Crop(Value),
    Exchange,
    PaidPlow(&'a [usize]),
    Order(&'a [(String, usize, String)]),
}

pub(super) fn owns_crop_reaction(game: &Game, space: Space) -> bool {
    game.public.players[0].played_cards.iter().any(|id| {
        matches!(
            (space, id.as_str()),
            (Space::ReedBank, "A142") | (Space::TravelingPlayers, "A160")
        )
    })
}

fn offer(pending: &PendingDecision, space: Space) -> Option<Offer<'_>> {
    if matches!(&pending.continuation, Continuation::PostWork { completion, .. }
        if completion.action.space == space && matches!(space, Space::ReedBank | Space::TravelingPlayers))
    {
        return crop_reaction_view(pending).map(Offer::Crop);
    }
    if !is_owner_wood_work(pending, space) {
        return None;
    }
    match &pending.kind {
        PendingKind::Custom {
            source_card,
            payload,
        } if source_card == "A108"
            && payload["type"] == "after_worker_optional"
            && payload["action"] == "optional_exchange" =>
        {
            Some(Offer::Exchange)
        }
        PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            cost: Some((Good::Food, 3)),
            ..
        } if source_card == "A091" && !valid_sites.is_empty() => Some(Offer::PaidPlow(valid_sites)),
        PendingKind::ChooseTriggerOrder { triggers, .. }
            if triggers.iter().any(|(source, _, _)| source == "A108") =>
        {
            Some(Offer::Order(triggers))
        }
        _ => None,
    }
}

fn is_owner_wood_work(pending: &PendingDecision, space: Space) -> bool {
    pending.player == 0
        && matches!(space, Space::Forest | Space::Copse | Space::Grove)
        && matches!(&pending.continuation, Continuation::PostWork { completion, .. }
            if completion.action.space == space)
}

/// Preserve the prior browser defaults for other effects only in the exact
/// wood action being staged for A108. A115's mandatory sow still takes place.
fn companion_default(pending: &PendingDecision, space: Space) -> Option<PendingResolution> {
    if space == Space::TravelingPlayers
        && pending.player != 0
        && pending.is_a149_room_grant()
        && matches!(&pending.continuation, Continuation::PostWork { completion, .. }
            if completion.action.space == space)
    {
        return pending.headless_default_resolution();
    }
    if !is_owner_wood_work(pending, space) {
        return None;
    }
    match &pending.kind {
        PendingKind::Custom {
            source_card,
            payload,
        } if matches!(
            (source_card.as_str(), payload["type"].as_str()),
            ("A056" | "B017", Some("after_worker_optional"))
                | ("A164", Some("after_worker_optional_animal_exchange"))
        ) =>
        {
            pending.kind.default_resolution()
        }
        PendingKind::SowOneField {
            source_card,
            trigger_space,
            options,
        } if source_card == "A115" && *trigger_space == space && !options.is_empty() => {
            pending.kind.default_resolution()
        }
        _ => None,
    }
}

fn resume(
    game: &mut Game,
    answer: PendingResolution,
    preview_space: Option<Space>,
) -> Result<Transition, String> {
    if let Some(space) = preview_space {
        if matches!(space, Space::ReedBank | Space::TravelingPlayers) {
            game.preview_resume_crop_reaction(answer, space)
        } else {
            game.preview_resume_mushroom_exchange(answer, space)
        }
    } else {
        game.resolve_pending_and_resume(answer)
    }
}

impl MushroomWork {
    pub(super) fn answer_cards(
        &self,
        game: &mut Game,
        mut step: Transition,
        preview: bool,
    ) -> Result<Transition, String> {
        for answer in &self.answers {
            let Transition::Paused(pending) = &step else {
                return Err("キノコ探しの選択を再現できません。".into());
            };
            if offer(pending, self.action.space).is_none()
                && companion_default(pending, self.action.space).as_ref() != Some(answer)
            {
                return Err("キノコ探しと同時の効果を再現できません。".into());
            }
            step = resume(game, answer.clone(), preview.then_some(self.action.space))?;
        }
        Ok(step)
    }

    pub(super) fn preview(
        &self,
        game: &Game,
        feeding: Option<&[FeedingPlan]>,
    ) -> Result<PublicState, String> {
        let mut projected = game.search_clone();
        let first = projected.apply_with_decisions(self.action.clone())?;
        if !matches!(
            self.answer_cards(&mut projected, first, true)?,
            Transition::Completed
        ) {
            return Err("先にキノコ探しの選択を確定してください。".into());
        }
        projected.project_harvest_after_final_work(feeding)
    }
}

impl MushroomSequence {
    pub(super) fn stage(
        game: &Game,
        action: &Action,
        probe: &Transition,
    ) -> Result<Option<Self>, String> {
        let space = action.space;
        let owns_mushroom = game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A108");
        if (!owns_mushroom && !owns_crop_reaction(game, space))
            || !matches!(probe, Transition::Paused(p)
                if offer(p, space).is_some() || companion_default(p, space).is_some())
        {
            return Ok(None);
        }
        let mut trial = Box::new(game.clone());
        let mut step = trial.apply_with_decisions(action.clone())?;
        let mut answers = Vec::new();
        let preview_space = game.will_harvest_after_work().then_some(space);
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(ref pending) = step else {
                break;
            };
            if offer(pending, space).is_some() {
                return Ok(Some(Self {
                    work: MushroomWork {
                        action: action.clone(),
                        answers,
                    },
                    game: trial,
                    id: None,
                }));
            }
            let Some(answer) = companion_default(pending, space) else {
                break;
            };
            step = resume(&mut trial, answer.clone(), preview_space)?;
            answers.push(answer);
        }
        Ok(None)
    }

    fn offer(&self) -> Option<Offer<'_>> {
        offer(self.game.pending()?, self.work.action.space)
    }

    pub(super) fn view(&self) -> Option<Value> {
        let id = self.id?;
        match self.offer()? {
            Offer::Crop(mut value) => {
                value["decision_id"] = json!(id);
                Some(value)
            }
            Offer::Exchange => Some(json!({
                "type":"a108_exchange", "source_card":"A108", "player":0, "decision_id":id,
            })),
            Offer::PaidPlow(cells) => Some(json!({
                "type":"a108_paired_plow", "source_card":"A091", "player":0,
                "decision_id":id, "cells":cells, "food_cost":3,
            })),
            Offer::Order(triggers) => Some(json!({
                "type":"a108_trigger_order", "source_card":"A108", "player":0, "decision_id":id,
                "cards":triggers.iter().map(|(card,_,_)|card).collect::<Vec<_>>(),
            })),
        }
    }
}

impl Session {
    pub(super) fn resolve_mushroom_sequence(&mut self, input: &Value) -> Result<(), String> {
        let mut next = self.clone();
        let Some(PendingHarvest::MushroomSequence(mut staged)) = next.pending.take() else {
            return Err("現在のキノコ探しの選択ではありません。".into());
        };
        let id = input["decision_id"].as_u64();
        if id.is_none() || id != staged.id || input.as_object().is_none_or(|o| o.len() != 2) {
            return Err("現在のキノコ探しの選択ではありません。".into());
        }
        if input["cancel"] == true {
            *self = next;
            return Ok(());
        }
        let answer = match staged.offer() {
            Some(Offer::Crop(value)) => {
                let buy = input["buy_vegetable"]
                    .as_bool()
                    .ok_or("作物を選んでください。")?;
                if buy && value["can_buy_vegetable"] != true {
                    return Err("野菜を購入する食料が不足しています。".into());
                }
                PendingResolution::Custom {
                    payload: json!({"buy_vegetable":buy}),
                }
            }
            Some(Offer::Exchange) => {
                let confirmed = input["a108_exchange"]
                    .as_bool()
                    .ok_or("木材を交換するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({ "confirmed": confirmed }),
                }
            }
            Some(Offer::PaidPlow(cells)) => {
                let site_indices = match input.get("a108_plow_cell") {
                    Some(Value::Null) => Vec::new(),
                    Some(value) => {
                        let cell = value
                            .as_u64()
                            .and_then(|n| usize::try_from(n).ok())
                            .ok_or("耕す畑か辞退を選んでください。")?;
                        vec![cells
                            .iter()
                            .position(|offered| *offered == cell)
                            .ok_or("この場所には畑を作れません。")?]
                    }
                    None => return Err("耕す畑か辞退を選んでください。".into()),
                };
                PendingResolution::PlowFields { site_indices }
            }
            Some(Offer::Order(_)) => {
                let chosen_order = serde_json::from_value(input["order"].clone())
                    .map_err(|_| "すべてのカードの順番を選んでください。")?;
                PendingResolution::ChooseTriggerOrder { chosen_order }
            }
            None => return Err("キノコ探しと同時の選択に対応していません。".into()),
        };
        let preview_space = next
            .game
            .will_harvest_after_work()
            .then_some(staged.work.action.space);
        let mut step = resume(&mut staged.game, answer.clone(), preview_space)?;
        staged.work.answers.push(answer);
        for _ in 0..crate::model::DEFAULT_EVENT_BUDGET {
            let Transition::Paused(ref pending) = step else {
                break;
            };
            if staged.offer().is_some() {
                staged.id = Some(Self::next_stage_id());
                next.pending = Some(PendingHarvest::MushroomSequence(staged));
                *self = next;
                return Ok(());
            }
            let Some(answer) = companion_default(pending, staged.work.action.space) else {
                break;
            };
            step = resume(&mut staged.game, answer.clone(), preview_space)?;
            staged.work.answers.push(answer);
        }
        if preview_space.is_some() {
            if !matches!(step, Transition::Completed) {
                return Err("同時の選択に対応していません。この手を取り消せます。".into());
            }
            next.queue_harvest(HarvestWork::Mushroom(staged.work))?;
            next.bind_stage_id();
        } else {
            finish_web_followups(&mut staged.game, step)?;
            next.game = *staged.game;
            next.advance_cpu()?;
        }
        *self = next;
        Ok(())
    }
}
