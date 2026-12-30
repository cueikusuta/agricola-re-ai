//! A108 (wood for food) and A164 (wood for a sheep) both return the paid wood
//! to the used space. The choice belongs to the worker's owner, including on
//! the last worker before the manual feeding/breeding screens.
use super::{finish_web_followups, HarvestWork, PendingHarvest, Session};
use crate::engine::Action;
use crate::model::{Animal, Game, Good, Space};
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
    SheepExchange,
    ThresholdExchange,
    ForestTrader,
    PaidPlow(&'a [usize]),
    Order(&'a [(String, usize, String)]),
}

fn is_exchange_card(card_id: &str) -> bool {
    matches!(card_id, "A108" | "A164")
}

fn offer(pending: &PendingDecision, space: Space) -> Option<Offer<'_>> {
    if pending.player != 0 {
        return None;
    }
    wood_offer(pending, space)
}

fn wood_offer(pending: &PendingDecision, space: Space) -> Option<Offer<'_>> {
    if !is_wood_work(pending, space) {
        return None;
    }
    if super::a048_exchange_pending(pending, pending.player) {
        return Some(Offer::ThresholdExchange);
    }
    if super::d125_purchase_offer(pending, pending.id, None).is_some() {
        return Some(Offer::ForestTrader);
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
        PendingKind::Custom {
            source_card,
            payload,
        } if source_card == "A164"
            && payload["type"] == "after_worker_optional_animal_exchange" =>
        {
            Some(Offer::SheepExchange)
        }
        PendingKind::PlowFields {
            source_card,
            valid_sites,
            amount: 1,
            cost: Some((Good::Food, 3)),
            ..
        } if source_card == "A091" && !valid_sites.is_empty() => Some(Offer::PaidPlow(valid_sites)),
        PendingKind::ChooseTriggerOrder { triggers, .. }
            if triggers
                .iter()
                .any(|(source, _, _)| is_exchange_card(source)) =>
        {
            Some(Offer::Order(triggers))
        }
        _ => None,
    }
}

fn is_owner_wood_work(pending: &PendingDecision, space: Space) -> bool {
    pending.player == 0 && is_wood_work(pending, space)
}

fn is_wood_work(pending: &PendingDecision, space: Space) -> bool {
    matches!(space, Space::Forest | Space::Copse | Space::Grove)
        && matches!(&pending.continuation, Continuation::PostWork { completion, .. }
            if completion.action.space == space)
}

/// Only explicit wood-work choices can be automatically answered for a CPU.
pub(super) fn cpu_wood_choice_default(pending: &PendingDecision) -> Option<PendingResolution> {
    if pending.player == 0 {
        return None;
    }
    let Continuation::PostWork { completion, .. } = &pending.continuation else {
        return None;
    };
    wood_offer(pending, completion.action.space)?;
    pending.headless_default_resolution()
}

/// Every other effect of this exact wood action keeps the default that the
/// ordinary browser path applies to it, so owning another wood-space card never
/// blocks the last worker before a harvest. A115's mandatory sow still takes
/// place. An effect order or a field site is never picked for the owner.
fn companion_default(pending: &PendingDecision, space: Space) -> Option<PendingResolution> {
    if !is_owner_wood_work(pending, space) || offer(pending, space).is_some() {
        return None;
    }
    match &pending.kind {
        PendingKind::ChooseTriggerOrder { .. } | PendingKind::PlowFields { .. } => None,
        kind => kind.default_resolution(),
    }
}

fn exchange_answer(input: &Value, key: &str) -> Result<PendingResolution, String> {
    let confirmed = input[key]
        .as_bool()
        .ok_or("木材を交換するか辞退してください。")?;
    Ok(PendingResolution::Custom {
        payload: json!({ "confirmed": confirmed }),
    })
}

