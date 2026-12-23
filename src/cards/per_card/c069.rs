// C069 区画整理 (Land Consolidation) - definition, activation windows and tests.
//
// Minor improvement, free, 0 printed points. Optional: replace exactly 3 grain
// on one field with 1 vegetable on that same field.
//
// The owner may use it in four windows of their own turn (Issue #2777):
//
//   turn start        the `FreeAction::CardAnytime` free action
//   after a placement an optional offer before the turn passes on; on the last
//                     placement of a round this is also before the harvest
//   before feeding    an optional offer inside the harvest
//   before breeding   an optional offer inside the harvest
//
// The engine settles one placement, or one whole harvest, as a single
// transaction in which no free action can be taken. The last three windows
// therefore use the pauses the engine already has: the post-work
// `FinishPlacement` step (as B094 does) and the harvest decision window (as
// C124 and D132 do). Another player's turn never opens an offer.
//
// Every offer is derived from `allowed_windows` below, so a saved game that
// still carries the older definition keeps its turn-start window only and
// replays unchanged.
//
// Automatic play (`Game::apply`, the AI, the browser's ordinary turns) is not
// stopped after a placement. It would only decline, and a stopped placement
// resumes its harvest with the default feeding and breeding policy instead of
// the caller's own.
//
// Spec: data/bga-card-specs/C069.json.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::card_events::TriggerPhase;
use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use crate::field_crop_batch2_ops::{apply_c069_land_consolidation, AnytimeFieldActionPolicy};
use crate::harvest_window_and_adjacency::{
    build_harvest_window_pending_decision, HarvestDecisionChoice, HarvestDecisionOffer,
    HarvestFollowUpAction, HarvestSubStage, QueuedHarvestOffer,
};
use crate::model::{Crop, Game, Tile};
use crate::pending::{
    ChainPosition, ChainStep, Continuation, PendingDecision, PendingKind, PostWorkResume,
    Transition, WorkCompletion,
};

const CARD: &str = "C069";
/// Marks this card's offers. `PendingKind::default_resolution` declines it.
const OFFER: &str = "c069_land_consolidation";
const AFTER_WORK_SUPPRESSED: &str = "c069_after_work_suppressed";
const REPLAN_FEEDING: &str = "c069_replan_feeding";
const REPLAN_OFFERS: &str = "c069_replan_offers";
const THREE_GRAIN: Tile = Tile::Field {
    crop: Some(Crop::Grain),
    remaining: 3,
};

