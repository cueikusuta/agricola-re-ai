//! `on_play` immediate real game actions for A139 / D002 / D003 (Issue #499).
//!
//! Provides rule-validated query and execution primitives for cards whose
//! `on_play` effect immediately grants a real game action rather than a
//! synthetic shortcut:
//! - **A139 窪地のみはり / Hollow Warden**: immediate Major Improvement action
//!   restricted to a Fireplace (`Fireplace2` or `Fireplace3`).
//! - **D002 住居計画 / Dwelling Plan**: immediate Renovation action following
//!   standard upgrade order (`Wood -> Clay -> Stone`), discounts, and card
//!   modifiers.
//! - **D003 あぜの溝 / Furrows**: immediate Sow action restricted to at most
//!   1 empty field, respecting crop supply, vegetable-only fields, and B115
//!   extra-crop rules.
//!
//! All execution paths delegate to the real engine helpers (`buy_improvement`,
//! `renovate_with_cost`, `sow`) and return structured [`OnPlayActionTrigger`]
//! records so callers can fire downstream card event triggers cleanly.

use serde::{Deserialize, Serialize};

use crate::card_zones::CardMoveCtx;
use crate::cards::{CardDefinition, CardEffect, PostPlayDestination, RenovateCost};
use crate::engine::{
    affordable, buy_major_for_on_play, can_buy_major_item, can_renovate_player_with_cost,
    renovate_player_with_cost, sow, Plant, PurchaseMode,
};
use crate::model::{Crop, Game, Good, House, Improvement, Player, Tile, FARM_CELLS};
use crate::pending::{ChainStep, Continuation, PendingKind, PendingResolution};

/// Filter restricting which Major Improvements may be built by an `on_play`
/// Major Improvement grant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MajorImprovementFilter {
    /// Any Major Improvement currently in the market.
    Any,
    /// Only Fireplaces (`Fireplace2` or `Fireplace3`), used by A139.
    FireplaceOnly,
    /// Explicit allow-list of Major Improvements.
    Specific { allowed: Vec<Improvement> },
}

impl MajorImprovementFilter {
    /// Returns `true` if `improvement` satisfies this filter.
    pub fn matches(&self, improvement: Improvement) -> bool {
        match self {
            Self::Any => true,
            Self::FireplaceOnly => {
                matches!(
                    improvement,
                    Improvement::Fireplace2 | Improvement::Fireplace3
                )
            }
            Self::Specific { allowed } => allowed.contains(&improvement),
        }
    }
}

/// Specification for an immediate `on_play` Major Improvement action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayMajorGrant {
    pub source_card_id: String,
    pub filter: MajorImprovementFilter,
    pub optional: bool,
    pub allow_hearth_exchange: bool,
}

impl OnPlayMajorGrant {
    /// Canonical grant for A139 窪地のみはり (Hollow Warden):
    /// immediately take a Major Improvement action restricted to a Fireplace.
    pub fn hollow_warden_a139() -> Self {
        Self {
            source_card_id: "A139".to_string(),
            filter: MajorImprovementFilter::FireplaceOnly,
            optional: false,
            allow_hearth_exchange: false,
        }
    }
}

/// Specification for an immediate `on_play` Renovation action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayRenovationGrant {
    pub source_card_id: String,
    pub cost: RenovateCost,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_house: Option<House>,
    pub optional: bool,
}

impl OnPlayRenovationGrant {
    /// Canonical grant for D002 住居計画 (Dwelling Plan):
    /// immediately take a normal Renovation action.
    pub fn dwelling_plan_d002() -> Self {
        Self {
            source_card_id: "D002".to_string(),
            cost: RenovateCost::Normal,
            target_house: None,
            optional: true,
        }
    }
}

/// This is the pass-left variant of the existing optional renovation effect.
pub(crate) fn is_dwelling_plan(card: &CardDefinition) -> bool {
    card.id == "D002"
        && card.post_play == PostPlayDestination::LeftNeighborHand
        && matches!(
            card.effects.as_slice(),
            [CardEffect::OnPlayRenovate {
                cost: RenovateCost::Normal,
                optional: true,
                target_house: None,
            }]
        )
}

pub(crate) fn can_defer_dwelling_plan(
    card: &CardDefinition,
    player: &Player,
    set: &crate::cards::CardSet,
) -> bool {
    is_dwelling_plan(card)
        && crate::engine::renovation_offer(player, set, &card.id, RenovateCost::Normal, None)
            .is_some()
}

/// Finish the optional effect, then use the shared zone move for traveling cards.
/// Callers run this on a transactional game or a discarded preview clone.
fn finish_optional_renovation_travel(
    game: &mut Game,
    player: usize,
    source_card: &str,
    choice: &PendingResolution,
) -> Result<(), String> {
    crate::engine::settle_renovation_decision_with_e123_stack(
        &mut game.public.players[player],
        &game.card_set,
        RenovateCost::Normal,
        None,
        choice,
        &mut game.public.card_stacks,
    )?;
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        source_card,
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

pub(crate) fn finish_dwelling_plan(
    game: &mut Game,
    player: usize,
    choice: &PendingResolution,
) -> Result<(), String> {
    finish_optional_renovation_travel(game, player, "D002", choice)
}

pub(crate) fn finish_b001_upscale_lifestyle(
    game: &mut Game,
    player: usize,
    choice: &PendingResolution,
) -> Result<(), String> {
    finish_optional_renovation_travel(game, player, "B001", choice)
}

pub(crate) fn is_dwelling_plan_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    pending.player == player
        && game.public.active_player == player
        && matches!(&pending.kind, PendingKind::Renovate {
            source_card, cost: RenovateCost::Normal, target_house: None,
        }|PendingKind::RenovationPayment{
            source_card, cost: RenovateCost::Normal, target_house: None,..
        } if source_card == "D002")
        && matches!(&pending.continuation, Continuation::PostWork { player: owner, resume, .. }
            if *owner == player && resume.step == ChainStep::AfterCardPlay)
        && game
            .card_set
            .definition("D002")
            .is_some_and(is_dwelling_plan)
}

fn has_dwelling_plan_grant(game: &Game, player: usize, grant: &OnPlayRealActionGrant) -> bool {
    matches!(grant, OnPlayRealActionGrant::Renovation(g)
        if *g == OnPlayRenovationGrant::dwelling_plan_d002())
        && game
            .pending()
            .is_some_and(|pending| is_dwelling_plan_pending(game, pending, player))
}

fn hollow_warden_pending_options<'a>(
    game: &'a Game,
    player: usize,
    grant: &OnPlayRealActionGrant,
) -> Option<&'a [crate::pending::ImprovementOption]> {
    if !matches!(grant, OnPlayRealActionGrant::MajorImprovement(g)
        if *g == OnPlayMajorGrant::hollow_warden_a139())
    {
        return None;
    }
    hollow_warden_work_options(game, player)
}

pub(crate) fn hollow_warden_work_options(
    game: &Game,
    player: usize,
) -> Option<&[crate::pending::ImprovementOption]> {
    let pending = game.pending()?;
    if pending.player != player
        || game.public.active_player != player
        || !matches!(&pending.continuation, Continuation::PostWork { player: owner, resume, .. }
            if *owner == player && resume.step == ChainStep::AfterCardPlay)
    {
        return None;
    }
    match &pending.kind {
        PendingKind::ImprovementAction {
            source_card,
            available_improvements,
            ..
        } if source_card == "A139" => Some(available_improvements),
        _ => None,
    }
}

/// Specification for an immediate `on_play` Sow action.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlaySowGrant {
    pub source_card_id: String,
    /// Maximum number of fields that may be sown (`Some(1)` for D003; `None` for unlimited).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fields: Option<usize>,
    pub optional: bool,
}

impl OnPlaySowGrant {
    /// Canonical grant for D003 あぜの溝 (Furrows):
    /// immediately sow at most 1 empty field.
    pub fn furrows_d003() -> Self {
        Self {
            source_card_id: "D003".to_string(),
            max_fields: Some(1),
            optional: true,
        }
    }
}

const SHELTER_SCOPE: crate::cards::StablePlacementScope =
    crate::cards::StablePlacementScope::OneCellPasture { pasture_size: 1 };

pub(crate) fn is_shelter(card: &CardDefinition) -> bool {
    card.id == "A001"
        && card.post_play == PostPlayDestination::LeftNeighborHand
        && matches!(
            card.effects.as_slice(),
            [CardEffect::OnPlayBuildStable {
                amount: 1,
                wood_cost: 0,
                scope: crate::cards::StablePlacementScope::OneCellPasture { pasture_size: 1 },
            }]
        )
}