fn resume(
    game: &mut Game,
    answer: PendingResolution,
    preview_space: Option<Space>,
) -> Result<Transition, String> {
    if let Some(space) = preview_space {
        game.preview_resume_mushroom_exchange(answer, space)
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
                return Err("木材の交換の選択を再現できません。".into());
            };
            if offer(pending, self.action.space).is_none()
                && companion_default(pending, self.action.space).as_ref() != Some(answer)
            {
                return Err("木材の交換と同時の効果を再現できません。".into());
            }
            step = resume(game, answer.clone(), preview.then_some(self.action.space))?;
        }
        Ok(step)
    }

    pub(super) fn final_work_projection(&self, game: &Game) -> Result<Game, String> {
        let mut projected = game.search_clone();
        let first = projected.apply_with_decisions(self.action.clone())?;
        if !matches!(
            self.answer_cards(&mut projected, first, true)?,
            Transition::Completed
        ) {
            return Err("先に木材の交換の選択を確定してください。".into());
        }
        Ok(projected)
    }
}

impl MushroomSequence {
    pub(super) fn stage(
        game: &Game,
        action: &Action,
        probe: &Transition,
    ) -> Result<Option<Self>, String> {
        let space = action.space;
        let owns_exchange = game.public.players[0]
            .played_cards
            .iter()
            .any(|id| is_exchange_card(id));
        if !owns_exchange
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
            Offer::Exchange => Some(json!({
                "type":"a108_exchange", "source_card":"A108", "player":0, "decision_id":id,
            })),
            Offer::SheepExchange => {
                // The engine houses the sheep with this same derived plan, so
                // the player sees where it goes, or that it would be lost.
                let owner = &self.game.public.players[0];
                let plan = crate::card_events::auto_animal_plan(owner, Animal::Sheep, 1);
                Some(json!({
                    "type":"a164_exchange", "source_card":"A164", "player":0,
                    "decision_id":id, "plan":plan,
                }))
            }
            Offer::ThresholdExchange => super::a048_view(self.game.pending()?, id, true),
            Offer::ForestTrader => super::d125_purchase_offer(
                self.game.pending()?,
                id,
                Some(self.game.public.players[0].supply.get(Good::Food)),
            ),
            Offer::PaidPlow(cells) => Some(json!({
                "type":"a108_paired_plow", "source_card":"A091", "player":0,
                "decision_id":id, "cells":cells, "food_cost":3,
            })),
            Offer::Order(triggers) => {
                let cards: Vec<&str> = triggers
                    .iter()
                    .map(|(source, _, _)| source.as_str())
                    .collect();
                let source = cards.iter().find(|card| is_exchange_card(card));
                Some(json!({
                    "type":"a108_trigger_order", "source_card":source, "player":0,
                    "decision_id":id, "cards":cards,
                }))
            }
        }
    }
}

impl Session {
    pub(super) fn resolve_mushroom_sequence(&mut self, input: &Value) -> Result<(), String> {
        let mut next = self.clone();
        let Some(PendingHarvest::MushroomSequence(mut staged)) = next.pending.take() else {
            return Err("現在の木材の交換の選択ではありません。".into());
        };
        let id = input["decision_id"].as_u64();
        if id.is_none() || id != staged.id || input.as_object().is_none_or(|o| o.len() != 2) {
            return Err("現在の木材の交換の選択ではありません。".into());
        }
        if input["cancel"] == true {
            *self = next;
            return Ok(());
        }
        let answer = match staged.offer() {
            Some(Offer::Exchange) => exchange_answer(input, "a108_exchange")?,
            Some(Offer::SheepExchange) => exchange_answer(input, "a164_exchange")?,
            Some(Offer::ThresholdExchange) => super::a048_answer(
                input,
                staged.game.pending().ok_or("削り馬の選択がありません。")?,
                id.ok_or("現在の削り馬の選択ではありません。")?,
            )?,
            Some(Offer::ForestTrader) => super::d125_purchase_answer(
                input,
                staged
                    .game
                    .pending()
                    .ok_or("森林交易人の選択がありません。")?,
                id.ok_or("現在の森林交易人の選択ではありません。")?,
            )?,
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
            None => return Err("木材の交換と同時の選択に対応していません。".into()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breeding::BreedingPlan;
    use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};
    use crate::engine::Detail;
    use crate::harvest::FeedingPlan;
    use crate::model::Config;

    fn plain(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn lessons(card_id: &str) -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: card_id.to_owned(),
            },
        }
    }

