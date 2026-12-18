//! Owner choices after wood collection or the Cattle Market, including
//! the last worker before the manual feeding and breeding screens.
use super::{finish_web_followups, HarvestWork, PendingHarvest, Session};
use crate::engine::Action;
use crate::harvest::FeedingPlan;
use crate::model::{Animal, Game, Good, PublicState, Space};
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
    Exchange,
    PaidPlow {
        source: &'a str,
        cells: &'a [usize],
        cost: u32,
    },
    CattlePlacement {
        purchase: bool,
    },
    Order(&'a [(String, usize, String)]),
}

fn wood(space: Space) -> bool {
    matches!(space, Space::Forest | Space::Copse | Space::Grove)
}

fn owner_work(pending: &PendingDecision, space: Space) -> bool {
    pending.player == 0
        && matches!(&pending.continuation, Continuation::PostWork { player: 0, completion, .. }
            if completion.action.space == space)
}

fn offer(pending: &PendingDecision, space: Space) -> Option<Offer<'_>> {
    if !owner_work(pending, space) {
        return None;
    }
    match &pending.kind {
        PendingKind::Custom {
            source_card,
            payload,
        } if wood(space)
            && source_card == "A108"
            && payload["type"] == "after_worker_optional"
            && payload["action"] == "optional_exchange" =>
        {
            Some(Offer::Exchange)
        }
        PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            cost: Some((Good::Food, cost)),
            trigger_space,
            ..
        } if *trigger_space == space
            && !valid_sites.is_empty()
            && ((source_card == "A091" && *cost == 3 && wood(space))
                || (source_card == "E019" && *cost == 2 && space == Space::CattleMarket)) =>
        {
            Some(Offer::PaidPlow {
                source: source_card,
                cells: valid_sites,
                cost: *cost,
            })
        }
        PendingKind::Custom {
            source_card,
            payload,
        } if space == Space::CattleMarket
            && source_card == "A147"
            && payload["type"] == "optional_buy_animal"
            && payload["mode"] == "same"
            && payload["animal"] == "cattle"
            && payload["food_cost"] == 1 =>
        {
            Some(Offer::CattlePlacement { purchase: true })
        }
        PendingKind::ChooseAnimalPlacement {
            source_card,
            animal: Animal::Cattle,
            amount: 1,
        } if space == Space::CattleMarket && source_card == "C147" => {
            Some(Offer::CattlePlacement { purchase: false })
        }
        PendingKind::ChooseTriggerOrder { triggers, .. }
            if (wood(space) && triggers.iter().any(|(source, _, _)| source == "A108"))
                || (space == Space::CattleMarket
                    && triggers.iter().any(|(source, _, _)| source == "E019")) =>
        {
            Some(Offer::Order(triggers))
        }
        _ => None,
    }
}

/// Preserve the prior browser defaults for other effects only in the exact
/// wood action being staged for A108. A115's mandatory sow still takes place.
fn companion_default(pending: &PendingDecision, space: Space) -> Option<PendingResolution> {
    if !wood(space) || !owner_work(pending, space) {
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
        game.preview_resume_staged_card_work(answer, space)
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
                return Err("カードの選択を再現できません。".into());
            };
            if offer(pending, self.action.space).is_none()
                && companion_default(pending, self.action.space).as_ref() != Some(answer)
            {
                return Err("同時に発生したカードの効果を再現できません。".into());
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
            return Err("先にカードの選択を確定してください。".into());
        }
        projected.dispatch_owner_work_phase_end()?;
        if let Some(plans) = feeding {
            projected.harvest_fields_with_plan(plans)?;
            projected.feed_after_fields(plans)?;
        } else {
            projected.harvest_fields()?;
        }
        Ok(projected.public)
    }
}

impl MushroomSequence {
    pub(super) fn stage(
        game: &Game,
        action: &Action,
        probe: &Transition,
    ) -> Result<Option<Self>, String> {
        let space = action.space;
        let source = if wood(space) {
            "A108"
        } else if space == Space::CattleMarket {
            "E019"
        } else {
            return Ok(None);
        };
        if !game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == source)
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