pub(crate) fn shelter_work_space(space: crate::model::Space) -> bool {
    use crate::model::Space;
    matches!(
        space,
        Space::MeetingPlace
            | Space::MajorImprovement
            | Space::FamilyGrowthWithRoom
            | Space::ModestFamilyGrowth
    )
}

pub(crate) fn shelter_work_play(
    set: &crate::cards::CardSet,
    action: &crate::engine::Action,
) -> bool {
    shelter_work_space(action.space)
        && is_shelter_work_detail(&action.detail)
        && set.definition("A001").is_some_and(is_shelter)
}

fn is_shelter_work_detail(detail: &crate::engine::Detail) -> bool {
    use crate::engine::Detail;
    let detail = match detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        detail => detail,
    };
    matches!(
        detail,
        Detail::PlayMinor { card_id }
            | Detail::PlayMinorCostOption { card_id, .. }
            | Detail::GrowWithMinor { card_id }
            if card_id == "A001"
    )
}

pub(crate) fn shelter_work_offer(card: &CardDefinition, player: &Player) -> Option<Vec<usize>> {
    if !is_shelter(card) {
        return None;
    }
    let sites = crate::engine::free_stable_site_candidates(player, SHELTER_SCOPE);
    (!sites.is_empty()).then_some(sites)
}

/// C089 厩の親方 (Stable Master): the printed "when you play this card, you may
/// immediately build exactly 1 stable for 1 wood" is the owner's choice — the
/// card says 「〜できる」 and the printed card text is the primary source. The
/// play executor cannot pause (Issue #268 R2-P0-2), so the play dispatch
/// leaves the paid build unresolved and the post-work `AfterCardPlay` scan
/// offers it as a `PendingKind::BuildStable` decision the owner accepts
/// (choosing the site) or declines. Returns the printed wood cost of a
/// single paid on-play stable build, or `None` for the free on-play builds
/// (A001/C002/E001, wood_cost 0) that resolve deterministically inside the
/// play dispatch.
pub(crate) fn paid_on_play_stable_build_cost(card: &CardDefinition) -> Option<u32> {
    card.effects.iter().find_map(|effect| match effect {
        CardEffect::OnPlayBuildStable {
            amount: 1,
            wood_cost,
            ..
        } if *wood_cost > 0 => Some(*wood_cost),
        _ => None,
    })
}

/// The optional paid on-play stable offer (C089). Only raised when the owner
/// can pay the printed cost and at least one legal stable site remains, so a
/// declined-by-impossibility build never pauses the play.
pub(crate) fn paid_on_play_stable_offer(
    card: &CardDefinition,
    owner: &Player,
    space: crate::model::Space,
    card_index: usize,
    effect_index: usize,
) -> Option<crate::pending::PendingDecision> {
    let wood_cost = paid_on_play_stable_build_cost(card)?;
    if !matches!(
        card.effects.get(effect_index)?,
        CardEffect::OnPlayBuildStable { amount: 1, wood_cost: cost, .. } if *cost == wood_cost
    ) {
        return None;
    }
    if owner.supply.get(crate::model::Good::Wood) < wood_cost {
        return None;
    }
    // `stable_site_available` carries the ordinary placement rules: the farm
    // holds at most 4 stables, the cell is an empty farmyard or pasture cell,
    // and no stable stands there yet.
    let valid_sites: Vec<usize> = (0..crate::model::FARM_CELLS)
        .filter(|&cell| crate::engine::stable_site_available(owner, cell))
        .collect();
    if valid_sites.is_empty() {
        return None;
    }
    Some(crate::pending::PendingDecision::new(
        0,
        owner.id,
        PendingKind::BuildStable {
            source_card: card.id.clone(),
            valid_sites,
            wood_cost,
            trigger_space: space,
        },
        String::new(),
        serde_json::json!({
            "card_index": card_index,
            "effect_index": effect_index,
            "phase": "After",
        }),
    ))
}

pub(crate) fn post_play_offer(
    card: &CardDefinition,
    owner: &mut Player,
    space: crate::model::Space,
    card_index: usize,
    effect_index: usize,
) -> Option<crate::pending::PendingDecision> {
    if card.id == "C016" {
        return crate::cards::per_card_generated::c016::post_play_offer(
            card,
            owner,
            space,
            card_index,
            effect_index,
        );
    }
    if card.id == "E078"
        && matches!(
            card.effects.get(effect_index)?,
            CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::E078SleightOfHand,
            }
        )
    {
        let goods = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
        if goods.iter().all(|&good| owner.supply.get(good) == 0) {
            return None;
        }
        return Some(crate::pending::PendingDecision::new(
            0,
            owner.id,
            PendingKind::Custom {
                source_card: card.id.clone(),
                payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "E078",
                    "action": "building_resource_exchange",
                    "supply": owner.supply,
                }),
            },
            String::new(),
            serde_json::json!({
                "card_index": card_index,
                "effect_index": effect_index,
                "phase": "After",
            }),
        ));
    }
    if card.id == "E127"
        && matches!(
            card.effects.get(effect_index)?,
            CardEffect::OnPlayImmediateAction {
                kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::E127DiligentFarmerFreeRoom,
            }
        )
    {
        let sites = crate::on_play_immediate_batch_ops::e127_room_sites(owner);
        if sites.is_empty() {
            return None;
        }
        return Some(crate::pending::PendingDecision::new(
            0,
            owner.id,
            PendingKind::Custom {
                source_card: card.id.clone(),
                payload: serde_json::json!({
                    "type": "after_worker_optional",
                    "card": "E127",
                    "action": "optional_free_room",
                    "room_sites": sites,
                }),
            },
            String::new(),
            serde_json::json!({
                "card_index": card_index,
                "effect_index": effect_index,
                "phase": "After",
            }),
        ));
    }
    // C089 厩の親方: the printed optional paid stable build is offered here
    // (accept with a chosen site, or decline). The play dispatcher leaves it
    // unresolved for exactly this card family, so the first post-play scan and
    // the continuation after another decision both re-derive the same offer.
    if let Some(decision) = paid_on_play_stable_offer(card, owner, space, card_index, effect_index)
    {
        return Some(decision);
    }
    // C057 Crudite: the printed on-play purchase (3 food -> 1 vegetable) is
    // optional, so the play dispatcher leaves it unresolved and this scan
    // offers it exactly once as a spend-resource decision the owner may
    // decline. Both the first post-play scan and the continuation after
    // another decision must offer the same purchase. Other
    // `OnPlayExchangeGain` cards keep their unconditional-if-affordable
    // resolution and fall through to the shelter check below.
    if matches!(card.id.as_str(), "C057" | "C143") {
        if let CardEffect::OnPlayExchangeGain {
            give,
            give_amount,
            receive,
            receive_amount,
        } = card.effects.get(effect_index)?
        {
            if owner.supply.get(*give) < *give_amount {
                return None;
            }
            let option = crate::cards::ResolvedSpendOption {
                costs: vec![(*give, *give_amount)],
                gain_goods: vec![(*receive, *receive_amount)],
                gain_animal: None,
                gain_animals: Vec::new(),
                gain_points: 0,
                fence_cost: 0,
            };
            return Some(crate::pending::PendingDecision::new(
                0,
                owner.id,
                PendingKind::SpendResource {
                    source_card: card.id.clone(),
                    options: vec![option],
                    optional: true,
                },
                String::new(),
                serde_json::json!({"card_index":card_index,"effect_index":effect_index,"phase":"After"}),
            ));
        }
        return None;
    }
    if !shelter_work_space(space) || effect_index != 0 {
        return None;
    }
    let valid_sites = shelter_work_offer(card, owner)?;
    Some(crate::pending::PendingDecision::new(
        0,
        owner.id,
        PendingKind::BuildStable {
            source_card: card.id.clone(),
            valid_sites,
            wood_cost: 0,
            trigger_space: space,
        },
        String::new(),
        serde_json::json!({"card_index":card_index,"effect_index":effect_index,"phase":"After"}),
    ))
}