/// Returns the CardDefinition for C069 区画整理 (Land Consolidation).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C069".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
                AnytimeWindowKind::HarvestFeeding,
                AnytimeWindowKind::HarvestBeforeBreeding,
            ],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::ReplaceFieldGrainWithVegetable {
                grain_cost: 3,
                vegetable_gain: 1,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// The window a harvest pause stands for, if C069 has one there.
fn harvest_window(stage: HarvestSubStage) -> Option<AnytimeWindowKind> {
    match stage {
        HarvestSubStage::FeedingPhaseBeforeFeed => Some(AnytimeWindowKind::HarvestFeeding),
        HarvestSubStage::FeedingPhaseAfterFeed => Some(AnytimeWindowKind::HarvestBeforeBreeding),
        _ => None,
    }
}

impl HarvestDecisionOffer {
    pub(crate) fn is_c069_offer(&self) -> bool {
        self.card_id == CARD
            && matches!(&self.follow_up, Some(HarvestFollowUpAction::Custom(name)) if name == OFFER)
    }
}

impl PendingDecision {
    pub(crate) fn is_c069_after_work_offer(&self) -> bool {
        matches!(&self.kind, PendingKind::Custom { source_card, payload }
            if source_card == CARD && payload["type"] == OFFER)
    }

    /// The after-work offer or one of the two harvest offers.
    pub(crate) fn is_c069_offer(&self) -> bool {
        self.is_c069_after_work_offer()
            || matches!(&self.kind, PendingKind::HarvestDecisionWindow(window)
                if window.offer.is_c069_offer())
    }

    pub(crate) fn suppress_c069_after_work(&mut self) {
        self.context[AFTER_WORK_SUPPRESSED] = serde_json::Value::Bool(true);
    }

    pub(crate) fn c069_after_work_is_suppressed(&self) -> bool {
        self.context[AFTER_WORK_SUPPRESSED] == serde_json::Value::Bool(true)
    }

    pub(crate) fn is_c069_replan_offer(&self) -> bool {
        self.is_c069_offer() && self.context[REPLAN_FEEDING].is_array()
    }
}

impl Game {
    /// Fields `player` may convert in `window`. Empty unless the card is in
    /// play and its definition opens that window.
    fn c069_fields(&self, player: usize, window: AnytimeWindowKind) -> Vec<usize> {
        let owner = &self.public.players[player];
        let is_open = owner.played_cards.iter().any(|id| id == CARD)
            && self.card_set.definition(CARD).is_some_and(|card| {
                card.effects.iter().any(|effect| match effect {
                    CardEffect::Anytime(spec) => {
                        spec.allowed_windows.contains(&window)
                            && matches!(
                                &spec.action,
                                AnytimeActionKind::ReplaceFieldGrainWithVegetable { .. }
                            )
                    }
                    _ => false,
                })
            });
        if !is_open {
            return Vec::new();
        }
        (0..owner.farm.len())
            .filter(|&cell| owner.farm[cell].tile == THREE_GRAIN)
            .collect()
    }

    /// Convert every listed field, or none of them if one is not on offer.
    fn convert_c069_fields(
        &mut self,
        player: usize,
        window: AnytimeWindowKind,
        fields: &[usize],
    ) -> Result<(), String> {
        if fields.is_empty() {
            return Err("choose at least one field for C069, or decline".into());
        }
        let offered = self.c069_fields(player, window);
        let mut farm = self.public.players[player].farm.clone();
        for field in fields {
            if !offered.contains(field) {
                return Err(format!("C069 cannot convert field {field} in this window"));
            }
            apply_c069_land_consolidation(
                &mut farm,
                *field,
                true,
                AnytimeFieldActionPolicy::OwnTurnOnly,
            )?;
        }
        self.public.players[player].farm = farm;
        Ok(())
    }

    /// The after-work window of the player who has just placed a worker. Never
    /// replaces another decision that is still open.
    pub(crate) fn c069_after_work_offer(&self, player: usize) -> Option<PendingDecision> {
        let fields = self.c069_fields(player, AnytimeWindowKind::OwnTurnAfterWork);
        if fields.is_empty() || self.pending.is_some() || self.replay_suppress_c069 {
            return None;
        }
        Some(PendingDecision::new(
            0,
            player,
            PendingKind::Custom {
                source_card: CARD.to_owned(),
                payload: serde_json::json!({ "type": OFFER, "fields": fields }),
            },
            String::new(),
            serde_json::json!({ "phase": "After", "card_index": 0, "effect_index": 0 }),
        ))
    }

    /// Open the after-work window on `next`, a placement resumed after an
    /// earlier card decision. That placement is already booked and its family
    /// growth already settled, so neither may happen again.
    pub(crate) fn pause_for_c069_after_work(
        &mut self,
        mut next: Game,
        mut offer: PendingDecision,
        player: usize,
        completion: &WorkCompletion,
    ) -> Result<Transition, String> {
        offer.id = next.next_decision_id;
        next.next_decision_id = offer.id.checked_add(1).ok_or("decision ID overflow")?;
        offer.state_hash_before = next.state_hash();
        offer.continuation = Continuation::PostWork {
            player,
            resume: PostWorkResume {
                step: ChainStep::FinishPlacement,
                phase: TriggerPhase::After,
                after: ChainPosition {
                    card_index: 0,
                    effect_index: 0,
                },
                space_applied: true,
            },
            completion: Box::new(completion.clone()),
        };
        next.pending = Some(offer.clone());
        *self = next;
        Ok(Transition::Paused(Box::new(offer)))
    }

    /// Answer to the after-work offer: `{"confirmed": false}`, or
    /// `{"confirmed": true, "fields": [..]}` with farm cells to convert.
    pub(crate) fn resolve_c069_after_work_offer(
        &mut self,
        pending: &PendingDecision,
        answer: &serde_json::Value,
    ) -> Result<(), String> {
        if !matches!(&pending.continuation, Continuation::PostWork { player, resume, .. }
            if *player == pending.player && resume.step == ChainStep::FinishPlacement)
        {
            return Err("C069 needs the placement that opened its after-work offer".into());
        }
        match answer["confirmed"].as_bool() {
            Some(false) => Ok(()),
            Some(true) => {
                let fields: Vec<usize> = serde_json::from_value(answer["fields"].clone())
                    .map_err(|_| "C069 needs a list of fields to convert")?;
                self.convert_c069_fields(
                    pending.player,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    &fields,
                )
            }
            None => Err("accept or decline the C069 offer".into()),
        }
    }

    /// Offers for the harvest pause at `stage`, one per owner with a field to
    /// convert. C108 居候 skips the owner's feeding and breeding phases, so
    /// those windows do not exist for them.
    pub(crate) fn c069_harvest_offers(&self, stage: HarvestSubStage) -> Vec<QueuedHarvestOffer> {
        let Some(window) = harvest_window(stage) else {
            return Vec::new();
        };
        self.public
            .players
            .iter()
            .filter(|player| {
                !player.c108_next_harvest_skip.armed
                    && !self.c069_fields(player.id, window).is_empty()
            })
            .map(|player| QueuedHarvestOffer {
                offer: HarvestDecisionOffer {
                    offer_id: format!("{CARD}:{}:{stage:?}:{}", self.public.round, player.id),
                    card_id: CARD.to_owned(),
                    player: player.id,
                    stage,
                    discard_down_to: vec![],
                    follow_up: Some(HarvestFollowUpAction::Custom(OFFER.to_owned())),
                    optional: true,
                },
                follow_up_choices: vec![],
            })
            .collect()
    }

    /// Open the before-feeding offers before a refreshed feeding plan is
    /// committed. C098 and Night School re-enter the harvest at this boundary
    /// instead of `run_harvest_from_stage`, so carry the chosen feeding plans
    /// and the remaining C069 offers through their existing HarvestReplan
    /// continuation rather than falling back to the frozen plans.
    pub(crate) fn pause_for_c069_replan(
        &mut self,
        first: QueuedHarvestOffer,
        remaining: Vec<QueuedHarvestOffer>,
        state: crate::harvest::HarvestReplanContinuation,
        feeding: &[crate::harvest::FeedingPlan],
    ) -> Result<Transition, String> {
        let decision_id = self.next_decision_id.max(1);
        self.next_decision_id = decision_id.checked_add(1).ok_or("decision ID overflow")?;
        let continuation = crate::harvest_window_and_adjacency::HarvestWindowContinuation {
            round: self.public.round,
            paused_stage: HarvestSubStage::FeedingPhaseBeforeFeed,
            remaining_offers: vec![],
            feeding: feeding.to_vec(),
            breeding: vec![],
            c063_field_cell: state.c063_field_cell().to_vec(),
            next_decision_id: self.next_decision_id,
        };
        let mut pending =
            build_harvest_window_pending_decision(self, &first, continuation, decision_id);
        pending.continuation = Continuation::HarvestReplan(Box::new(state));
        pending.context[REPLAN_FEEDING] =
            serde_json::to_value(feeding).map_err(|err| err.to_string())?;
        pending.context[REPLAN_OFFERS] =
            serde_json::to_value(remaining).map_err(|err| err.to_string())?;
        pending.state_hash_before = self.state_hash();
        self.pending = Some(pending.clone());
        Ok(Transition::Paused(Box::new(pending)))
    }

    /// The matching after-offer step for `pause_for_c069_replan`: carry the
    /// feeding plan through every owner's offer, then resume the original
    /// feeding replan exactly once.
    pub(crate) fn resume_c069_replan(
        &mut self,
        pending: &PendingDecision,
        state: crate::harvest::HarvestReplanContinuation,
    ) -> Result<Transition, String> {
        let mut remaining: Vec<QueuedHarvestOffer> =
            serde_json::from_value(pending.context[REPLAN_OFFERS].clone())
                .map_err(|err| format!("invalid C069 replan offers: {err}"))?;
        let plans: Vec<crate::harvest::FeedingPlan> =
            serde_json::from_value(pending.context[REPLAN_FEEDING].clone())
                .map_err(|err| format!("invalid C069 replan feeding plan: {err}"))?;
        if !remaining.is_empty() {
            let next = remaining.remove(0);
            return self.pause_for_c069_replan(next, remaining, state, &plans);
        }
        self.continue_harvest_replan(
            pending.player,
            state,
            &crate::pending::PendingResolution::HarvestFeedingPlans { plans },
        )
    }

    /// Answer to a harvest offer; `fields` are the farm cells to convert.
    pub(crate) fn resolve_c069_harvest_offer(
        &mut self,
        pending: &PendingDecision,
        offer: &HarvestDecisionOffer,
        choice: HarvestDecisionChoice,
        fields: &[usize],
    ) -> Result<(), String> {
        let is_current = offer.player == pending.player
            && (matches!(&pending.continuation, Continuation::HarvestWindow(paused)
                if paused.round == self.public.round && paused.paused_stage == offer.stage)
                || (pending.is_c069_replan_offer()
                    && matches!(&pending.continuation, Continuation::HarvestReplan(state)
                        if state.round() == self.public.round
                            && offer.stage == HarvestSubStage::FeedingPhaseBeforeFeed)));
        let window = harvest_window(offer.stage)
            .filter(|_| is_current)
            .ok_or("C069 needs the harvest pause that opened its offer")?;
        if choice == HarvestDecisionChoice::Decline {
            return Ok(());
        }
        self.convert_c069_fields(pending.player, window, fields)
    }

    /// Decline C069's open offers for a caller that cannot show them, and
    /// return where the game stands afterwards.
    pub(crate) fn pass_c069_offers(&mut self) -> Result<Transition, String> {
        while let Some(decline) = self
            .pending()
            .filter(|pending| pending.is_c069_offer())
            .and_then(PendingDecision::headless_default_resolution)
        {
            self.resolve_pending_and_resume(decline)?;
        }
        Ok(self.pending().map_or(Transition::Completed, |next| {
            Transition::Paused(Box::new(next.clone()))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_set_for_game, CardSet};
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction, Plant};
    use crate::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy, SimpleHarvestDetails};
    use crate::model::{Animal, Config, Observation, RoundCard, Space};
    use crate::pending::PendingResolution;
    use serde_json::json;

    const FIELD: usize = 2;
    const OTHER_FIELD: usize = 3;
    const ONE_VEGETABLE: Tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };

    fn config() -> Config {
        Config {
            players: 2,
            seed: 69,
            additional_action_space_enabled: false,
        }
    }

    /// Fourteen occupations, then fourteen minor improvements, all without
    /// effects: enough to deal two hands in which nothing else can act.
    fn fillers() -> Vec<CardDefinition> {
        let mut cards = Vec::new();
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for n in 0..14 {
                cards.push(CardDefinition {
                    use_limit: None,
                    id: format!("C069-{kind:?}-{n}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        cards
    }

    /// Round 1, seat 0 to move, with C069 and `others` already in play.
    fn game_with(others: &[&str]) -> Game {
        let catalog = card_set_for_game(2, true);
        let mut definitions = fillers();
        definitions.push(card_definition());
        for id in others {
            definitions.push(catalog.definition(id).expect("registered card").clone());
        }
        let mut game = Game::with_cards(config(), CardSet { definitions }).expect("deal");
        let in_play = |id: &String| id == CARD || others.contains(&id.as_str());
        for hand in &mut game.cards.hands {
            hand.retain(|id| !in_play(id));
        }
        game.cards.undealt.retain(|id| !in_play(id));
        let owner = &mut game.public.players[0];
        owner.played_cards.push(CARD.to_owned());
        for id in others {
            owner.played_cards.push((*id).to_owned());
        }
        game.public.start_player = 0;
        game.public.active_player = 0;
        game
    }

    /// Round 4, seat 0 about to place the last worker before the harvest.
    fn before_last_worker() -> Game {
        before_last_worker_with(&[])
    }

    fn before_last_worker_with(others: &[&str]) -> Game {
        let mut game = game_with(others);
        game.public.round = 4;
        for _ in 0..3 {
            let card = game.hidden_round_deck.pop().expect("round card");
            game.public.revealed.push(card);
        }
        game.public.start_player = 1;
        game.public.active_player = 1;
        for player in &mut game.public.players {
            player.supply.food = 10;
        }
        for space in [Space::DayLaborer, Space::Fishing, Space::ClayPit] {
            game.apply(simple(space)).expect("earlier placement");
        }
        assert!(game.will_harvest_after_work());
        assert_eq!(game.public.active_player, 0);
        game
    }

    fn plant(game: &mut Game, cell: usize, grain: u8) {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: grain,
        };
    }

    fn tile(game: &Game, cell: usize) -> Tile {
        game.public.players[0].farm[cell].tile
    }

    fn simple(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn free_action(field: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::FieldGrainToVegetable { field },
        }
    }

    fn confirm(confirmed: bool) -> PendingResolution {
        PendingResolution::Custom {
            payload: json!({ "confirmed": confirmed }),
        }
    }

    fn convert_after_work(fields: &[usize]) -> PendingResolution {
        PendingResolution::Custom {
            payload: json!({ "confirmed": true, "fields": fields }),
        }
    }

    fn convert_in_harvest(fields: &[usize]) -> PendingResolution {
        PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Accept,
            chosen_follow_up: None,
            sites: fields.to_vec(),
        }
    }

    fn decline_in_harvest() -> PendingResolution {
        PendingResolution::HarvestDecisionWindow {
            choice: HarvestDecisionChoice::Decline,
            chosen_follow_up: None,
            sites: vec![],
        }
    }

    fn paused(step: Result<Transition, String>) -> PendingDecision {
        match step.expect("legal step") {
            Transition::Paused(offer) => *offer,
            Transition::Completed => panic!("a decision should be open"),
        }
    }

    /// The stage of seat 0's own C069 harvest offer.
    fn harvest_stage(pending: &PendingDecision) -> HarvestSubStage {
        let PendingKind::HarvestDecisionWindow(window) = &pending.kind else {
            panic!("expected a harvest offer, got {:?}", pending.kind);
        };
        assert!(window.offer.is_c069_offer());
        assert_eq!(pending.player, 0);
        window.offer.stage
    }

    /// Replay the events between `before` and `after` as a loaded save does.
    /// A mismatch names the offending event, its recorded hashes and the
    /// hash the replay actually reached, so a divergence can be located from
    /// the CI log alone (local Rust builds are disabled for workers).
    fn assert_replays(before: &Game, after: &Game) {
        let mut replayed = before.clone();
        let events = &after.log.events;
        for index in before.log.events.len()..events.len() {
            let event = &events[index];
            if let Err(err) = replayed.apply_recorded_at(events, index, after.has_pending()) {
                panic!(
                    "recorded event {index} (kind {}) does not replay: {err}; \
                     recorded before {} recorded after {} replayed now {}; \
                     recorded pending {} replayed pending {}; differs at {}",
                    event.kind,
                    event.before,
                    event.after,
                    replayed.state_hash(),
                    pending_summary(after),
                    pending_summary(&replayed),
                    state_diff(after, &replayed)
                );
            }
        }
        assert_eq!(replayed.state_hash(), after.state_hash());
        assert_eq!(replayed.integrity_hash(), after.integrity_hash());
        assert_eq!(replayed.pending(), after.pending());
    }

    /// Name the recorded pause compactly so a replay divergence can be read
    /// from a CI log line.
    fn pending_summary(game: &Game) -> String {
        match game.pending() {
            None => "none".to_owned(),
            Some(pending) => {
                let kind: String = format!("{:?}", pending.kind).chars().take(160).collect();
                format!(
                    "id {} player {} context {} kind {kind}",
                    pending.id, pending.player, pending.context
                )
            }
        }
    }

    /// Name the first serialized fields where two states differ. Local Rust
    /// builds are disabled for workers, so the replay divergence has to be
    /// visible from the GitHub Actions log.
    fn state_diff(expected: &Game, actual: &Game) -> String {
        fn walk(
            path: &str,
            expected: &serde_json::Value,
            actual: &serde_json::Value,
            out: &mut Vec<String>,
        ) {
            match (expected, actual) {
                (serde_json::Value::Object(left), serde_json::Value::Object(right)) => {
                    for key in left
                        .keys()
                        .chain(right.keys().filter(|key| !left.contains_key(*key)))
                    {
                        let next = format!("{path}.{key}");
                        match (left.get(key), right.get(key)) {
                            (Some(a), Some(b)) => walk(&next, a, b, out),
                            (a, b) => out.push(format!("{next}: {a:?} != {b:?}")),
                        }
                    }
                }
                (serde_json::Value::Array(left), serde_json::Value::Array(right))
                    if left.len() == right.len() =>
                {
                    for (index, (a, b)) in left.iter().zip(right).enumerate() {
                        walk(&format!("{path}[{index}]"), a, b, out);
                    }
                }
                _ if expected == actual => {}
                _ => out.push(format!("{path}: {expected} != {actual}")),
            }
        }
        let expected = serde_json::to_value(expected).expect("recorded state serializes");
        let actual = serde_json::to_value(actual).expect("replayed state serializes");
        let mut differences = Vec::new();
        walk("", &expected, &actual, &mut differences);
        if differences.is_empty() {
            return "no serialized difference".to_owned();
        }
        let extra = differences.len().saturating_sub(16);
        differences.truncate(16);
        let joined = differences.join("; ");
        if extra > 0 {
            format!("{joined}; (+{extra} more differences)")
        } else {
            joined
        }
    }

    fn assert_free_action_refused(game: &mut Game, player: usize) {
        let before = game.save_json().expect("save");
        assert!(game.legal_anytime_actions(player).is_empty());
        assert!(game.apply_free(player, free_action(FIELD)).is_err());
        assert_eq!(game.save_json().expect("save"), before);
    }

    fn assert_answer_refused(game: &mut Game, answer: PendingResolution) {
        let before = game.save_json().expect("save");
        let label = format!("{answer:?}");
        assert!(game.resolve_pending_and_resume(answer).is_err(), "{label}");
        assert_eq!(game.save_json().expect("save"), before, "{label}");
    }

    #[test]
    fn definition_matches_the_card_and_declares_four_own_turn_windows() {
        assert!(card_set_for_game(2, false).definition(CARD).is_none());
        let set = card_set_for_game(2, true);
        let card = set.definition(CARD).expect("collected from per_card/");
        assert_eq!(card, &card_definition());
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                    AnytimeWindowKind::HarvestFeeding,
                    AnytimeWindowKind::HarvestBeforeBreeding,
                ],
                frequency: AnytimeFrequency::Unlimited,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::ReplaceFieldGrainWithVegetable {
                    grain_cost: 3,
                    vegetable_gain: 1,
                },
            })]
        );
    }

    // ---- the four windows -------------------------------------------------

    #[test]
    fn turn_start_window_converts_through_the_free_action() {
        let mut game = game_with(&[]);
        plant(&mut game, FIELD, 3);
        let before = game.clone();
        assert_eq!(game.legal_anytime_actions(0), vec![free_action(FIELD)]);
        game.apply_free(0, free_action(FIELD)).expect("turn start");
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, before.public.workers_placed);
        assert_eq!(
            game.public.players[0].supply,
            before.public.players[0].supply
        );
        assert_replays(&before, &game);
    }

    #[test]
    fn after_work_window_opens_before_the_turn_passes() {
        let mut game = game_with(&[]);
        plant(&mut game, FIELD, 3);
        let before = game.clone();
        let offer = paused(game.apply_with_decisions(simple(Space::DayLaborer)));
        assert!(offer.is_c069_after_work_offer());
        assert_eq!((offer.player, game.public.active_player), (0, 0));
        assert_replays(&before, &game);

        for (answer, expected) in [
            (confirm(false), THREE_GRAIN),
            (convert_after_work(&[FIELD]), ONE_VEGETABLE),
        ] {
            let mut answered = game.clone();
            assert_eq!(
                answered.resolve_pending_and_resume(answer),
                Ok(Transition::Completed)
            );
            assert_eq!(tile(&answered, FIELD), expected);
            assert_eq!(answered.public.active_player, 1);
            assert_eq!(answered.public.workers_placed, vec![1, 0]);
            assert_replays(&before, &answered);
        }
    }

    #[test]
    fn after_the_last_worker_the_conversion_comes_before_the_harvest() {
        let mut game = before_last_worker();
        plant(&mut game, FIELD, 3);
        let before = game.clone();
        let offer = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert!(offer.is_c069_after_work_offer());
        assert_eq!(game.public.round, 4);
        assert_eq!(
            game.resolve_pending_and_resume(convert_after_work(&[FIELD])),
            Ok(Transition::Completed)
        );
        // The field phase then harvested the vegetable instead of a grain.
        let owner = &game.public.players[0];
        assert_eq!((owner.supply.grain, owner.supply.vegetable), (0, 1));
        assert_eq!(
            tile(&game, FIELD),
            Tile::Field {
                crop: None,
                remaining: 0
            }
        );
        assert_eq!(game.public.round, 5);
        assert_replays(&before, &game);
    }

    #[test]
    fn before_feeding_window_opens_between_the_fields_and_the_meal() {
        let mut game = before_last_worker();
        plant(&mut game, FIELD, 4);
        let before = game.clone();
        let offer = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert_eq!(
            harvest_stage(&offer),
            HarvestSubStage::FeedingPhaseBeforeFeed
        );
        assert_eq!(tile(&game, FIELD), THREE_GRAIN);
        let unfed = game.public.players[0].supply.food;
        assert_replays(&before, &game);
        assert_eq!(
            game.resolve_pending_and_resume(convert_in_harvest(&[FIELD])),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        assert_eq!(game.public.players[0].supply.food, unfed - 4);
        assert_eq!(game.public.round, 5);
        assert_replays(&before, &game);
    }

    #[test]
    fn before_feeding_window_is_kept_when_c098_refreshes_the_feeding_plan() {
        let mut game = before_last_worker_with(&["C098"]);
        plant(&mut game, FIELD, 4);
        game.public.players[0].supply.wood = 1;
        let before = game.clone();
        let offer = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert!(matches!(
            &offer.kind,
            PendingKind::HarvestDecisionWindow(payload)
                if payload.offer.card_id == "C098"
                    && payload.offer.stage == HarvestSubStage::FieldPhaseAfterFields
        ));
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::HarvestBonusAndRefreshPlans {
                choice: HarvestDecisionChoice::Decline,
            }),
            Ok(Transition::Paused(_))
        ));
        assert!(matches!(
            game.pending().map(|pending| &pending.kind),
            Some(PendingKind::HarvestFeedingPlans)
        ));
        let feeding = vec![FeedingPlan::default(); game.public.players.len()];
        let offer = paused(game.resolve_pending_and_resume(
            PendingResolution::HarvestFeedingPlans {
                plans: feeding.clone(),
            },
        ));
        assert_eq!(
            harvest_stage(&offer),
            HarvestSubStage::FeedingPhaseBeforeFeed
        );
        assert_eq!(tile(&game, FIELD), THREE_GRAIN);
        assert!(matches!(
            game.resolve_pending_and_resume(convert_in_harvest(&[FIELD])),
            Ok(Transition::Paused(_))
        ));
        assert!(matches!(
            game.pending().map(|pending| &pending.kind),
            Some(PendingKind::HarvestBreedingPlans)
        ));
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(game.public.round, 4);
        let breeding = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        // The before-feeding answer converted the only 3-grain field, so the
        // before-breeding window has nothing to offer and the refreshed
        // breeding plans finish the harvest directly.
        assert_eq!(
            game.resolve_pending_and_resume(PendingResolution::HarvestBreedingPlans {
                plans: breeding
            }),
            Ok(Transition::Completed)
        );
        assert_eq!(game.public.round, 5);
        assert_replays(&before, &game);
    }

    #[test]
    fn before_breeding_window_opens_between_the_meal_and_the_births() {
        let mut game = before_last_worker();
        plant(&mut game, FIELD, 4);
        // Two sheep and room for one lamb.
        let owner = &mut game.public.players[0];
        owner.pet = Some(Animal::Sheep);
        owner.farm[13].stable = true;
        owner.farm[13].stable_animal = Some(Animal::Sheep);
        owner.farm[14].stable = true;
        let before = game.clone();
        paused(game.apply_with_decisions(simple(Space::Forest)));
        let unfed = game.public.players[0].supply.food;
        let offer = paused(game.resolve_pending_and_resume(decline_in_harvest()));
        assert_eq!(
            harvest_stage(&offer),
            HarvestSubStage::FeedingPhaseAfterFeed
        );
        assert_eq!(game.public.players[0].supply.food, unfed - 4);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 2);
        assert_eq!(
            game.resolve_pending_and_resume(convert_in_harvest(&[FIELD])),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        assert_eq!(game.public.players[0].animal_count(Animal::Sheep), 3);
        assert_eq!(game.public.round, 5);
        assert_replays(&before, &game);
    }

    // ---- refusals ---------------------------------------------------------

    #[test]
    fn the_opponents_turn_is_refused() {
        let mut game = game_with(&[]);
        plant(&mut game, FIELD, 3);
        game.public.active_player = 1;
        assert_free_action_refused(&mut game, 0);
        assert_free_action_refused(&mut game, 1);
        // The opponent's placement opens no window for the owner either.
        assert_eq!(
            game.apply_with_decisions(simple(Space::DayLaborer)),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), THREE_GRAIN);
    }

    #[test]
    fn an_open_decision_is_refused() {
        let mut game = game_with(&[]);
        plant(&mut game, FIELD, 3);
        let mut other = game.clone();
        other.pending = Some(PendingDecision::new(
            1,
            0,
            PendingKind::HarvestFeedingPlans,
            other.state_hash(),
            serde_json::Value::Null,
        ));
        assert_free_action_refused(&mut other, 0);
        // While C069's own offers are open, only their answer is accepted.
        paused(game.apply_with_decisions(simple(Space::DayLaborer)));
        assert_free_action_refused(&mut game, 0);

        let mut harvest = before_last_worker();
        plant(&mut harvest, FIELD, 4);
        paused(harvest.apply_with_decisions(simple(Space::Forest)));
        assert_free_action_refused(&mut harvest, 0);
    }

    #[test]
    fn only_a_field_with_exactly_three_grain_can_be_converted() {
        let mut game = game_with(&[]);
        // Decoys stay inside the legal stack caps (3 grain, 2 vegetables):
        // a 4-grain or 3-vegetable field cannot exist on a farm, and the
        // post-placement validator rejects the fixture before the placement
        // itself is checked.
        plant(&mut game, 1, 2);
        plant(&mut game, 2, 1);
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        assert!(game.legal_anytime_actions(0).is_empty());
        let before = game.save_json().expect("save");
        for cell in [1, 2, 3, 4, 15] {
            assert!(game.apply_free(0, free_action(cell)).is_err());
            assert_eq!(game.save_json().expect("save"), before);
        }
        assert_eq!(
            game.apply_with_decisions(simple(Space::DayLaborer)),
            Ok(Transition::Completed)
        );
    }

    #[test]
    fn a_refused_answer_leaves_the_offer_open() {
        let mut game = game_with(&[]);
        plant(&mut game, FIELD, 3);
        plant(&mut game, OTHER_FIELD, 2);
        paused(game.apply_with_decisions(simple(Space::DayLaborer)));
        for payload in [
            json!({}),
            json!({ "confirmed": true }),
            json!({ "confirmed": true, "fields": [] }),
            json!({ "confirmed": true, "fields": [OTHER_FIELD] }),
            json!({ "confirmed": true, "fields": [FIELD, OTHER_FIELD] }),
            json!({ "confirmed": true, "fields": [FIELD, FIELD] }),
            json!({ "confirmed": true, "fields": [99] }),
        ] {
            assert_answer_refused(&mut game, PendingResolution::Custom { payload });
        }

        let mut harvest = before_last_worker();
        plant(&mut harvest, FIELD, 4);
        plant(&mut harvest, OTHER_FIELD, 2);
        paused(harvest.apply_with_decisions(simple(Space::Forest)));
        for fields in [
            vec![],
            vec![OTHER_FIELD],
            vec![FIELD, OTHER_FIELD],
            vec![FIELD, FIELD],
            vec![99],
        ] {
            assert_answer_refused(&mut harvest, convert_in_harvest(&fields));
        }
    }

    // ---- neighbours -------------------------------------------------------

    #[test]
    fn one_answer_can_convert_several_fields() {
        let mut game = game_with(&[]);
        plant(&mut game, FIELD, 3);
        plant(&mut game, OTHER_FIELD, 3);
        let offer = paused(game.apply_with_decisions(simple(Space::DayLaborer)));
        let PendingKind::Custom { payload, .. } = &offer.kind else {
            panic!("expected the after-work offer, got {:?}", offer.kind);
        };
        assert_eq!(payload["fields"], json!([FIELD, OTHER_FIELD]));
        assert_eq!(
            game.resolve_pending_and_resume(convert_after_work(&[OTHER_FIELD, FIELD])),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        assert_eq!(tile(&game, OTHER_FIELD), ONE_VEGETABLE);
    }

    /// Eats grain before stored food, unlike the default policy.
    struct GrainFirst;
    impl HarvestDetailPolicy for GrainFirst {
        fn plan_feeding(&self, _: &Observation) -> FeedingPlan {
            let mut priorities = FeedSource::ALL.to_vec();
            priorities.sort_by_key(|source| *source != FeedSource::Grain);
            FeedingPlan {
                priorities,
                ..FeedingPlan::default()
            }
        }
    }

    #[test]
    fn automatic_play_is_not_stopped_and_keeps_its_feeding_policy() {
        let mut game = before_last_worker();
        plant(&mut game, FIELD, 4);
        plant(&mut game, OTHER_FIELD, 3);
        let before = game.clone();
        game.apply_with_harvest_policy(simple(Space::Forest), &GrainFirst)
            .expect("automatic play passes every window");
        assert!(!game.has_pending());
        assert_eq!(tile(&game, FIELD), THREE_GRAIN);
        // Each field gave one grain and the caller's policy ate both.
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.grain, 0);
        assert_eq!(owner.supply.food, before.public.players[0].supply.food - 2);
        // The placement and the two declined harvest offers are logged; the
        // after-work window left no trace, and the replay must not add one.
        assert_eq!(game.log.events.len(), before.log.events.len() + 3);
        assert_replays(&before, &game);
    }

    #[test]
    fn the_window_waits_for_an_earlier_card_decision() {
        let mut game = game_with(&["A056"]);
        plant(&mut game, FIELD, 3);
        let before = game.clone();
        let first = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert!(!first.is_c069_offer());
        // The paused state itself must replay, and so must the pause it holds.
        assert_replays(&before, &game);
        let second = paused(game.resolve_pending_and_resume(confirm(false)));
        assert!(second.is_c069_after_work_offer());
        assert_replays(&before, &game);
        assert_eq!(
            game.resolve_pending_and_resume(convert_after_work(&[FIELD])),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        // The placement is counted once although it was resumed twice.
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        assert_eq!(game.public.active_player, 1);
        assert_replays(&before, &game);

        let mut automatic = before.clone();
        automatic
            .apply(simple(Space::Forest))
            .expect("automatic play declines both");
        assert_eq!(tile(&automatic, FIELD), THREE_GRAIN);
        assert_eq!(automatic.public.workers_placed, vec![1, 0]);
        assert_replays(&before, &automatic);
    }

    /// Locates the replay divergence of
    /// `the_window_waits_for_an_earlier_card_decision`: the same Forest
    /// placement still pauses for A056's optional exchange, but C069 is not on
    /// the table, so its answer completes the placement without any C069
    /// offer. If this replays, the divergence needs C069's offer.
    #[test]
    fn an_earlier_card_decision_replays_without_c069() {
        let mut game = game_with(&["A056"]);
        game.public.players[0]
            .played_cards
            .retain(|id| id.as_str() != CARD);
        plant(&mut game, FIELD, 3);
        let before = game.clone();
        let first = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert!(!first.is_c069_offer());
        assert_eq!(
            game.resolve_pending_and_resume(confirm(false)),
            Ok(Transition::Completed)
        );
        assert_replays(&before, &game);
    }

    /// Locates the divergence with C069 on the table but no field holding
    /// exactly 3 grain: A056's answer completes the placement without opening
    /// C069's after-work offer.
    #[test]
    fn an_earlier_card_decision_replays_with_no_field_to_convert() {
        let mut game = game_with(&["A056"]);
        plant(&mut game, FIELD, 2);
        let before = game.clone();
        let first = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert!(!first.is_c069_offer());
        assert_eq!(
            game.resolve_pending_and_resume(confirm(false)),
            Ok(Transition::Completed)
        );
        assert_replays(&before, &game);
    }

    #[test]
    fn b094_asks_first_and_an_accepted_extra_person_keeps_the_turn_open() {
        let mut game = game_with(&["B094"]);
        if let Some(slot) = game
            .hidden_round_deck
            .iter()
            .position(|card| *card == RoundCard::Fencing)
        {
            std::mem::swap(
                &mut game.hidden_round_deck[slot],
                &mut game.public.revealed[0],
            );
        }
        game.public.players[0].supply.wood = 10;
        plant(&mut game, FIELD, 3);
        let before = game.clone();
        let first = paused(game.apply_with_decisions(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![4]],
            },
        }));
        assert!(first.is_stock_protector_offer());

        let mut accepted = game.clone();
        assert_eq!(
            accepted.resolve_pending_and_resume(confirm(true)),
            Ok(Transition::Completed)
        );
        assert_eq!(accepted.public.active_player, 0);
        assert_eq!(accepted.legal_anytime_actions(0), vec![free_action(FIELD)]);
        assert_replays(&before, &accepted);

        let second = paused(game.resolve_pending_and_resume(confirm(false)));
        assert!(second.is_c069_after_work_offer());
        assert_eq!(
            game.resolve_pending_and_resume(convert_after_work(&[FIELD])),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), ONE_VEGETABLE);
        assert_eq!(game.public.active_player, 1);
        assert_replays(&before, &game);
    }

    #[test]
    fn a_policy_move_that_answers_another_card_still_finishes() {
        let mut game = game_with(&["E122"]);
        plant(&mut game, FIELD, 3);
        let card_id = game.cards.hands[0]
            .iter()
            .find(|id| id.starts_with("C069-MinorImprovement"))
            .expect("a filler minor improvement")
            .clone();
        crate::policy::apply_policy_action(
            &mut game,
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor { card_id },
            },
            &SimpleHarvestDetails,
        )
        .expect("the policy chooses for E122 and passes on C069");
        assert!(!game.has_pending());
        assert_eq!(game.public.active_player, 1);
        assert_eq!(tile(&game, FIELD), THREE_GRAIN);
    }

    #[test]
    fn a_skipped_harvest_has_no_meal_or_breeding_window() {
        let mut game = before_last_worker();
        plant(&mut game, FIELD, 3);
        game.public.players[0].c108_next_harvest_skip.arm();
        let offer = paused(game.apply_with_decisions(simple(Space::Forest)));
        assert!(offer.is_c069_after_work_offer());
        assert_eq!(
            game.resolve_pending_and_resume(confirm(false)),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&game, FIELD), THREE_GRAIN);
        assert_eq!(game.public.round, 5);
    }

    #[test]
    fn a_save_with_the_older_definition_keeps_its_single_window() {
        let mut game = before_last_worker();
        plant(&mut game, FIELD, 4);
        plant(&mut game, OTHER_FIELD, 3);
        let mut set = (*game.card_set).clone();
        for card in &mut set.definitions {
            for effect in &mut card.effects {
                if let CardEffect::Anytime(spec) = effect {
                    spec.allowed_windows = vec![AnytimeWindowKind::OwnTurnBeforeWork];
                }
            }
        }
        game.card_set = std::sync::Arc::new(set);
        assert_eq!(
            game.legal_anytime_actions(0),
            vec![free_action(OTHER_FIELD)]
        );
        assert_eq!(
            game.apply_with_decisions(simple(Space::Forest)),
            Ok(Transition::Completed)
        );
    }

    /// Seat 0 plays C069 from hand and then reaches a field holding exactly
    /// 3 grain through recorded actions only: Grain Seeds for the seed,
    /// Farmland for the field, and the Grain Utilization sow in round 4 —
    /// that round space is always revealed by round 4 because its whole
    /// stage deals into rounds 1-4. Keeping every step a real placement lets
    /// the game be saved and loaded around the offer. Returns the Grain
    /// Utilization sow whose placement opens the offer.
    fn about_to_place() -> (Game, Action) {
        let hand = |seat: usize| -> Vec<String> {
            fillers()
                .chunks(7)
                .enumerate()
                .filter(|(chunk, _)| chunk % 2 == seat)
                .flat_map(|(_, cards)| cards.iter().map(|card| card.id.clone()))
                .collect()
        };
        let mut hands = vec![hand(0), hand(1)];
        hands[0][7] = CARD.to_owned();
        let mut definitions = fillers();
        definitions.push(card_definition());
        let set = CardSet { definitions };
        let mut game =
            Game::with_cards_and_hands_with_start_player(config(), set, hands, 0).expect("deal");
        for action in [
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            },
            simple(Space::DayLaborer),
            simple(Space::GrainSeeds),
            simple(Space::Forest),
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: FIELD },
            },
            simple(Space::Fishing),
            simple(Space::DayLaborer),
            simple(Space::ClayPit),
            simple(Space::Forest),
            simple(Space::ReedBank),
            simple(Space::Fishing),
            simple(Space::GrainSeeds),
        ] {
            game.apply(action).expect("scripted placement");
        }
        (
            game,
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: FIELD,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            },
        )
    }

    #[test]
    fn a_played_game_saves_and_loads_around_the_offer() {
        let (mut game, place) = about_to_place();
        let offer = paused(game.apply_with_decisions(place));
        assert!(offer.is_c069_after_work_offer());
        let mut loaded = Game::load_json(&game.save_json().expect("save")).expect("open offer");
        assert_eq!(loaded.pending(), game.pending());
        assert_eq!(
            loaded.resolve_pending_and_resume(convert_after_work(&[FIELD])),
            Ok(Transition::Completed)
        );
        assert_eq!(tile(&loaded, FIELD), ONE_VEGETABLE);
        assert_eq!(loaded.public.active_player, 1);
        let reloaded = Game::load_json(&loaded.save_json().expect("save")).expect("answer");
        assert_eq!(reloaded.state_hash(), loaded.state_hash());
    }
}