    fn filler(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Seat 0 plays `cards` at Lessons through logged actions and never takes
    /// wood. It is then up with Forest free: on its first worker of round 3,
    /// or on the last worker before the round 4 harvest.
    fn ready(cards: &[&str], last_worker: bool) -> Session {
        let config = Config {
            players: 4,
            seed: 164,
            additional_action_space_enabled: false,
        };
        let pool = card_set_for_game(4, true);
        let mut definitions = Vec::new();
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for index in 0..7 {
                let occupation = match cards.get(index) {
                    Some(id) if seat == 0 => pool.definition(id).unwrap().clone(),
                    _ => filler(format!("OCC_{seat}_{index}"), CardKind::Occupation),
                };
                let minor = filler(format!("MIN_{seat}_{index}"), CardKind::MinorImprovement);
                hand.extend([occupation.id.clone(), minor.id.clone()]);
                definitions.extend([occupation, minor]);
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            CardSet { definitions },
            hands,
            0,
        )
        .unwrap();

        // Seat 1 takes the start marker in round 1, so seat 0 places last.
        let mut turns = vec![
            (0, lessons(cards[0])),
            (1, plain(Space::MeetingPlace)),
            (2, plain(Space::ReedBank)),
            (3, plain(Space::Fishing)),
            (0, plain(Space::DayLaborer)),
            (1, plain(Space::Hollow)),
            (2, plain(Space::TravelingPlayers)),
            (3, plain(Space::Copse)),
        ];
        let second = cards.get(1).map(|id| lessons(id));
        for first in [
            second.unwrap_or_else(|| plain(Space::GrainSeeds)),
            plain(Space::GrainSeeds),
            plain(Space::GrainSeeds),
        ] {
            turns.extend([
                (1, plain(Space::ClayPit)),
                (2, plain(Space::ReedBank)),
                (3, plain(Space::Fishing)),
                (0, first),
                (1, plain(Space::Hollow)),
                (2, plain(Space::TravelingPlayers)),
                (3, plain(Space::Copse)),
                (0, plain(Space::DayLaborer)),
            ]);
        }
        turns.truncate(if last_worker { 31 } else { 19 });
        for (seat, action) in turns {
            assert_eq!(game.public.active_player, seat);
            let step = game.apply_with_decisions(action).unwrap();
            assert!(matches!(step, Transition::Completed));
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.will_harvest_after_work(), last_worker);
        let mut session = Session::new(config).unwrap();
        session.game = game;
        session
    }

    fn use_forest(session: &mut Session) -> Value {
        session
            .play(&json!({"space":Space::Forest,"detail":Detail::None}))
            .unwrap();
        session.view()["decision"].clone()
    }

    fn forest_wood(accumulations: &std::collections::BTreeMap<Space, u32>) -> u32 {
        accumulations.get(&Space::Forest).copied().unwrap_or(0)
    }

    fn assert_save_replays(before: &Session, after: &Session) {
        let mut restored = before.clone();
        let save = after.export_save().unwrap();
        restored.import_save(&save).unwrap();
        assert_eq!(restored.game.state_hash(), after.game.state_hash());
    }

    #[test]
    fn d125_mushroom_companion_preserves_purchase_on_last_worker() {
        let initial = ready(&["A164", "D125"], true);
        let pile = forest_wood(&initial.game.public.accumulations);
        let mut outcomes = Vec::new();
        for good in [Some("stone"), None] {
            let mut trial = initial.clone();
            let mut decision = use_forest(&mut trial);
            let mut saw_exchange = false;
            let mut saw_purchase = false;
            for _ in 0..4 {
                let id = decision["decision_id"].as_u64().unwrap();
                match decision["type"].as_str() {
                    Some("a108_trigger_order") => {
                        let cards = decision["cards"].as_array().unwrap();
                        let first = cards.iter().position(|card| card == "A164").unwrap();
                        let order: Vec<usize> = std::iter::once(first)
                            .chain((0..cards.len()).filter(|index| *index != first))
                            .collect();
                        trial
                            .resolve_decision(&json!({"decision_id":id,"order":order}))
                            .unwrap();
                    }
                    Some("a164_exchange") => {
                        assert!(!saw_exchange);
                        saw_exchange = true;
                        trial
                            .resolve_decision(&json!({"decision_id":id,"a164_exchange":false}))
                            .unwrap();
                    }
                    Some("d125_buy_building_resource") => {
                        assert!(!saw_purchase);
                        saw_purchase = true;
                        assert!(decision["options"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|o| o["good"] == "stone" && o["food_cost"] == 2));
                        let before = trial.view();
                        assert!(trial
                            .resolve_decision(&json!({"decision_id":id,"good":"grain"}))
                            .is_err());
                        assert_eq!(trial.view(), before);
                        trial
                            .resolve_decision(&json!({"decision_id":id,"good":good}))
                            .unwrap();
                    }
                    other => panic!("unexpected wood companion choice: {other:?}"),
                }
                if matches!(
                    &trial.pending,
                    Some(PendingHarvest::Feeding(HarvestWork::Mushroom(_)))
                ) {
                    break;
                }
                decision = trial.view()["decision"].clone();
            }
            assert!(
                saw_exchange && saw_purchase,
                "both genuine owner offers must be answered"
            );
            assert!(matches!(
                &trial.pending,
                Some(PendingHarvest::Feeding(HarvestWork::Mushroom(_)))
            ));
            trial
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
                panic!("actual breeding stage");
            };
            let fed = work.preview(&trial.game, Some(feeding)).unwrap();
            trial
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(trial.game.public.round, 5);
            assert!(!trial.game.has_pending());
            assert_eq!(
                trial.game.public.players[0].supply.wood,
                initial.game.public.players[0].supply.wood + pile
            );
            assert_save_replays(&initial, &trial);
            outcomes.push(trial.game.public.players[0].supply.clone());
        }
        assert_eq!(outcomes[0].food + 2, outcomes[1].food);
        assert_eq!(outcomes[0].stone, outcomes[1].stone + 1);
    }