/// B003 密造酒 / B009 むち: interactive on-play choices. The play executor
/// cannot pause its Before phase, so the AfterCardPlay scan offers these
/// once the card's other play triggers have settled, and resumes after this
/// effect index when the owner answers.
pub fn b_deck_post_play_offer(
    card: &CardDefinition,
    card_set: &crate::cards::CardSet,
    hand: &[String],
    owner: &Player,
    round: u8,
    card_index: usize,
    effect_index: usize,
) -> Option<crate::pending::PendingDecision> {
    let context = serde_json::json!({
        "card_index": card_index,
        "effect_index": effect_index,
        "phase": "After",
    });
    match card.effects.get(effect_index)? {
        CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } if card.id == "B003" => {
            let mut occupations: Vec<String> = hand
                .iter()
                .filter(|id| {
                    card_set
                        .definition(id)
                        .is_some_and(|c| c.kind == crate::cards::CardKind::Occupation)
                })
                .cloned()
                .collect();
            occupations.sort();
            let chosen = occupations.first()?;
            let can_pay = card_set.definition(chosen).is_some_and(|occupation| {
                crate::cards::payer_before_card_cost(&card_set.definitions, occupation, owner, None)
                    .map(|payer| {
                        payer.supply.food >= *food_cost
                            && crate::on_play_immediate_batch_ops::mandatory_on_play_executable(
                                occupation,
                                payer.family,
                                payer.supply.food - *food_cost,
                                round,
                            )
                    })
                    .unwrap_or(false)
            });
            let payload = serde_json::json!({
                "type": "b003_moonshine",
                "occupation": chosen,
                "food_cost": food_cost,
                "can_pay": can_pay,
                "default": if can_pay { "pay" } else { "pass" },
            });
            Some(crate::pending::PendingDecision::new(
                0,
                owner.id,
                PendingKind::Custom {
                    source_card: "B003".to_owned(),
                    payload: payload.clone(),
                },
                String::new(),
                context,
            ))
        }
        CardEffect::OnPlayGainOrExchangeAnimal {
            gain_good,
            gain_amount,
            pay_good,
            pay_amount,
            animal,
        } if card.id == "B009" => {
            let can_exchange = owner.supply.get(*pay_good) >= *pay_amount;
            let payload = serde_json::json!({
                "type": "b009_choice",
                "gain_good": gain_good,
                "gain_amount": gain_amount,
                "pay_good": pay_good,
                "pay_amount": pay_amount,
                "animal": animal,
                "can_exchange": can_exchange,
                "default": if can_exchange { "exchange" } else { "gain" },
            });
            Some(crate::pending::PendingDecision::new(
                0,
                owner.id,
                PendingKind::Custom {
                    source_card: "B009".to_owned(),
                    payload: payload.clone(),
                },
                String::new(),
                context,
            ))
        }
        CardEffect::OnPlayImmediateAction {
            kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::B123RooferStonePerRoom,
        } if card.id == "B123" => {
            let rooms = owner.rooms() as u32;
            if rooms == 0 || owner.supply.get(Good::Food) < 1 {
                return None;
            }
            let payload = serde_json::json!({
                "type": "after_worker_optional",
                "card": "B123",
                "action": "optional_stone_per_room",
                "cost_good": "food",
                "cost_amount": 1,
                "receive_good": "stone",
                "receive_amount": rooms,
            });
            Some(crate::pending::PendingDecision::new(
                0,
                owner.id,
                PendingKind::Custom {
                    source_card: "B123".to_owned(),
                    payload,
                },
                String::new(),
                context,
            ))
        }
        CardEffect::OnPlayImmediateAction {
            kind: crate::on_play_immediate_batch_ops::ImmediateOnPlayKind::B127LotharioFamilyGrowth,
        } if card.id == "B127" => {
            if round < 5
                || owner.family >= 5
                || owner.supply.get(Good::Stone) < 1
                || owner.supply.get(Good::Grain) < 1
                || owner.supply.get(Good::Vegetable) < 1
                || owner.animal_count(crate::model::Animal::Sheep) == 0
            {
                return None;
            }
            let payload = serde_json::json!({
                "type": "after_worker_optional",
                "card": "B127",
                "action": "optional_family_growth",
                "cost_good": "stone",
                "cost_amount": 1,
                "round": round,
            });
            Some(crate::pending::PendingDecision::new(
                0,
                owner.id,
                PendingKind::Custom {
                    source_card: "B127".to_owned(),
                    payload,
                },
                String::new(),
                context,
            ))
        }
        _ => None,
    }
}

pub(crate) fn shelter_preceding_cottar(
    game: &Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    matches!(
        &pending.kind,
        PendingKind::ChooseGain { source_card, .. } if source_card == "E122"
    ) && matches!(
        &pending.continuation,
        Continuation::PostWork { player, resume, completion }
            if *player == pending.player
                && resume.step == ChainStep::AfterCardPlay
                && shelter_work_play(&game.card_set, &completion.action)
                && completion.previous_player.played_cards.iter().any(|id| id == "E122")
    )
}

pub(crate) fn shelter_pending_sites<'a>(
    game: &Game,
    pending: &'a crate::pending::PendingDecision,
) -> Option<&'a [usize]> {
    let PendingKind::BuildStable {
        source_card,
        valid_sites,
        wood_cost: 0,
        trigger_space,
    } = &pending.kind
    else {
        return None;
    };
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return None;
    };
    let owner = game.public.players.get(*player)?;
    // On a second pause the next active seat may already have been selected.
    // The recorded worker, not the display's active seat, owns this decision.
    if source_card != "A001"
        || *player != pending.player
        || resume.step != ChainStep::AfterCardPlay
        || completion.action.space != *trigger_space
        || !shelter_work_play(&game.card_set, &completion.action)
        || resume.after.effect_index != 0
        || resume.after.card_index < completion.previous_player.played_cards.len()
        || owner.played_cards.get(resume.after.card_index) != Some(source_card)
    {
        return None;
    }
    Some(valid_sites)
}

pub(crate) fn finish_shelter(
    game: &mut Game,
    player: usize,
    expected_sites: &[usize],
    choice: Option<usize>,
) -> Result<(), String> {
    let owner = &mut game.public.players[player];
    let current_sites = crate::engine::free_stable_site_candidates(owner, SHELTER_SCOPE);
    if current_sites.as_slice() != expected_sites {
        return Err("Shelter site list changed before resolution".into());
    }
    if let Some(choice) = choice {
        let &cell = expected_sites
            .get(choice)
            .ok_or("invalid Shelter site index")?;
        crate::engine::build_free_stable(owner, cell, 0)?;
    }
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "A001",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

pub(crate) fn is_furrows(card: &CardDefinition) -> bool {
    card.id == "D003"
        && card.post_play == PostPlayDestination::LeftNeighborHand
        && matches!(card.effects.as_slice(), [CardEffect::OnPlayFurrows])
}

pub(crate) fn can_defer_furrows(card: &CardDefinition, player: &Player) -> bool {
    is_furrows(card) && !legal_sow_targets(player).is_empty()
}

pub(crate) fn furrows_sow_options(player: &Player) -> Vec<Plant> {
    let mut options = Vec::new();
    for cell in legal_sow_targets(player) {
        for crop in [Crop::Grain, Crop::Vegetable] {
            for extra in [false, true] {
                if extra && player.extra_sow_crop_per_field == 0 {
                    continue;
                }
                let planting = Plant { cell, crop, extra };
                if sow(&mut player.clone(), std::slice::from_ref(&planting)).is_ok() {
                    options.push(planting);
                }
            }
        }
    }
    options
}

pub(crate) fn is_furrows_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    pending.player == player
        && game.public.active_player == player
        && matches!(pending.kind, PendingKind::FurrowsSow { .. })
        && matches!(&pending.continuation, Continuation::PostWork { player: owner, resume, .. }
            if *owner == player && resume.step == ChainStep::AfterCardPlay)
        && game
            .public
            .players
            .get(player)
            .is_some_and(|p| p.played_cards.iter().any(|id| id == "D003"))
        && game.card_set.definition("D003").is_some_and(is_furrows)
}

/// Use the normal crop payment, yield, and after-sow chain, then pass left.
/// An explicitly one-field action is never an unconditional sow.
pub(crate) fn finish_furrows(
    game: &mut Game,
    player: usize,
    planting: Option<&Plant>,
) -> Result<(), String> {
    if let Some(planting) = planting {
        let p = &mut game.public.players[player];
        let plantings = std::slice::from_ref(planting);
        sow(p, plantings)?;
        let payload = crate::sow_hooks::SowPayload::from_plantings(p, None, false, plantings, &[]);
        game.dispatch_after_sow_with_payload(player, payload)?;
    }
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "D003",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

pub(crate) fn is_d001(card: &CardDefinition) -> bool {
    card.id == "D001"
        && card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayPlowZigzagField))
        && (card.post_play == PostPlayDestination::LeftNeighborHand
            || card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft)))
}