    fn cattle_placements(&self, purchase: bool) -> Vec<crate::engine::AnimalPlan> {
        let mut plans = crate::card_events::fixed_animal_purchase_options(
            &self.game.public.players[0],
            Animal::Cattle,
            u32::from(purchase),
            &self.game.card_set,
        );
        if !purchase {
            plans.push(crate::engine::AnimalPlan::discard_all(Animal::Cattle, 1));
        }
        plans
    }

    fn offer(&self) -> Option<Offer<'_>> {
        offer(self.game.pending()?, self.work.action.space)
    }

    pub(super) fn view(&self) -> Option<Value> {
        let id = self.id?;
        match self.offer()? {
            Offer::Exchange => Some(json!({
                "type":"a108_exchange", "source_card":"A108", "player":0, "decision_id":id,
            })),
            Offer::PaidPlow {
                source,
                cells,
                cost,
            } => Some(json!({
                "type":if source == "E019" {"ox_goad_paid_plow"} else {"a108_paired_plow"},
                "source_card":source, "player":0, "decision_id":id, "cells":cells, "food_cost":cost,
            })),
            Offer::CattlePlacement { purchase } => Some(json!({
                "type":"ox_goad_market_placement",
                "source_card":if purchase {"A147"} else {"C147"},
                "purchase":purchase, "player":0,
                "decision_id":id, "cost":u32::from(purchase), "cancellable":true,
                "options":self.cattle_placements(purchase),
            })),
            Offer::Order(triggers) => {
                let cattle = self.work.action.space == Space::CattleMarket;
                Some(json!({
                    "type":if cattle {"ox_goad_trigger_order"} else {"a108_trigger_order"},
                    "source_card":if cattle {"E019"} else {"A108"}, "player":0, "decision_id":id,
                    "cards":triggers.iter().map(|(card,_,_)|card).collect::<Vec<_>>(),
                }))
            }
        }
    }
}

impl Session {
    pub(super) fn resolve_mushroom_sequence(&mut self, input: &Value) -> Result<(), String> {
        let mut next = self.clone();
        let Some(PendingHarvest::MushroomSequence(mut staged)) = next.pending.take() else {
            return Err("現在のカードの選択ではありません。".into());
        };
        let id = input["decision_id"].as_u64();
        if id.is_none() || id != staged.id || input.as_object().is_none_or(|o| o.len() != 2) {
            return Err("現在のカードの選択ではありません。".into());
        }
        if input["cancel"] == true {
            *self = next;
            return Ok(());
        }
        let answer = match staged.offer() {
            Some(Offer::Exchange) => {
                let confirmed = input["a108_exchange"]
                    .as_bool()
                    .ok_or("木材を交換するか辞退してください。")?;
                PendingResolution::Custom {
                    payload: json!({ "confirmed": confirmed }),
                }
            }
            Some(Offer::PaidPlow { source, cells, .. }) => {
                let key = if source == "E019" {
                    "ox_goad_cell"
                } else {
                    "a108_plow_cell"
                };
                let site_indices = match input.get(key) {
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
            Some(Offer::CattlePlacement { purchase }) => {
                let value = input.get("option").ok_or("牛の配置先を選んでください。")?;
                if value.is_null() && purchase {
                    PendingResolution::Custom {
                        payload: json!({"animal":"none"}),
                    }
                } else {
                    let index = value
                        .as_u64()
                        .and_then(|i| usize::try_from(i).ok())
                        .ok_or("牛の配置先を確認できません。")?;
                    let plan = staged
                        .cattle_placements(purchase)
                        .into_iter()
                        .nth(index)
                        .ok_or("この場所に牛は置けません。")?;
                    if purchase {
                        PendingResolution::Custom {
                            payload: json!({"animal":"cattle", "plan":plan}),
                        }
                    } else {
                        PendingResolution::ChooseAnimalPlacement { plan }
                    }
                }
            }
            Some(Offer::Order(_)) => {
                let chosen_order = serde_json::from_value(input["order"].clone())
                    .map_err(|_| "すべてのカードの順番を選んでください。")?;
                PendingResolution::ChooseTriggerOrder { chosen_order }
            }
            None => return Err("同時に発生したカードの選択に対応していません。".into()),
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
