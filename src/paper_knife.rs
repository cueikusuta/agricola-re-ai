//! A003 Paper Knife: owner-selected trio, followed by a recorded-domain draw.
//!
//! Keep the decision independent of deck and CPU RNG. The same game seed and
//! committed decision ID produce the same result during independent replay;
//! inspecting an offer, rejecting it, or permuting the selected IDs does not
//! consume or change the draw.

use crate::cards::{CardKind, CardSet};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct PaperKnifeOffer {
    eligible: BTreeSet<String>,
}

impl PaperKnifeOffer {
    pub(crate) fn from_hand(hand: &[String], cards: &CardSet) -> Self {
        Self {
            eligible: hand
                .iter()
                .filter(|id| {
                    cards
                        .definition(id)
                        .is_some_and(|definition| definition.kind == CardKind::Occupation)
                })
                .cloned()
                .collect(),
        }
    }

    pub(crate) fn eligible(&self) -> &BTreeSet<String> {
        &self.eligible
    }

    pub(crate) fn required(&self) -> usize {
        self.eligible.len().min(3)
    }

    pub(crate) fn draw(
        &self,
        selected: &[String],
        seed: u64,
        decision_id: u64,
    ) -> Result<Option<String>, String> {
        let choices: BTreeSet<_> = selected.iter().collect();
        if choices.len() != selected.len()
            || choices.len() != self.required()
            || !choices.iter().all(|id| self.eligible.contains(*id))
        {
            return Err("Paper Knife requires distinct offered occupations".into());
        }
        if choices.is_empty() {
            return Ok(None);
        }
        const PAPER_KNIFE: u64 = 0x4130_3033_5f44_5241;
        let mut rng = ChaCha8Rng::seed_from_u64(seed ^ decision_id.rotate_left(29) ^ PAPER_KNIFE);
        let index = rng.gen_range(0..choices.len());
        Ok(choices.into_iter().nth(index).cloned())
    }
}

use crate::model::{Game, Space};
use crate::pending::{Continuation, GainOption, PendingDecision, PendingKind};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
enum Stage {
    Choose {
        offer: PaperKnifeOffer,
    },
    Drawn {
        card: String,
        options: Vec<PlayOption>,
        printed_cost: Vec<(crate::model::Good, u32)>,
    },
}

#[derive(serde::Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
enum Answer {
    Select {
        cards: Vec<String>,
    },
    Play {
        play: bool,
        #[serde(default)]
        option: Option<usize>,
    },
}

pub(crate) fn worker_play_space(space: Option<Space>) -> bool {
    matches!(
        space,
        Some(
            Space::MeetingPlace
                | Space::MajorImprovement
                | Space::FamilyGrowthWithRoom
                | Space::ModestFamilyGrowth
                | Space::HouseRedevelopment
        )
    )
}

fn stage(pending: &PendingDecision) -> Option<Stage> {
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    if source_card != "A003" {
        return None;
    }
    serde_json::from_value(payload.clone()).ok()
}