/// The worker spaces whose ordinary minor-improvement play can pause to ask
/// the D001 owner which zigzag completion (if any) to plow. Granted plays on
/// other spaces keep the historical deterministic auto-plow in the resolver.
pub(crate) fn d001_work_space(space: Option<crate::model::Space>) -> bool {
    matches!(
        space,
        Some(
            crate::model::Space::MeetingPlace
                | crate::model::Space::MajorImprovement
                | crate::model::Space::FamilyGrowthWithRoom
                | crate::model::Space::ModestFamilyGrowth
        )
    )
}

/// D001 can defer pass-left only when a payable zigzag completion exists.
/// The payable check mirrors the previous immediate resolver: with C037 in
/// play an unaffordable completion was skipped and the card passed left, so
/// no (unpayable) choice is offered in that case.
pub(crate) fn can_defer_d001(card: &CardDefinition, player: &Player) -> bool {
    is_d001(card)
        && !crate::pass_left_special_ops::zigzag_plow_candidates(player).is_empty()
        && player.supply.food >= player.field_tile_food_cost_per_tile
}

pub(crate) fn is_d001_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    let Some(owner) = game.public.players.get(player) else {
        return false;
    };
    pending.player == player
        && game.public.active_player == player
        && matches!(
            &pending.kind,
            PendingKind::PlowFields {
                source_card,
                valid_sites,
                amount,
                trigger_space,
                once_per_game,
                cost,
            } if source_card == "D001"
                && *amount == 1
                && !*once_per_game
                && cost.is_none()
                && d001_work_space(Some(*trigger_space))
                && *valid_sites
                    == crate::pass_left_special_ops::zigzag_plow_candidates(owner)
        )
        && matches!(
            &pending.continuation,
            Continuation::PostWork {
                player: pause_player,
                resume,
                ..
            } if *pause_player == player && resume.step == ChainStep::AfterCardPlay
        )
        && owner.played_cards.iter().any(|id| id == "D001")
        && game.card_set.definition("D001").is_some_and(is_d001)
}

/// Plow the owner's chosen D001 completion (if any), then pass the card left.
pub(crate) fn finish_d001(
    game: &mut Game,
    player: usize,
    site: Option<usize>,
) -> Result<(), String> {
    if let Some(site) = site {
        crate::pass_left_special_ops::apply_d001_zigzag_plow_at(
            &mut game.public.players[player],
            site,
        )?;
    }
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "D001",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

pub(crate) fn is_e004(card: &CardDefinition) -> bool {
    card.id == "E004"
        && card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::OnPlayDiscardGrainFieldForWood { .. }))
        && (card.post_play == PostPlayDestination::LeftNeighborHand
            || card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft)))
}

/// The worker spaces whose ordinary minor-improvement play can pause to ask
/// the E004 owner which sown grain field to discard.
pub(crate) fn e004_work_space(space: Option<crate::model::Space>) -> bool {
    d001_work_space(space)
}

/// Candidate cells: the owner's own fields that currently hold grain.
pub(crate) fn e004_grain_cells(player: &Player) -> Vec<usize> {
    player
        .farm
        .iter()
        .enumerate()
        .filter_map(|(idx, cell)| match cell.tile {
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining,
            } if remaining >= 1 => Some(idx),
            _ => None,
        })
        .collect()
}

pub(crate) fn can_defer_e004(card: &CardDefinition, player: &Player) -> bool {
    is_e004(card) && !e004_grain_cells(player).is_empty()
}

pub(crate) fn is_e004_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    let Some(owner) = game.public.players.get(player) else {
        return false;
    };
    pending.player == player
        && game.public.active_player == player
        && matches!(
            &pending.kind,
            PendingKind::PlowFields {
                source_card,
                valid_sites,
                amount,
                trigger_space,
                once_per_game,
                cost,
            } if source_card == "E004"
                && *amount == 1
                && !*once_per_game
                && cost.is_none()
                && e004_work_space(Some(*trigger_space))
                && *valid_sites == e004_grain_cells(owner)
        )
        && matches!(
            &pending.continuation,
            Continuation::PostWork {
                player: pause_player,
                resume,
                ..
            } if *pause_player == player && resume.step == ChainStep::AfterCardPlay
        )
        && owner.played_cards.iter().any(|id| id == "E004")
        && game.card_set.definition("E004").is_some_and(is_e004)
}

/// Discard all grain from the owner's chosen E004 field, then pass the card left.
pub(crate) fn finish_e004(game: &mut Game, player: usize, site: usize) -> Result<(), String> {
    let wood_per_grain = game
        .card_set
        .definition("E004")
        .ok_or_else(|| "E004 definition is missing".to_owned())?
        .effects
        .iter()
        .find_map(|effect| match effect {
            CardEffect::OnPlayDiscardGrainFieldForWood { wood_per_grain } => Some(*wood_per_grain),
            _ => None,
        })
        .ok_or_else(|| "E004 discard effect is missing".to_owned())?;
    crate::pass_left_special_ops::apply_e004_lightning_strike_at(
        &mut game.public.players[player],
        site,
        wood_per_grain,
    )?;
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "E004",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

pub(crate) fn is_e005(card: &CardDefinition) -> bool {
    card.id == "E005"
        && card.effects.iter().any(|effect| {
            matches!(
                effect,
                CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { .. }
            )
        })
        && (card.post_play == PostPlayDestination::LeftNeighborHand
            || card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft)))
}

fn e005_count(card: &CardDefinition) -> Option<usize> {
    card.effects.iter().find_map(|effect| match effect {
        CardEffect::OnPlayTakeDistinctBuildingResourcesFromAccumulations { count } => {
            Some(usize::from(*count))
        }
        _ => None,
    })
}

pub(crate) fn e005_work_space(space: Option<crate::model::Space>) -> bool {
    d001_work_space(space)
}

/// The building-resource types with stock >= 1 on accumulation spaces, in a
/// deterministic order (the historical Stone > Reed > Clay > Wood priority).
pub fn e005_available_goods(
    accumulations: &std::collections::BTreeMap<crate::model::Space, u32>,
    players: usize,
) -> Vec<Good> {
    const PRIORITY: [Good; 4] = [Good::Stone, Good::Reed, Good::Clay, Good::Wood];
    PRIORITY
        .into_iter()
        .filter(|&good| {
            accumulations.iter().any(|(&space, &stock)| {
                stock >= 1
                    && space
                        .accumulation_for(players)
                        .is_some_and(|(space_good, _)| space_good == good)
            })
        })
        .collect()
}

/// True when E005 has more available building-resource types than its printed
/// count, so the owner must choose which `count` types to take. Independent
/// of the play route, so both ordinary worker plays and B131's granted play
/// share the same offer condition.
pub(crate) fn can_defer_e005_owner_choice(
    card: &CardDefinition,
    accumulations: &std::collections::BTreeMap<crate::model::Space, u32>,
    players: usize,
) -> bool {
    is_e005(card)
        && e005_count(card)
            .is_some_and(|count| e005_available_goods(accumulations, players).len() > count)
}

/// Pause only for an ordinary worker minor-improvement play when more types
/// are available than the printed count, so the owner chooses the pair.
/// With exactly `count` types the only legal combination resolves immediately.
pub(crate) fn can_defer_e005(
    card: &CardDefinition,
    accumulations: &std::collections::BTreeMap<crate::model::Space, u32>,
    players: usize,
    space: Option<crate::model::Space>,
) -> bool {
    e005_work_space(space) && can_defer_e005_owner_choice(card, accumulations, players)
}

pub(crate) fn is_e005_pending(
    game: &Game,
    pending: &crate::pending::PendingDecision,
    player: usize,
) -> bool {
    let Some(owner) = game.public.players.get(player) else {
        return false;
    };
    let Some(card) = game.card_set.definition("E005") else {
        return false;
    };
    if !is_e005(card) {
        return false;
    }
    let Some(count) = e005_count(card) else {
        return false;
    };
    let b131_child = pending.context.get("e005_b131_grant")
        == Some(&serde_json::Value::Bool(true))
        && owner.played_cards.iter().any(|id| id == "B131");
    pending.player == player
        && game.public.active_player == player
        && matches!(
            &pending.kind,
            PendingKind::NightLoot {
                source_card,
                available_goods,
                count: pending_count,
                trigger_space,
            } if source_card == "E005"
                && *pending_count as usize == count
                && (e005_work_space(Some(*trigger_space))
                    || (b131_child
                        && matches!(
                            *trigger_space,
                            crate::model::Space::Forest
                                | crate::model::Space::Copse
                                | crate::model::Space::Grove
                        )))
                && *available_goods
                    == e005_available_goods(
                        &game.public.accumulations,
                        game.public.players.len(),
                    )
        )
        && match &pending.continuation {
            Continuation::PostWork {
                player: pause_player,
                resume,
                ..
            } if *pause_player == player => {
                if b131_child {
                    resume.step == ChainStep::AfterWorker
                } else {
                    resume.step == ChainStep::AfterCardPlay
                }
            }
            _ => false,
        }
        && owner.played_cards.iter().any(|id| id == "E005")
}