    #[test]
    fn a164_web_owner_exchanges_declines_or_cancels() {
        let initial = ready(&["A164"], false);
        let wood = initial.game.public.players[0].supply.wood;
        let pile = forest_wood(&initial.game.public.accumulations);
        let mut offered = initial.clone();
        let decision = use_forest(&mut offered);
        assert_eq!(decision["type"], "a164_exchange");
        assert_eq!(decision["source_card"], "A164");
        assert_eq!(decision["plan"]["pet"], true);
        let id = decision["decision_id"].as_u64().unwrap();

        for invalid in [
            json!({"decision_id":id}),
            json!({"decision_id":id,"a108_exchange":true}),
            json!({"decision_id":id,"a164_exchange":"yes"}),
            json!({"decision_id":id + 1,"a164_exchange":true}),
        ] {
            assert!(offered.resolve_decision(&invalid).is_err());
            assert_eq!(offered.view()["decision"], decision);
        }

        let mut cancelled = offered.clone();
        cancelled
            .resolve_decision(&json!({"decision_id":id,"cancel":true}))
            .unwrap();
        assert!(cancelled.view()["decision"].is_null());
        assert_eq!(cancelled.game.state_hash(), initial.game.state_hash());

        for take in [true, false] {
            let mut trial = offered.clone();
            trial
                .resolve_decision(&json!({"decision_id":id,"a164_exchange":take}))
                .unwrap();
            assert!(trial.view()["decision"].is_null());
            let owner = &trial.game.public.players[0];
            assert_eq!(owner.supply.wood, wood + pile - u32::from(take));
            assert_eq!(owner.animal_count(Animal::Sheep), u32::from(take));
            assert_eq!(
                forest_wood(&trial.game.public.accumulations),
                u32::from(take)
            );
            assert_save_replays(&initial, &trial);
        }
    }