pub(crate) fn is_child(pending: &PendingDecision) -> bool {
    matches!(stage(pending), Some(Stage::Drawn { .. }))
        || (pending.context["granted_paper_knife"] == true
            && matches!(stage(pending), Some(Stage::Choose { .. })))
        || (pending.context["paper_knife_gain"] == true
            && matches!(&pending.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122"))
}

fn build(
    owner: usize,
    stage: Stage,
    context: serde_json::Value,
) -> Result<PendingDecision, String> {
    Ok(PendingDecision::new(
        0,
        owner,
        PendingKind::Custom {
            source_card: "A003".into(),
            payload: serde_json::to_value(stage).map_err(|error| error.to_string())?,
        },
        String::new(),
        context,
    ))
}

pub(crate) fn start(
    game: &Game,
    owner: usize,
    card_index: usize,
) -> Result<PendingDecision, String> {
    let offer = PaperKnifeOffer::from_hand(&game.cards.hands[owner], &game.card_set);
    build(
        owner,
        Stage::Choose { offer },
        serde_json::json!({
            "card_index":card_index, "effect_index":0, "phase":"After",
        }),
    )
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PlayOption {
    Plain,
    DoubleSupply {
        index: usize,
        good: crate::model::Good,
    },
    FutureRound {
        round: u8,
    },
}

fn execute_occupation(
    game: &mut Game,
    owner: usize,
    card: &str,
    option: &PlayOption,
) -> Result<(), String> {
    use crate::engine::Detail;
    use crate::model::{
        RoundSpaceAction, RoundSpaceDelivery, RoundSpaceGrantedAction, RoundSpacePayload,
    };
    let ordinary = crate::model::CostSubstitutionPlan::default();
    match option {
        PlayOption::Plain => {
            game.play_occupation_with_fee(owner, card, None, 0, Some(&ordinary), None)?
        }
        PlayOption::DoubleSupply { index, .. } => {
            game.play_occupation_with_fee(owner, card, Some(*index), 0, Some(&ordinary), None)?;
        }
        PlayOption::FutureRound { round } => {
            game.execute_round_space_delivery(
                owner,
                RoundSpaceDelivery {
                    card_id: "A003".into(),
                    payload: RoundSpacePayload::Marker,
                    action: Some(RoundSpaceAction::ChooseAction {
                        options: vec![RoundSpaceGrantedAction::FreeOccupation],
                    }),
                },
                Some(&Detail::PlayOccupationWithRoundSpaces {
                    card_id: card.into(),
                    rounds: vec![*round],
                }),
            )?;
        }
    }
    if game.pending.is_some() {
        return Err("this occupation has a separate unsupported decision".into());
    }
    Ok(())
}

fn play_options(game: &Game, owner: usize, card: &str) -> Vec<PlayOption> {
    use crate::cards::CardEffect;
    let Some(definition) = game.card_set.definition(card) else {
        return Vec::new();
    };
    if definition.post_play != crate::cards::PostPlayDestination::PlayedArea
        || crate::cards::raw_card_cost_options(definition, game.public.round).len() != 1
    {
        return Vec::new();
    }
    let mut options = vec![PlayOption::Plain];
    for effect in &definition.effects {
        match effect {
            CardEffect::OnPlayDoubleChosenSupplyIfRoundAtMost { max_round, goods } => {
                if game.public.round <= *max_round {
                    options = goods
                        .iter()
                        .copied()
                        .enumerate()
                        .map(|(index, good)| PlayOption::DoubleSupply { index, good })
                        .collect();
                }
            }
            CardEffect::OnPlayPlaceFoodOnChosenFutureRound => {
                if game.public.round < 14 {
                    options = (game.public.round + 1..=14)
                        .map(|round| PlayOption::FutureRound { round })
                        .collect();
                }
            }
            CardEffect::OnPlayPlaceOnRoundSpaces { targets, .. }
                if !matches!(
                    targets,
                    crate::cards::RoundSpaceTargets::ChooseOffsets { .. }
                        | crate::cards::RoundSpaceTargets::ChooseConsecutive { .. }
                        | crate::cards::RoundSpaceTargets::ChooseFutureOdd { .. }
                ) => {}
            CardEffect::Prerequisite { .. }
            | CardEffect::OnPlayGain { .. }
            | CardEffect::OnPlayPlaceOnCard { .. }
            | CardEffect::OnPlayGainIfHouse { .. }
            | CardEffect::OnPlayGainIfRemainingRounds { .. }
            | CardEffect::OnPlayGainIfOnlyOwnerWithRooms { .. }
            | CardEffect::OnPlayGainPerImprovementPlayed { .. }
            | CardEffect::OnPlayGainPerCount { .. }
            | CardEffect::OnPlayGainPerOtherOccupationIfFirstOwn { .. }
            | CardEffect::EndGameBonus { .. }
            | CardEffect::StartRoundGain { .. }
            | CardEffect::StartRoundCollectOwnRoundSpace
            | CardEffect::Passive { .. } => {}
            effect => {
                // Future trigger metadata is not a gameplay change at play
                // time. Keep it on the actual acquired card; only exclude
                // effects needing an as-yet unimplemented on-play decision.
                let tag = crate::card_effect_meta::meta(effect).tag;
                if ![
                    "after_",
                    "start_round",
                    "round_end",
                    "before_worker",
                    "work_phase_end",
                    "returning_home",
                    "anytime",
                    "end_game",
                ]
                .iter()
                .any(|prefix| tag.starts_with(*prefix))
                {
                    return Vec::new();
                }
            }
        }
    }
    options
        .retain(|option| execute_occupation(&mut game.search_clone(), owner, card, option).is_ok());
    options
}

fn stamp_child(
    game: &mut Game,
    parent: &PendingDecision,
    mut child: PendingDecision,
) -> Result<(), String> {
    if game.pending.is_some() {
        return Err("Paper Knife cannot replace another held decision".into());
    }
    child.id = game.next_decision_id;
    game.next_decision_id = child.id.checked_add(1).ok_or("decision ID overflow")?;
    child.state_hash_before = game.state_hash();
    child.continuation = parent.continuation.clone();
    game.pending = Some(child);
    Ok(())
}

pub(crate) fn enable_granted(game: &mut Game, parent: &PendingDecision) -> Result<(), String> {
    let owner = parent.player;
    let card_index = game.public.players[owner]
        .played_cards
        .iter()
        .position(|id| id == "A003")
        .ok_or("missing played Paper Knife")?;
    let mut child = start(game, owner, card_index)?;
    child.context["granted_paper_knife"] = serde_json::Value::Bool(true);
    stamp_child(game, parent, child)
}

fn finish(game: &mut Game, parent: &PendingDecision) -> Result<(), String> {
    let owner = parent.player;
    let mut ctx = crate::card_zones::CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        owner,
        "A003",
        game.public.round,
        None,
    )
    .map_err(|error| error.to_string())?;
    // A003 was a played improvement even though its destination is the
    // neighbour's hand. The generic new-card scan can no longer see it.
    let gain = game.public.players[owner]
        .played_cards
        .iter()
        .find(|id| id.as_str() == "E122")
        .and_then(|id| game.card_set.definition(id))
        .and_then(|definition| {
            definition.effects.iter().find_map(|effect| match effect {
                crate::cards::CardEffect::AfterImprovementChooseGain { options } => Some(options),
                _ => None,
            })
        })
        .map(|options| {
            options
                .iter()
                .map(|&(good, amount)| GainOption { good, amount })
                .collect()
        });
    if let Some(options) = gain {
        let child = PendingDecision::new(
            0,
            owner,
            PendingKind::ChooseGain {
                source_card: "E122".into(),
                options,
            },
            String::new(),
            serde_json::json!({"paper_knife_gain":true}),
        );
        stamp_child(game, parent, child)?;
    }
    Ok(())
}

pub(crate) fn answer(
    game: &mut Game,
    pending: &PendingDecision,
    payload: &serde_json::Value,
) -> Result<(), String> {
    let owner = pending.player;
    if !matches!(&pending.continuation, Continuation::PostWork { player, resume, .. }
        if *player == owner && (resume.step == crate::pending::ChainStep::AfterCardPlay
            || pending.context["granted_paper_knife"] == true))
        || !game.public.players[owner]
            .played_cards
            .iter()
            .any(|id| id == "A003")
    {
        return Err("Paper Knife requires its committed minor improvement action".into());
    }
    let answer = serde_json::from_value::<Answer>(payload.clone()).map_err(|e| e.to_string())?;
    match (stage(pending), answer) {
        (Some(Stage::Choose { offer }), Answer::Select { cards }) => {
            if offer != PaperKnifeOffer::from_hand(&game.cards.hands[owner], &game.card_set) {
                return Err("Paper Knife hand no longer matches its offer".into());
            }
            let Some(card) = offer.draw(&cards, game.config.seed, pending.id)? else {
                return finish(game, pending);
            };
            let options = play_options(game, owner, &card);
            let printed_cost = game
                .card_set
                .definition(&card)
                .ok_or("unknown drawn occupation")?
                .cost
                .clone();
            let child = build(
                owner,
                Stage::Drawn {
                    card,
                    options,
                    printed_cost,
                },
                pending.context.clone(),
            )?;
            stamp_child(game, pending, child)
        }
        (Some(Stage::Drawn { card, options, .. }), Answer::Play { play, option }) => {
            if play {
                let chosen = match option {
                    Some(index) => options.get(index),
                    None if options.as_slice() == [PlayOption::Plain] => options.first(),
                    None => None,
                }
                .ok_or("choose an offered option for the drawn occupation")?;
                if !play_options(game, owner, &card).contains(chosen) {
                    return Err("the drawn occupation payment or choice is no longer legal".into());
                }
                execute_occupation(game, owner, &card, chosen)?;
            } else if option.is_some() {
                return Err(
                    "do not select a play option when leaving the occupation in hand".into(),
                );
            }
            finish(game, pending)
        }
        _ => Err("answer does not match the current Paper Knife choice".into()),
    }
}

pub(crate) fn cpu_child_default(
    pending: &PendingDecision,
) -> Option<crate::pending::PendingResolution> {
    if pending.player != 0 && is_child(pending) {
        pending.headless_default_resolution()
    } else {
        None
    }
}

pub(crate) fn default_answer(pending: &PendingDecision) -> Option<serde_json::Value> {
    match stage(pending)? {
        Stage::Choose { offer } => Some(serde_json::json!({
            "answer":"select","cards":offer.eligible().iter().take(offer.required()).collect::<Vec<_>>(),
        })),
        Stage::Drawn { options, .. } => Some(serde_json::json!({
            "answer":"play","play":!options.is_empty(),"option":(!options.is_empty()).then_some(0),
        })),
    }
}

/// The existing improvement grant's real offer, when the owner's hand
/// can lead into Paper Knife. An order choice must resolve before purchase.
pub(crate) fn web_sequence_offer(
    game: &Game,
    pending: &PendingDecision,
) -> Option<serde_json::Value> {
    if let Some(offer) = web_offer(pending) {
        return Some(offer);
    }
    let Continuation::PostWork { player, .. } = &pending.continuation else {
        return None;
    };
    if *player != pending.player
        || !game
            .cards
            .hands
            .get(pending.player)?
            .iter()
            .any(|id| id == "A003")
    {
        return None;
    }
    match &pending.kind {
        PendingKind::MajorOrMinorImprovementAction {
            source_card,
            options,
            declinable,
            ..
        } if options.iter().any(|option| {
            matches!(option,
                crate::pending::MajorOrMinorOption::Minor { card_id, .. } if card_id == "A003")
        }) =>
        {
            Some(serde_json::json!({
                "type":"a003_granted_purchase", "decision_id":pending.id, "player":pending.player,
                "source_card":source_card, "options":options, "declinable":declinable,
            }))
        }
        PendingKind::ChooseTriggerOrder { triggers, .. }
            if triggers.iter().any(|(id, _, _)| id == "A095") =>
        {
            Some(serde_json::json!({
                "type":"a003_grant_order", "decision_id":pending.id, "player":pending.player,
                "cards":triggers.iter().map(|(id, _, _)| id).collect::<Vec<_>>(),
            }))
        }
        _ => None,
    }
}

/// An optional Fishing sibling already declined by ordinary Web's
/// deterministic path. Never advance an unrelated decision automatically.
pub(crate) fn fishing_sibling_default(
    pending: &PendingDecision,
) -> Option<crate::pending::PendingResolution> {
    if pending.context.get("ordered_effects").is_none()
        || !matches!(&pending.continuation, Continuation::PostWork { completion, .. }
            if completion.action.space == Space::Fishing)
        || !matches!(&pending.kind, PendingKind::Custom { source_card, .. }
            if matches!(source_card.as_str(), "A138" | "B060" | "E166"))
    {
        return None;
    }
    pending.headless_default_resolution().filter(|answer| {
        matches!(answer,
        crate::pending::PendingResolution::Custom { payload } if payload["confirmed"] == false)
    })
}

pub(crate) fn web_offer(pending: &PendingDecision) -> Option<serde_json::Value> {
    if pending.context["paper_knife_gain"] == true {
        if let PendingKind::ChooseGain { options, .. } = &pending.kind {
            return Some(serde_json::json!({
                "type":"a003_gain","player":pending.player,"decision_id":pending.id,"options":options,
            }));
        }
    }
    match stage(pending)? {
        Stage::Choose { offer } => Some(serde_json::json!({
            "type":"a003_select","player":pending.player,"decision_id":pending.id,
            "eligible":offer.eligible(),"count":offer.required(),
        })),
        Stage::Drawn {
            card,
            options,
            printed_cost,
        } => Some(serde_json::json!({
            "type":"a003_drawn","player":pending.player,"decision_id":pending.id,
            "card":card,"may_play":!options.is_empty(),"options":options,"printed_cost":printed_cost,
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(ids: &[&str]) -> PaperKnifeOffer {
        PaperKnifeOffer {
            eligible: ids.iter().map(|id| (*id).to_owned()).collect(),
        }
    }

    #[test]
    fn a003_draw_requires_a_distinct_subset_and_is_not_a_sorted_first_pick() {
        let hand = offer(&["A001", "A002", "B001", "C001"]);
        let selected = ["A002", "B001", "C001"].map(str::to_owned);
        let reversed = ["C001", "B001", "A002"].map(str::to_owned);
        let duplicate = ["A002", "B001", "B001"].map(str::to_owned);
        let outside = ["A002", "B001", "D001"].map(str::to_owned);
        assert_eq!(hand.required(), 3);
        assert!(hand.draw(&duplicate, 3, 5).is_err());
        assert!(hand.draw(&outside, 3, 5).is_err());
        assert!(hand.draw(&selected[..2], 3, 5).is_err());
        let mut seen = BTreeSet::new();
        for seed in 1..=64 {
            let drawn = hand.draw(&selected, seed, 5).unwrap().unwrap();
            assert_eq!(hand.draw(&reversed, seed, 5).unwrap(), Some(drawn.clone()));
            assert!(selected.contains(&drawn));
            seen.insert(drawn);
        }
        assert_eq!(seen, selected.into_iter().collect());
    }

    #[test]
    fn a003_fewer_than_three_samples_all_held_occupations_and_empty_is_a_noop() {
        let cards = crate::cards::card_set_for_game(2, true);
        let occupation_ids: Vec<_> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .take(2)
            .map(|card| card.id.clone())
            .collect();
        let minor = cards
            .definitions
            .iter()
            .find(|card| card.kind == CardKind::MinorImprovement)
            .unwrap()
            .id
            .clone();
        let mut mixed = occupation_ids.clone();
        mixed.push(minor);
        let parsed = PaperKnifeOffer::from_hand(&mixed, &cards);
        assert_eq!(parsed.required(), 2);
        assert_eq!(parsed.eligible(), &occupation_ids.into_iter().collect());
        let hand = offer(&["A001", "B001"]);
        assert_eq!(hand.required(), 2);
        assert_eq!(hand.eligible().len(), 2);
        assert!(hand.draw(&["A001".to_owned()], 13, 1).is_err());
        assert!(hand
            .draw(&["A001".to_owned(), "B001".to_owned()], 13, 1)
            .unwrap()
            .is_some());
        assert_eq!(offer(&[]).draw(&[], 13, 1).unwrap(), None);
    }
}