/// Take the E005 owner's chosen distinct building resources, then pass left.
pub(crate) fn finish_e005(game: &mut Game, player: usize, goods: &[Good]) -> Result<(), String> {
    let count = game
        .card_set
        .definition("E005")
        .and_then(e005_count)
        .ok_or_else(|| "E005 definition is missing".to_owned())?;
    if goods.len() != count {
        return Err(format!(
            "E005 requires exactly {count} distinct building resources"
        ));
    }
    let offered = e005_available_goods(&game.public.accumulations, game.public.players.len());
    if goods.iter().any(|good| !offered.contains(good)) {
        return Err("E005 selection is not offered".into());
    }
    let players = game.public.players.len();
    let taken = crate::pass_left_special_ops::apply_e005_night_loot_selected(
        &mut game.public.players[player],
        &mut game.public.accumulations,
        players,
        goods,
        count,
    )?;
    for (space, _) in taken {
        if game.public.accumulations.get(&space) == Some(&0) {
            game.public.accumulations.remove(&space);
        }
    }
    let mut ctx = CardMoveCtx {
        cards: &mut game.cards,
        players: &mut game.public.players,
        improvement_market: &mut game.public.improvement_market,
    };
    crate::post_play_destination::resolve_post_play_destination(
        &mut ctx,
        &game.card_set,
        player,
        "E005",
        game.public.round,
        None,
    )
    .map(|_| ())
    .map_err(|err| err.to_string())
}

fn furrows_pending_options<'a>(
    game: &'a Game,
    player: usize,
    grant: &OnPlayRealActionGrant,
) -> Option<&'a [Plant]> {
    let pending = game.pending()?;
    if !matches!(grant, OnPlayRealActionGrant::Sow(g) if *g == OnPlaySowGrant::furrows_d003())
        || !is_furrows_pending(game, pending, player)
    {
        return None;
    }
    match &pending.kind {
        PendingKind::FurrowsSow { options } => Some(options),
        _ => None,
    }
}

/// Unified specification for immediate `on_play` real game actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OnPlayRealActionGrant {
    MajorImprovement(OnPlayMajorGrant),
    Renovation(OnPlayRenovationGrant),
    Sow(OnPlaySowGrant),
}

impl OnPlayRealActionGrant {
    /// Look up the canonical `on_play` real-action grant for a card ID.
    pub fn for_card(card_id: &str) -> Option<Self> {
        match card_id {
            "A139" => Some(Self::MajorImprovement(
                OnPlayMajorGrant::hollow_warden_a139(),
            )),
            "D002" => Some(Self::Renovation(OnPlayRenovationGrant::dwelling_plan_d002())),
            "D003" => Some(Self::Sow(OnPlaySowGrant::furrows_d003())),
            _ => None,
        }
    }

    /// Card ID that granted this action.
    pub fn source_card_id(&self) -> &str {
        match self {
            Self::MajorImprovement(g) => &g.source_card_id,
            Self::Renovation(g) => &g.source_card_id,
            Self::Sow(g) => &g.source_card_id,
        }
    }

    /// Returns `true` if the player may decline this grant even when executable.
    pub fn is_optional(&self) -> bool {
        match self {
            Self::MajorImprovement(g) => g.optional,
            Self::Renovation(g) => g.optional,
            Self::Sow(g) => g.optional,
        }
    }
}

/// Player decision for resolving an [`OnPlayRealActionGrant`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OnPlayRealActionChoice {
    /// Decline (or skip when no legal move exists) the granted action.
    Decline,
    /// Build a Major Improvement matching the grant's filter.
    BuildMajor {
        improvement: Improvement,
        mode: PurchaseMode,
    },
    /// Execute the granted Renovation action.
    Renovate,
    /// Execute the granted Sow action on the specified empty fields.
    Sow { plantings: Vec<Plant> },
}

/// Domain event emitted when an immediate `on_play` real action executes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OnPlayActionTrigger {
    MajorImprovementBuilt {
        player: usize,
        source_card_id: String,
        improvement: Improvement,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exchanged_fireplace: Option<Improvement>,
    },
    HouseRenovated {
        player: usize,
        source_card_id: String,
        from: House,
        to: House,
    },
    FieldsSown {
        player: usize,
        source_card_id: String,
        plantings: Vec<Plant>,
    },
}

/// Result of resolving an [`OnPlayRealActionGrant`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnPlayRealActionOutcome {
    pub source_card_id: String,
    pub executed: bool,
    pub triggers: Vec<OnPlayActionTrigger>,
}

/// Return all Major Improvements in `market` that `player` can legally build
/// under `grant`, preserving market order.
pub fn legal_major_improvements(
    player: &Player,
    market: &[Improvement],
    grant: &OnPlayMajorGrant,
) -> Vec<Improvement> {
    market
        .iter()
        .copied()
        .filter(|&imp| {
            if !grant.filter.matches(imp) {
                return false;
            }
            if grant.allow_hearth_exchange {
                can_buy_major_item(player, imp, market)
            } else {
                affordable(player, imp)
            }
        })
        .collect()
}

/// Check the house tier and payment only; authorization requires the game and pending grant.
pub fn can_execute_on_play_renovation(player: &Player, grant: &OnPlayRenovationGrant) -> bool {
    can_renovate_player_with_cost(player, grant.cost, grant.target_house)
}

/// Return all farm cell indices that are empty fields and can accept at least
/// one crop currently in `player.supply` (respecting B068 `vegetable_only_fields`).
pub fn legal_sow_targets(player: &Player) -> Vec<usize> {
    let has_grain = player.supply.grain > 0;
    let has_vegetable = player.supply.vegetable > 0;
    if !has_grain && !has_vegetable {
        return Vec::new();
    }
    player
        .farm
        .iter()
        .enumerate()
        .take(FARM_CELLS)
        .filter_map(|(cell, c)| {
            let is_empty_field = matches!(
                c.tile,
                Tile::Field {
                    crop: None,
                    remaining: 0
                }
            );
            if !is_empty_field {
                return None;
            }
            let can_plant_grain = has_grain && !player.vegetable_only_fields.contains(&cell);
            let can_plant_veg = has_vegetable;
            if can_plant_grain || can_plant_veg {
                Some(cell)
            } else {
                None
            }
        })
        .collect()
}

/// Returns `true` if `player` can legally sow at least one field under `grant`.
pub fn can_execute_on_play_sow(player: &Player, grant: &OnPlaySowGrant) -> bool {
    if grant.max_fields == Some(0) {
        return false;
    }
    !legal_sow_targets(player).is_empty()
}

/// Returns `true` if `player_id` has at least one legal execution for `grant`.
pub fn can_execute_on_play_grant(
    game: &Game,
    player_id: usize,
    grant: &OnPlayRealActionGrant,
) -> bool {
    let player = match game.public.players.get(player_id) {
        Some(p) => p,
        None => return false,
    };
    if grant.source_card_id() == "A139" {
        return hollow_warden_pending_options(game, player_id, grant)
            .is_some_and(|options| !options.is_empty());
    }
    if grant.source_card_id() == "D003" {
        return furrows_pending_options(game, player_id, grant)
            .is_some_and(|options| !options.is_empty());
    }
    if grant.source_card_id() == "D002" && !has_dwelling_plan_grant(game, player_id, grant) {
        return false;
    }
    match grant {
        OnPlayRealActionGrant::MajorImprovement(g) => {
            !legal_major_improvements(player, &game.public.improvement_market, g).is_empty()
        }
        OnPlayRealActionGrant::Renovation(g) => can_execute_on_play_renovation(player, g),
        OnPlayRealActionGrant::Sow(g) => can_execute_on_play_sow(player, g),
    }
}