    #[test]
    fn a164_web_offer_warns_when_the_sheep_has_no_room() {
        let mut session = ready(&["A164"], false);
        session.game.public.players[0].pet = Some(Animal::Sheep);
        let decision = use_forest(&mut session);
        assert_eq!(decision["plan"]["pet"], false);
        assert_eq!(decision["plan"]["discard"], 1);
        session
            .resolve_decision(&json!({
                "decision_id":decision["decision_id"], "a164_exchange":true,
            }))
            .unwrap();
        let owner = &session.game.public.players[0];
        assert_eq!(owner.animal_count(Animal::Sheep), 1);
        assert_eq!(forest_wood(&session.game.public.accumulations), 1);
    }

    #[test]
    fn a164_and_a108_web_resolve_in_the_chosen_order() {
        let initial = ready(&["A164", "A108"], false);
        let before = initial.game.public.players[0].supply.clone();
        let pile = forest_wood(&initial.game.public.accumulations);
        let mut offered = initial.clone();
        let order = use_forest(&mut offered);
        assert_eq!(order["type"], "a108_trigger_order");
        assert_eq!(order["cards"], json!(["A164", "A108"]));
        let keys = ["a164_exchange", "a108_exchange"];

        for first in [0, 1] {
            for (sheep, food) in [(true, true), (true, false), (false, true)] {
                let mut trial = offered.clone();
                trial
                    .resolve_decision(&json!({
                        "decision_id":order["decision_id"], "order":[first, 1 - first],
                    }))
                    .unwrap();
                for index in [first, 1 - first] {
                    let decision = trial.view()["decision"].clone();
                    assert_eq!(decision["type"], keys[index]);
                    let mut answer = json!({"decision_id":decision["decision_id"]});
                    answer[keys[index]] = Value::Bool([sheep, food][index]);
                    trial.resolve_decision(&answer).unwrap();
                }
                let returned = u32::from(sheep) + u32::from(food);
                let owner = &trial.game.public.players[0];
                assert_eq!(owner.supply.wood, before.wood + pile - returned);
                assert_eq!(owner.supply.food, before.food + 2 * u32::from(food));
                assert_eq!(owner.animal_count(Animal::Sheep), u32::from(sheep));
                assert_eq!(forest_wood(&trial.game.public.accumulations), returned);
                assert_save_replays(&initial, &trial);
            }
        }
    }