/// Validate and execute (or decline) an immediate `on_play` real game action on
/// `game` for `player_id`.
///
/// All mutations are transactional: if validation or payment fails, `game` is
/// left unchanged and an `Err(String)` is returned.
pub fn execute_on_play_real_action(
    game: &mut Game,
    player_id: usize,
    grant: &OnPlayRealActionGrant,
    choice: OnPlayRealActionChoice,
) -> Result<OnPlayRealActionOutcome, String> {
    if player_id >= game.public.players.len() {
        return Err(format!("invalid player id {player_id}"));
    }
    let source_card_id = grant.source_card_id().to_string();
    if source_card_id == "A139" {
        let options = hollow_warden_pending_options(game, player_id, grant)
            .ok_or("A139 requires a pending Fireplace purchase for the active player")?;
        let OnPlayRealActionChoice::BuildMajor { improvement, mode } = choice else {
            return Err("A139 requires choosing an offered Fireplace".into());
        };
        if matches!(mode, PurchaseMode::Exchange(_) | PurchaseMode::ExchangeD025) {
            return Err("A139 does not authorize an improvement exchange".into());
        }
        let improvement_index = options
            .iter()
            .position(|option| option.improvement_id == improvement.id())
            .ok_or("A139 only authorizes an offered Fireplace")?;
        game.resolve_pending_and_resume(PendingResolution::ImprovementAction {
            improvement_index,
        })?;
        return Ok(OnPlayRealActionOutcome {
            source_card_id: source_card_id.clone(),
            executed: true,
            triggers: vec![OnPlayActionTrigger::MajorImprovementBuilt {
                player: player_id,
                source_card_id,
                improvement,
                exchanged_fireplace: None,
            }],
        });
    }
    if source_card_id == "D003" {
        let options = furrows_pending_options(game, player_id, grant)
            .ok_or("D003 requires a pending sow choice for the active player")?;
        let planting = match choice {
            OnPlayRealActionChoice::Decline => None,
            OnPlayRealActionChoice::Sow { mut plantings } if plantings.len() == 1 => {
                let planting = plantings.pop().expect("exactly one planting");
                if !options.contains(&planting) {
                    return Err("planting was not offered by Furrows".into());
                }
                Some(planting)
            }
            _ => return Err("D003 offers exactly one planting or decline".into()),
        };
        game.resolve_pending_and_resume(PendingResolution::FurrowsSow {
            planting: planting.clone(),
        })?;
        let executed = planting.is_some();
        let triggers = planting
            .map(|planting| OnPlayActionTrigger::FieldsSown {
                player: player_id,
                source_card_id: source_card_id.clone(),
                plantings: vec![planting],
            })
            .into_iter()
            .collect();
        return Ok(OnPlayRealActionOutcome {
            source_card_id,
            executed,
            triggers,
        });
    }
    if source_card_id == "D002" {
        if !has_dwelling_plan_grant(game, player_id, grant) {
            return Err("D002 requires a pending renovation for the active player".into());
        }
        let confirmed = match choice {
            OnPlayRealActionChoice::Renovate => true,
            OnPlayRealActionChoice::Decline => false,
            _ => return Err("D002 offers only a renovation or decline".into()),
        };
        let from = game.public.players[player_id].house;
        // Always use the same engine resolution as normal play, including the
        // continued worker action, renovation triggers, and replay event.
        game.resolve_pending_and_resume(PendingResolution::Renovate { confirmed })?;
        let triggers = if confirmed {
            vec![OnPlayActionTrigger::HouseRenovated {
                player: player_id,
                source_card_id: source_card_id.clone(),
                from,
                to: game.public.players[player_id].house,
            }]
        } else {
            Vec::new()
        };
        return Ok(OnPlayRealActionOutcome {
            source_card_id,
            executed: confirmed,
            triggers,
        });
    }

    match choice {
        OnPlayRealActionChoice::Decline => {
            if !grant.is_optional() && can_execute_on_play_grant(game, player_id, grant) {
                return Err(format!(
                    "on_play action from {source_card_id} is mandatory while legal"
                ));
            }
            Ok(OnPlayRealActionOutcome {
                source_card_id,
                executed: false,
                triggers: Vec::new(),
            })
        }
        OnPlayRealActionChoice::BuildMajor { improvement, mode } => {
            let major_grant = match grant {
                OnPlayRealActionGrant::MajorImprovement(g) => g,
                _ => return Err("grant does not authorize a major improvement action".into()),
            };
            if !major_grant.filter.matches(improvement) {
                return Err(format!(
                    "improvement {improvement:?} is not permitted by {source_card_id}"
                ));
            }
            if !major_grant.allow_hearth_exchange
                && matches!(mode, PurchaseMode::Exchange(_) | PurchaseMode::ExchangeD025)
            {
                return Err(format!(
                    "fireplace exchange is not permitted by {source_card_id}"
                ));
            }
            let effective_mode = if !major_grant.allow_hearth_exchange && mode == PurchaseMode::Auto
            {
                PurchaseMode::Pay
            } else {
                mode
            };
            let exchanged_fireplace =
                buy_major_for_on_play(game, player_id, improvement, effective_mode)?;
            Ok(OnPlayRealActionOutcome {
                source_card_id: source_card_id.clone(),
                executed: true,
                triggers: vec![OnPlayActionTrigger::MajorImprovementBuilt {
                    player: player_id,
                    source_card_id,
                    improvement,
                    exchanged_fireplace,
                }],
            })
        }
        OnPlayRealActionChoice::Renovate => {
            let reno_grant = match grant {
                OnPlayRealActionGrant::Renovation(g) => g,
                _ => return Err("grant does not authorize a renovation action".into()),
            };
            let player = &mut game.public.players[player_id];
            let from = player.house;
            let mut trial = player.clone();
            renovate_player_with_cost(&mut trial, reno_grant.cost, reno_grant.target_house)?;
            let to = trial.house;
            *player = trial;
            Ok(OnPlayRealActionOutcome {
                source_card_id: source_card_id.clone(),
                executed: true,
                triggers: vec![OnPlayActionTrigger::HouseRenovated {
                    player: player_id,
                    source_card_id,
                    from,
                    to,
                }],
            })
        }
        OnPlayRealActionChoice::Sow { plantings } => {
            let sow_grant = match grant {
                OnPlayRealActionGrant::Sow(g) => g,
                _ => return Err("grant does not authorize a sow action".into()),
            };
            if plantings.is_empty() {
                return Err(
                    "sow choice must include at least one field; use Decline to skip".into(),
                );
            }
            if let Some(max_fields) = sow_grant.max_fields {
                if plantings.len() > max_fields {
                    return Err(format!(
                        "{source_card_id} allows sowing at most {max_fields} field(s), got {}",
                        plantings.len()
                    ));
                }
            }
            let player = &mut game.public.players[player_id];
            let mut trial = player.clone();
            sow(&mut trial, &plantings)?;
            *player = trial;
            Ok(OnPlayRealActionOutcome {
                source_card_id: source_card_id.clone(),
                executed: true,
                triggers: vec![OnPlayActionTrigger::FieldsSown {
                    player: player_id,
                    source_card_id,
                    plantings,
                }],
            })
        }
    }
}