    #[test]
    fn a164_web_choice_beside_another_wood_card_reaches_the_harvest() {
        let mut offered = ready(&["A164", "B147"], true);
        let grain = offered.game.public.players[0].supply.grain;
        assert!(grain > 0, "B147 must be able to pay for its boar");
        let order = use_forest(&mut offered);
        assert_eq!(order["type"], "a108_trigger_order");
        assert_eq!(order["source_card"], "A164");
        assert_eq!(order["cards"], json!(["A164", "B147"]));

        for first in [0, 1] {
            let mut trial = offered.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":order["decision_id"], "order":[first, 1 - first],
                }))
                .unwrap();
            let decision = trial.view()["decision"].clone();
            assert_eq!(decision["type"], "a164_exchange");
            trial
                .resolve_decision(&json!({
                    "decision_id":decision["decision_id"], "a164_exchange":true,
                }))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                panic!("the exchange must lead to feeding");
            };
            let settled = work.preview(&trial.game, None).unwrap();
            let owner = &settled.players[0];
            assert_eq!(owner.animal_count(Animal::Sheep), 1);
            // B147 has no browser choice yet: its existing decline still applies.
            assert_eq!(owner.animal_count(Animal::Boar), 0);
            assert_eq!(owner.supply.grain, grain);
        }
    }

    #[test]
    fn a164_web_choice_precedes_the_harvest() {
        let initial = ready(&["A164"], true);
        let mut offered = initial.clone();
        let decision = use_forest(&mut offered);
        assert_eq!(decision["type"], "a164_exchange");
        assert!(offered.view()["harvest"].is_null());

        for take in [true, false] {
            let mut trial = offered.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":decision["decision_id"], "a164_exchange":take,
                }))
                .unwrap();
            let Some(PendingHarvest::Feeding(work)) = &trial.pending else {
                panic!("the exchange must lead to feeding");
            };
            let settled = work.preview(&trial.game, None).unwrap();
            assert_eq!(
                settled.players[0].animal_count(Animal::Sheep),
                u32::from(take)
            );
            assert_eq!(forest_wood(&settled.accumulations), u32::from(take));

            trial
                .harvest(&json!({"feeding":FeedingPlan::default()}))
                .unwrap();
            let Some(PendingHarvest::Breeding(work, feeding)) = &trial.pending else {
                panic!("feeding must lead to breeding");
            };
            let fed = work.preview(&trial.game, Some(feeding)).unwrap();
            let breeding = BreedingPlan::simple(&fed.players[0]);
            trial.harvest(&json!({"breeding":breeding})).unwrap();
            assert_eq!(trial.game.public.round, 5);
            assert_eq!(
                trial.game.public.players[0].animal_count(Animal::Sheep),
                u32::from(take)
            );
            assert_save_replays(&initial, &trial);
        }
    }
    #[test]
    fn c124_web_mushroom_final_worker_keeps_human_breeding_purchase() {
        let initial = ready(&["A164", "C124"], true);
        assert!(initial.game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C124"));
        let mut offered = initial.clone();
        let wood_choice = use_forest(&mut offered);
        assert_eq!(wood_choice["type"], "a164_exchange");
        offered
            .resolve_decision(&json!({
                "decision_id":wood_choice["decision_id"], "a164_exchange":false,
            }))
            .unwrap();
        assert!(matches!(
            &offered.pending,
            Some(PendingHarvest::Feeding(HarvestWork::Mushroom(_)))
        ));
        offered
            .harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        let buy = offered.view()["decision"].clone();
        assert_eq!(buy["type"], "breeding_optional_buy");
        assert_eq!(buy["source_card"], "C124");
        let mut outcomes = Vec::new();
        for accept in [true, false] {
            let mut trial = offered.clone();
            trial
                .resolve_decision(&json!({
                    "decision_id":buy["decision_id"], "confirmed":accept,
                }))
                .unwrap();
            let Some(PendingHarvest::BreedingBuy { work, feeding, .. }) = &trial.pending else {
                panic!("actual C124 breeding purchase stage");
            };
            let fed = work.preview(&trial.game, Some(feeding)).unwrap();
            trial
                .harvest(&json!({"breeding":BreedingPlan::simple(&fed.players[0])}))
                .unwrap();
            assert_eq!(trial.game.public.round, 5);
            assert!(!trial.game.has_pending());
            assert!(trial.view()["decision"].is_null());
            assert_save_replays(&initial, &trial);
            let restored = Game::load_json(&trial.game.save_json().unwrap()).unwrap();
            assert_eq!(restored.integrity_hash(), trial.game.integrity_hash());
            outcomes.push(trial.game.public.players[0].supply.clone());
        }
        assert_eq!(outcomes[0].food + 2, outcomes[1].food);
        assert_eq!(outcomes[0].stone, outcomes[1].stone + 2);
    }
}