/// Helper for callers constructing a single-field [`Plant`] without B115 extra crop.
pub fn single_field_plant(cell: usize, crop: Crop) -> Plant {
    Plant {
        cell,
        crop,
        extra: false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::Config;

    fn test_game() -> Game {
        Game::new(Config {
            seed: 42,
            additional_action_space_enabled: false,
            players: 2,
        })
    }

    #[test]
    fn canonical_grants_lookup_for_a139_d002_d003() {
        assert_eq!(
            OnPlayRealActionGrant::for_card("A139"),
            Some(OnPlayRealActionGrant::MajorImprovement(
                OnPlayMajorGrant::hollow_warden_a139()
            ))
        );
        assert_eq!(
            OnPlayRealActionGrant::for_card("D002"),
            Some(OnPlayRealActionGrant::Renovation(
                OnPlayRenovationGrant::dwelling_plan_d002()
            ))
        );
        assert_eq!(
            OnPlayRealActionGrant::for_card("D003"),
            Some(OnPlayRealActionGrant::Sow(OnPlaySowGrant::furrows_d003()))
        );
        assert_eq!(OnPlayRealActionGrant::for_card("UNKNOWN"), None);
    }

    #[test]
    fn a139_affordability_does_not_authorize_a_purchase_before_play() {
        let mut game = test_game();
        game.public.players[0].supply.clay = 5;
        let grant = OnPlayRealActionGrant::for_card("A139").unwrap();
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        let before = game.state_hash();
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::BuildMajor {
                    improvement: Improvement::Fireplace2,
                    mode: PurchaseMode::Pay,
                },
            )
            .is_err());
        assert_eq!(game.state_hash(), before);
    }

    #[test]
    fn d002_affordability_does_not_authorize_a_renovation_without_card_play() {
        let mut game = test_game();
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.reed = 1;
        let grant = OnPlayRealActionGrant::for_card("D002").expect("D002 grant");
        assert!(grant.is_optional());
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        let before = game.save_json().unwrap();
        for choice in [
            OnPlayRealActionChoice::Renovate,
            OnPlayRealActionChoice::Decline,
        ] {
            assert!(game.execute_on_play_real_action(0, &grant, choice).is_err());
        }
        assert_eq!(game.save_json().unwrap(), before);
    }

    #[test]
    fn generic_sow_grant_sows_at_most_one_empty_field_and_enforces_rules() {
        let mut game = test_game();
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].supply.grain = 2;
        game.public.players[0].supply.vegetable = 1;

        let grant = OnPlayRealActionGrant::Sow(OnPlaySowGrant {
            source_card_id: "TEST_SOW".into(),
            max_fields: Some(1),
            optional: false,
        });
        assert!(game.can_execute_on_play_real_action(0, &grant));

        // Rejects sowing 2 fields under this grant (max_fields = 1), without mutating state.
        let err = game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![
                        single_field_plant(2, Crop::Grain),
                        single_field_plant(3, Crop::Vegetable),
                    ],
                },
            )
            .expect_err("the grant must reject 2 fields");
        assert!(err.contains("at most 1"));
        assert_eq!(game.public.players[0].supply.grain, 2);
        assert_eq!(game.public.players[0].supply.vegetable, 1);

        // Rejects empty plantings vector (must use Decline).
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow { plantings: vec![] }
            )
            .is_err());

        // Sows 1 field with Grain (yield 3).
        let outcome = game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![single_field_plant(2, Crop::Grain)],
                },
            )
            .expect("single-field sow should succeed");
        assert!(outcome.executed);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(
            game.public.players[0].farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(
            outcome.triggers,
            vec![OnPlayActionTrigger::FieldsSown {
                player: 0,
                source_card_id: "TEST_SOW".to_string(),
                plantings: vec![single_field_plant(2, Crop::Grain)],
            }]
        );
    }

    #[test]
    fn generic_sow_grant_respects_vegetable_only_field_and_no_field_case() {
        let mut game = test_game();
        let grant = OnPlayRealActionGrant::Sow(OnPlaySowGrant {
            source_card_id: "TEST_SOW".into(),
            max_fields: Some(1),
            optional: false,
        });

        // No fields at all: unexecutable, decline succeeds.
        game.public.players[0].supply.grain = 1;
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        let skipped = game
            .execute_on_play_real_action(0, &grant, OnPlayRealActionChoice::Decline)
            .expect("decline with no fields should succeed");
        assert!(!skipped.executed);

        // B068 vegetable-only field: grain alone is not legal.
        game.public.players[0].farm[4].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        game.public.players[0].vegetable_only_fields.insert(4);
        assert!(!game.can_execute_on_play_real_action(0, &grant));
        assert!(game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![single_field_plant(4, Crop::Grain)],
                },
            )
            .is_err());

        // With a vegetable, sowing cell 4 succeeds (yield 2).
        game.public.players[0].supply.vegetable = 1;
        assert!(game.can_execute_on_play_real_action(0, &grant));
        let outcome = game
            .execute_on_play_real_action(
                0,
                &grant,
                OnPlayRealActionChoice::Sow {
                    plantings: vec![single_field_plant(4, Crop::Vegetable)],
                },
            )
            .expect("vegetable on vegetable-only field should succeed");
        assert!(outcome.executed);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(
            game.public.players[0].farm[4].tile,
            Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 2
            }
        );
    }

    #[test]
    fn hearth_exchange_and_mandatory_decline_semantics() {
        let mut game = test_game();
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        game.public
            .improvement_market
            .retain(|&i| i != Improvement::Fireplace2);

        let any_grant = OnPlayRealActionGrant::MajorImprovement(OnPlayMajorGrant {
            source_card_id: "TEST_MAJOR".to_string(),
            filter: MajorImprovementFilter::Any,
            optional: false,
            allow_hearth_exchange: true,
        });

        // Mandatory while executable -> Decline rejected.
        assert!(game
            .execute_on_play_real_action(0, &any_grant, OnPlayRealActionChoice::Decline)
            .is_err());

        // Exchange Fireplace2 -> Hearth4.
        let outcome = game
            .execute_on_play_real_action(
                0,
                &any_grant,
                OnPlayRealActionChoice::BuildMajor {
                    improvement: Improvement::Hearth4,
                    mode: PurchaseMode::Exchange(Improvement::Fireplace2),
                },
            )
            .expect("hearth exchange should succeed");
        assert!(outcome.executed);
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Hearth4));
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Fireplace2));
        assert_eq!(
            outcome.triggers,
            vec![OnPlayActionTrigger::MajorImprovementBuilt {
                player: 0,
                source_card_id: "TEST_MAJOR".to_string(),
                improvement: Improvement::Hearth4,
                exchanged_fireplace: Some(Improvement::Fireplace2),
            }]
        );
    }

    #[test]
    fn serde_round_trip_preserves_grant_choice_and_outcome() {
        let grant = OnPlayRealActionGrant::for_card("D003").expect("D003 grant");
        let choice = OnPlayRealActionChoice::Sow {
            plantings: vec![single_field_plant(2, Crop::Grain)],
        };
        let outcome = OnPlayRealActionOutcome {
            source_card_id: "D003".to_string(),
            executed: true,
            triggers: vec![OnPlayActionTrigger::FieldsSown {
                player: 0,
                source_card_id: "D003".to_string(),
                plantings: vec![single_field_plant(2, Crop::Grain)],
            }],
        };

        let g_json = serde_json::to_string(&grant).expect("serialize grant");
        let c_json = serde_json::to_string(&choice).expect("serialize choice");
        let o_json = serde_json::to_string(&outcome).expect("serialize outcome");

        assert_eq!(
            serde_json::from_str::<OnPlayRealActionGrant>(&g_json).expect("deserialize grant"),
            grant
        );
        assert_eq!(
            serde_json::from_str::<OnPlayRealActionChoice>(&c_json).expect("deserialize choice"),
            choice
        );
        assert_eq!(
            serde_json::from_str::<OnPlayRealActionOutcome>(&o_json).expect("deserialize outcome"),
            outcome
        );
    }

    fn shelter_game() -> Game {
        use crate::cards::{card_set_for_game, CardKind};
        let set = card_set_for_game(3, true);
        assert!(set.definition("A001").is_some());
        let mut hands = vec![
            vec!["A001".to_owned(), "E122".to_owned()],
            Vec::new(),
            Vec::new(),
        ];
        let mut minors = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "A001");
        let mut occupations = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.id != "E122");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let card_count = if seat == 0 { 6 } else { 7 };
            hand.extend(minors.by_ref().take(card_count).map(|card| card.id.clone()));
            hand.extend(
                occupations
                    .by_ref()
                    .take(card_count)
                    .map(|card| card.id.clone()),
            );
            assert_eq!(hand.len(), 14);
        }
        (0..16)
            .map(|seed| {
                Game::with_cards_and_hands_with_start_player(
                    Config {
                        seed,
                        players: 3,
                        additional_action_space_enabled: false,
                    },
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .unwrap()
            })
            .find(|game| {
                game.available_spaces()
                    .contains(&crate::model::Space::Fencing)
            })
            .expect("a valid R1 Fencing seed")
    }

    fn fill_shelter_round(game: &mut Game) {
        use crate::engine::{Action, Detail};
        use crate::model::Space;
        let available = game.available_spaces();
        let space = [
            Space::DayLaborer,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::GrainSeeds,
            Space::Forest,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .expect("six ordinary resource spaces for three seats");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }

    pub(crate) fn shelter_action() -> crate::engine::Action {
        crate::engine::Action {
            space: crate::model::Space::MeetingPlace,
            detail: crate::engine::Detail::PlayMinor {
                card_id: "A001".to_owned(),
            },
        }
    }

    #[test]
    fn a001_shelter_normal_without_a_legal_site_passes_left_without_pausing() {
        let mut game = shelter_game();
        assert!(matches!(
            game.apply_with_decisions(shelter_action()).unwrap(),
            crate::pending::Transition::Completed
        ));
        assert!(game.cards.hands[1].iter().any(|id| id == "A001"));
        assert!(!game.cards.hands[2].iter().any(|id| id == "A001"));
        assert_eq!(game.public.players[0].stables_budget_used(), 0);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap())
                .unwrap()
                .state_hash(),
            game.state_hash()
        );
    }

    #[test]
    fn a001_shelter_normal_fenced_sites_owner_choice_and_decline_replay() {
        let mut game = fenced_shelter_game(false);
        let wood = game.public.players[0].supply.wood;
        assert!(wood > 0);
        verify_shelter_choice_and_replay(&mut game, wood);
    }

    pub(crate) fn fenced_shelter_game(last_worker: bool) -> Game {
        fenced_shelter_fixture(last_worker, false)
    }

    pub(crate) fn fenced_shelter_fixture(last_worker: bool, cottar: bool) -> Game {
        use crate::engine::{Action, Detail};
        use crate::model::Space;
        let mut game = shelter_game();
        for round in 1..=3 {
            assert_eq!(game.public.round, round);
            assert_eq!(game.public.active_player, 0);
            game.apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
            if round == 1 && cottar {
                while game.public.active_player != 0 {
                    fill_shelter_round(&mut game);
                }
                game.apply(Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "E122".to_owned(),
                    },
                })
                .unwrap();
            }
            if round == 3 {
                if last_worker {
                    assert_eq!(game.public.active_player, 1);
                    game.apply(Action {
                        space: Space::MeetingPlace,
                        detail: Detail::None,
                    })
                    .unwrap();
                }
                while game.public.active_player != 0 {
                    fill_shelter_round(&mut game);
                }
                game.apply(Action {
                    space: Space::Fencing,
                    detail: Detail::Fence {
                        pastures: vec![vec![2], vec![3]],
                    },
                })
                .unwrap();
            }
            while game.public.round == round {
                fill_shelter_round(&mut game);
            }
        }
        if last_worker {
            while game.public.active_player != 0 {
                fill_shelter_round(&mut game);
            }
            game.apply(Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: Vec::new(),
                    stables: vec![10],
                },
            })
            .unwrap();
            while game.public.active_player != 0 {
                fill_shelter_round(&mut game);
            }
            assert_eq!(game.public.players[0].supply.wood, 0);
            assert!(game.will_harvest_after_work());
        }
        game
    }

    fn verify_shelter_choice_and_replay(game: &mut Game, wood: u32) {
        use crate::pending::Transition;
        let Transition::Paused(offer) = game.apply_with_decisions(shelter_action()).unwrap() else {
            panic!("the normal worker must offer both matching pastures");
        };
        assert_eq!(offer.player, 0);
        assert_eq!(shelter_pending_sites(game, &offer), Some(&[2, 3][..]));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A001"));
        assert!(game
            .cards
            .hands
            .iter()
            .all(|hand| !hand.iter().any(|id| id == "A001")));
        assert_eq!(game.public.players[0].stables_budget_used(), 0);

        let save = game.save_json().unwrap();
        let mut reloaded = Game::load_json(&save).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());
        let reloaded_save = reloaded.save_json().unwrap();
        assert!(reloaded
            .resolve_pending_and_resume(PendingResolution::BuildStable {
                site_index: Some(2)
            })
            .is_err());
        assert_eq!(reloaded.save_json().unwrap(), reloaded_save);
        for site_index in [Some(1), None] {
            let mut branch = reloaded.clone();
            branch
                .resolve_pending_and_resume(PendingResolution::BuildStable { site_index })
                .unwrap();
            let owner = &branch.public.players[0];
            assert!(!owner.farm[2].stable);
            assert_eq!(owner.farm[3].stable, site_index.is_some());
            assert_eq!(owner.supply.wood, wood);
            assert!(owner.played_cards.iter().all(|id| id != "A001"));
            assert_eq!(
                branch.cards.hands[1]
                    .iter()
                    .filter(|id| id.as_str() == "A001")
                    .count(),
                1
            );
            assert!(branch.cards.hands[2].iter().all(|id| id != "A001"));
            let round = branch.public.round;
            while branch.public.round == round {
                fill_shelter_round(&mut branch);
            }
            assert!(!branch.public.players[0].farm[2].stable);
            assert_eq!(
                branch.public.players[0].farm[3].stable,
                site_index.is_some()
            );
            assert!(branch.cards.hands[1].iter().any(|id| id == "A001"));
            assert!(!branch.has_pending());
            assert_eq!(
                Game::load_json(&branch.save_json().unwrap())
                    .unwrap()
                    .state_hash(),
                branch.state_hash()
            );
        }
    }
    #[test]
    fn a001_shelter_site_candidates_respect_existing_stables_and_four_stable_limit() {
        let mut owner = Player::new(0, 0);
        crate::engine::build_free_single_cell_pasture(&mut owner, 2).unwrap();
        crate::engine::build_free_single_cell_pasture(&mut owner, 3).unwrap();
        let card = crate::cards::verified_build_stable_cards()
            .into_iter()
            .find(|card| card.id == "A001")
            .unwrap();
        assert_eq!(shelter_work_offer(&card, &owner), Some(vec![2, 3]));
        crate::engine::build_free_stable(&mut owner, 2, 0).unwrap();
        assert_eq!(shelter_work_offer(&card, &owner), Some(vec![3]));
        for cell in [6, 7, 8] {
            crate::engine::build_free_stable(&mut owner, cell, 0).unwrap();
        }
        assert_eq!(owner.stables_budget_used(), 4);
        assert_eq!(owner.supply.wood, 0);
        assert_eq!(shelter_work_offer(&card, &owner), None);
    }

    #[test]
    fn a001_shelter_rejects_a_connected_two_cell_pasture() {
        let mut owner = Player::new(0, 0);
        let cells = vec![2, 3];
        for &cell in &cells {
            owner.farm[cell].tile = Tile::Pasture { id: 0 };
        }
        owner.fences = crate::model::pasture_border(&cells);
        owner.pastures.push(crate::model::Pasture {
            id: 0,
            cells,
            animal: None,
            quantity: 0,
        });
        let card = crate::cards::verified_build_stable_cards()
            .into_iter()
            .find(|card| card.id == "A001")
            .unwrap();
        assert_eq!(shelter_work_offer(&card, &owner), None);
        assert_eq!(owner.stables_budget_used(), 0);
    }

    #[test]
    fn shelter_second_pause_after_cottar_is_owned_and_replays_once() {
        use crate::model::Good;
        use crate::pending::{GainOption, Transition};
        let mut game = fenced_shelter_fixture(false, true);
        let clay = game.public.players[0].supply.clay;
        let Transition::Paused(cottar) = game.apply_with_decisions(shelter_action()).unwrap()
        else {
            panic!("E122 choice must come before the second decision");
        };
        assert!(matches!(
            &cottar.kind,
            PendingKind::ChooseGain { source_card, .. } if source_card == "E122"
        ));
        let Transition::Paused(shelter) = game
            .resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .unwrap()
        else {
            panic!("A001 must still offer a stable after the E122 response");
        };
        assert_ne!(cottar.id, shelter.id);
        assert_eq!(shelter.player, 0);
        assert_eq!(shelter_pending_sites(&game, &shelter), Some(&[2, 3][..]));
        let incoming = game.save_json().unwrap();
        game = Game::load_json(&incoming).unwrap();
        game.resolve_pending_and_resume(PendingResolution::BuildStable {
            site_index: Some(1),
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.clay, clay + 1);
        assert!(game.public.players[0].farm[3].stable);
        assert!(game.cards.hands[1].iter().any(|id| id == "A001"));
        assert!(game.cards.hands[2].iter().all(|id| id != "A001"));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap())
                .unwrap()
                .state_hash(),
            game.state_hash()
        );
    }

    #[test]
    fn shelter_headless_cottar_then_stable_uses_scoped_defaults_and_replays() {
        let mut game = fenced_shelter_fixture(true, true);
        game.apply(shelter_action()).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(game.public.round, 5);
        assert_eq!(owner.supply.wood, 1);
        assert!(owner.farm[2].stable);
        assert!(!owner.farm[3].stable);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap())
                .unwrap()
                .state_hash(),
            game.state_hash()
        );
    }

    #[test]
    fn shelter_without_a_site_still_triggers_a_played_cottar() {
        use crate::engine::{Action, Detail};
        use crate::model::{Good, Space};
        use crate::pending::{GainOption, Transition};
        let mut game = shelter_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E122".to_owned(),
            },
        })
        .unwrap();
        while game.public.active_player != 0 {
            fill_shelter_round(&mut game);
        }
        let before = game.public.players[0].supply.clay;
        let Transition::Paused(p) = game.apply_with_decisions(shelter_action()).unwrap() else {
            panic!("playing A001 remains a minor improvement even when it passes without a stable");
        };
        assert!(matches!(
            &p.kind,
            PendingKind::ChooseGain { source_card, .. } if source_card == "E122"
        ));
        assert!(game.cards.hands[1].iter().any(|id| id == "A001"));
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::ChooseGain {
                chosen: GainOption {
                    good: Good::Clay,
                    amount: 1,
                },
            })
            .unwrap(),
            Transition::Completed
        ));
        assert_eq!(game.public.players[0].supply.clay, before + 1);
        assert_eq!(game.public.players[0].stables_budget_used(), 0);
    }
}
