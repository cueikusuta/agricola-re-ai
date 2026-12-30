//! Printed baking capabilities. A card slot is not a physical major improvement:
//! it must never enter the market or the player's major-improvement collection.
//! Minor slots are tied to the actual held card definitions. The normal work
//! and granted on-play bake endpoints still require their own typed wiring.

use crate::model::Improvement;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MinorBakingSlot {
    IronOven,
    SimpleOven,
    EarthOven,
    OrientalFireplace,
}

impl MinorBakingSlot {
    pub const ALL: [Self; 4] = [
        Self::IronOven,
        Self::SimpleOven,
        Self::EarthOven,
        Self::OrientalFireplace,
    ];

    /// Slots whose printed text grants an optional Bake Bread immediately
    /// after the card is played. A060 is a baking facility but prints no such
    /// on-play action, so it stays out of this set.
    pub const ON_PLAY_GRANT: [Self; 2] = [Self::IronOven, Self::SimpleOven];

    pub const fn external_id(self) -> &'static str {
        match self {
            Self::IronOven => "E063",
            Self::SimpleOven => "E064",
            Self::EarthOven => "D059",
            Self::OrientalFireplace => "A060",
        }
    }
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum BakingSource {
    Major(Improvement),
    Minor(MinorBakingSlot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BakingProfile {
    pub max_grain: u32,
    pub food_per_grain: u32,
    pub cooking_symbol: bool,
}

impl BakingSource {
    pub const fn profile(self) -> Option<BakingProfile> {
        let (max_grain, food_per_grain, cooking_symbol) = match self {
            Self::Major(Improvement::Fireplace2 | Improvement::Fireplace3) => (u32::MAX, 2, true),
            Self::Major(Improvement::Hearth4 | Improvement::Hearth5) => (u32::MAX, 3, true),
            Self::Major(Improvement::ClayOven) => (1, 5, false),
            Self::Major(Improvement::StoneOven) => (2, 4, false),
            Self::Major(_) => return None,
            Self::Minor(MinorBakingSlot::IronOven) => (1, 6, false),
            Self::Minor(MinorBakingSlot::SimpleOven) => (1, 3, false),
            Self::Minor(MinorBakingSlot::EarthOven) => (u32::MAX, 2, true),
            Self::Minor(MinorBakingSlot::OrientalFireplace) => (u32::MAX, 2, true),
        };
        Some(BakingProfile {
            max_grain,
            food_per_grain,
            cooking_symbol,
        })
    }
}

/// A real card's registered passive must match its own immutable slot ID.
/// The played zone alone, an effect on another card, or a fake major piece
/// cannot establish ownership.
pub(crate) fn owns_baking_source(
    set: &crate::cards::CardSet,
    player: &crate::model::Player,
    source: BakingSource,
) -> bool {
    owns_baking_source_in_defs(&set.definitions, player, source)
}

pub(crate) fn owns_baking_source_in_defs(
    definitions: &[crate::cards::CardDefinition],
    player: &crate::model::Player,
    source: BakingSource,
) -> bool {
    match source {
        BakingSource::Major(improvement) => {
            major_baking_profile(improvement).is_some()
                && player.improvements.contains(&improvement)
        }
        BakingSource::Minor(slot) => {
            let id = slot.external_id();
            player.played_cards.iter().any(|played| played == id)
                && definitions
                    .iter()
                    .find(|card| card.id == id)
                    .is_some_and(|card| {
                        matches!(
                            card.kind,
                            crate::cards::CardKind::MinorImprovement
                                | crate::cards::CardKind::MultiType
                        ) && card.post_play == crate::cards::PostPlayDestination::PlayedArea
                            && card
                                .effects
                                .iter()
                                .filter(|effect| {
                                    matches!(
                                        effect,
                                        crate::cards::CardEffect::Passive {
                                            rule: crate::cards::PassiveRule::MinorBakingSlot(_),
                                        }
                                    )
                                })
                                .count()
                                == 1
                            && card.effects.iter().any(|effect| {
                                matches!(effect,
                                    crate::cards::CardEffect::Passive {
                                        rule: crate::cards::PassiveRule::MinorBakingSlot(value),
                                    } if *value == slot
                                )
                            })
                    })
        }
    }
}

/// Actual owned slots from public card definitions, available to a player's
/// own detail policy and editor without revealing any hidden hand or deck.
pub fn owned_baking_sources(
    definitions: &[crate::cards::CardDefinition],
    player: &crate::model::Player,
) -> Vec<BakingSource> {
    let physical = player
        .improvements
        .iter()
        .copied()
        .filter_map(|improvement| {
            major_baking_profile(improvement).map(|_| BakingSource::Major(improvement))
        });
    let minor = MinorBakingSlot::ALL
        .into_iter()
        .map(BakingSource::Minor)
        .filter(|&source| owns_baking_source_in_defs(definitions, player, source));
    physical.chain(minor).collect()
}

/// The same ownership rule for symbol prerequisites and E067/C137 counts.
/// Minor slots are not stored in the base major-improvement vector.
pub fn owned_baking_count(set: &crate::cards::CardSet, player: &crate::model::Player) -> u32 {
    let physical = player
        .improvements
        .iter()
        .filter(|&&improvement| major_baking_profile(improvement).is_some())
        .count() as u32;
    let minor = MinorBakingSlot::ALL
        .into_iter()
        .filter(|&slot| owns_baking_source(set, player, BakingSource::Minor(slot)))
        .count() as u32;
    physical + minor
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BakingSourceAllocation {
    pub source: BakingSource,
    pub grain: u32,
}

/// Identify only the ordinary minor purchase action itself, never a separate
/// workerless reservation/relocation whose continuation is not this lane.
pub(crate) fn oven_purchase_card(action: &crate::engine::Action) -> Option<&str> {
    use crate::engine::Detail;
    use crate::model::Space;
    let detail = match &action.detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        other => other,
    };
    let card_id = match (action.space, detail) {
        (
            Space::MeetingPlace
            | Space::MajorImprovement
            | Space::FamilyGrowthWithRoom
            | Space::ModestFamilyGrowth,
            Detail::PlayMinor { card_id }
            | Detail::GrowWithMinor { card_id }
            | Detail::PlayMinorCostOption { card_id, .. },
        ) => card_id,
        (Space::HouseRedevelopment, Detail::RenovateAndPlayMinor { card_id, .. }) => card_id,
        _ => return None,
    };
    MinorBakingSlot::ON_PLAY_GRANT
        .iter()
        .any(|slot| slot.external_id() == card_id.as_str())
        .then_some(card_id.as_str())
}

/// Only an actually purchased clay/stone oven with no legacy
/// instant allocation can open the registered-source choice. A nonempty
/// physical allocation is already the one on-build bake.
pub(crate) fn major_oven_without_immediate_bake(
    action: &crate::engine::Action,
) -> Option<Improvement> {
    use crate::engine::Detail;
    use crate::model::Space;
    let detail = match &action.detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        other => other,
    };
    let item = match (action.space, detail) {
        (
            Space::MajorImprovement | Space::MeetingPlace,
            Detail::Buy {
                improvement,
                instant_bake,
            },
        ) if *instant_bake == 0 => *improvement,
        (
            Space::MajorImprovement | Space::MeetingPlace,
            Detail::BuyDetailed {
                improvement,
                instant_baking,
            }
            | Detail::BuyWithMode {
                improvement,
                instant_baking,
                ..
            },
        ) if instant_baking.is_empty() => *improvement,
        (
            Space::HouseRedevelopment,
            Detail::Renovate {
                bonus_improvement: Some(improvement),
                instant_bake,
                ..
            },
        ) if *instant_bake == 0 => *improvement,
        (
            Space::HouseRedevelopment,
            Detail::RenovateDetailed {
                bonus_improvement: Some(improvement),
                instant_baking,
                ..
            },
        ) if instant_baking.is_empty() => *improvement,
        _ => return None,
    };
    matches!(item, Improvement::ClayOven | Improvement::StoneOven).then_some(item)
}

pub(crate) fn major_oven_purchase_offer(
    set: &crate::cards::CardSet,
    owner: &crate::model::Player,
    previous: &crate::model::Player,
    action: &crate::engine::Action,
) -> Option<crate::pending::PendingDecision> {
    let item = major_oven_without_immediate_bake(action)?;
    if previous.improvements.contains(&item)
        || !owner.improvements.contains(&item)
        || !has_owned_minor_baking_slot(set, owner)
        || owner.supply.grain == 0
        || !can_open_typed_bake_grant(set, owner)
    {
        return None;
    }
    Some(crate::pending::PendingDecision::new(
        0,
        owner.id,
        crate::pending::PendingKind::GrantedAction {
            source_card: item.id().into(),
            action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
            trigger_space: action.space,
            optional: true,
        },
        String::new(),
        serde_json::json!({"card_index":0,"effect_index":0,"phase":"After",
            "major_oven_on_purchase":item}),
    ))
}

pub(crate) fn can_open_typed_bake_grant(
    set: &crate::cards::CardSet,
    owner: &crate::model::Player,
) -> bool {
    // The current granted parent supports mandatory baking rewards, not
    // nested optional pre/post-bake exchanges. Keep those combinations held.
    crate::engine::can_bake_registered(set, owner)
        && !owner.played_cards.iter().any(|id| {
            set.definition(id).is_some_and(|card| {
                card.effects.iter().any(|effect| {
                    matches!(
                        effect,
                        crate::cards::CardEffect::BeforeBakeOptionalExchange { .. }
                            | crate::cards::CardEffect::BeforeBakeBreadOptionalExchange { .. }
                            | crate::cards::CardEffect::AfterBakeBreadOptionalExchange { .. }
                    )
                })
            })
        })
}

/// The printed on-play free bake, after actual payment and zone movement.
/// This is the existing AfterCardPlay cursor, so earlier E122 choices and
/// later card/worker effects run exactly once around this optional child.
/// The played card comes from the cursor itself (`card_index` in the owner's
/// played area), so a minor improvement obtained through a granted or
/// discounted improvement action (A095, E130) opens the same offer as a direct
/// purchase; the trigger space only labels the decision.
pub(crate) fn on_play_bake_offer(
    set: &crate::cards::CardSet,
    owner: &crate::model::Player,
    source: &str,
    trigger_space: crate::model::Space,
    card_index: usize,
    effect_index: usize,
) -> Option<crate::pending::PendingDecision> {
    if !MinorBakingSlot::ON_PLAY_GRANT
        .iter()
        .any(|slot| slot.external_id() == source)
    {
        return None;
    }
    if owner.played_cards.get(card_index)?.as_str() != source
        || !can_open_typed_bake_grant(set, owner)
    {
        return None;
    }
    let card = set.definition(source)?;
    let crate::cards::CardEffect::Passive {
        rule: crate::cards::PassiveRule::MinorBakingSlot(slot),
    } = card.effects.get(effect_index)?
    else {
        return None;
    };
    if !owns_baking_source(set, owner, BakingSource::Minor(*slot)) {
        return None;
    }
    Some(crate::pending::PendingDecision::new(
        0,
        owner.id,
        crate::pending::PendingKind::GrantedAction {
            source_card: source.to_owned(),
            action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
            trigger_space,
            optional: true,
        },
        String::new(),
        serde_json::json!({
            "card_index": card_index, "effect_index": effect_index, "phase":"After",
            "minor_oven_on_play": true,
        }),
    ))
}

pub(crate) fn has_owned_minor_baking_slot(
    set: &crate::cards::CardSet,
    owner: &crate::model::Player,
) -> bool {
    MinorBakingSlot::ALL
        .into_iter()
        .any(|slot| owns_baking_source(set, owner, BakingSource::Minor(slot)))
}

/// A B130 same-worker move offered after either pair member. GrainUtilization
/// always offers Fencing; Fencing offers GrainUtilization only when a
/// registered minor oven can bake there. It relocates the same worker.
pub(crate) fn registered_b130_sibling_destination(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> Option<crate::model::Space> {
    use crate::model::Space;
    use crate::pending::{Continuation, PendingKind};
    let owner = game.public.players.get(pending.player)?;
    let PendingKind::Custom {
        source_card,
        payload,
    } = &pending.kind
    else {
        return None;
    };
    let Continuation::PostWork {
        player, completion, ..
    } = &pending.continuation
    else {
        return None;
    };
    if *player != pending.player || source_card != "B130" || !pending.is_full_peasant_offer() {
        return None;
    }
    let minor_oven = has_owned_minor_baking_slot(game.card_set.card_set(), owner);
    match completion.action.space {
        Space::Fencing
            if payload["other_space"] == serde_json::json!(Space::GrainUtilization)
                && minor_oven
                && can_open_typed_bake_grant(game.card_set.card_set(), owner)
                && owner.supply.grain > 0 =>
        {
            Some(Space::GrainUtilization)
        }
        Space::GrainUtilization if payload["other_space"] == serde_json::json!(Space::Fencing) => {
            Some(Space::Fencing)
        }
        _ => None,
    }
}

pub(crate) fn registered_b130_sibling_pending(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    registered_b130_sibling_destination(game, pending).is_some()
}

/// Existing A024/B025 boolean bake offers can use held registered ovens.
/// Bind this Web route to the same actual owner, source and work placement;
/// it does not enable unrelated legacy grants or nested workerless parents.
pub(crate) fn registered_legacy_bake_pending(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    use crate::engine::Detail;
    use crate::model::Space;
    use crate::pending::{Continuation, PendingKind};
    let PendingKind::BakeBread {
        source_card,
        trigger_space,
    } = &pending.kind
    else {
        return false;
    };
    let Continuation::PostWork {
        player, completion, ..
    } = &pending.continuation
    else {
        return false;
    };
    let Some(owner) = game.public.players.get(pending.player) else {
        return false;
    };
    if *player != pending.player
        || completion.action.space != *trigger_space
        || !owner.played_cards.contains(source_card)
        || !has_owned_minor_baking_slot(game.card_set.card_set(), owner)
        || !can_open_typed_bake_grant(game.card_set.card_set(), owner)
    {
        return false;
    }
    let Some(card) = game.card_set.definition(source_card) else {
        return false;
    };
    match source_card.as_str() {
        "A024" => {
            matches!(trigger_space, Space::Farmland | Space::Cultivation)
                && card.effects.iter().any(|effect| {
                    matches!(effect,
                        crate::cards::CardEffect::AfterWorkerSpaceBakeBread { spaces, .. }
                        if spaces.contains(trigger_space))
                })
        }
        "B025" => {
            if !matches!(trigger_space, Space::Lessons | Space::ExtraLessons)
                || !card.effects.iter().any(|effect| {
                    matches!(effect, crate::cards::CardEffect::AfterOccupationBakeBread)
                })
            {
                return false;
            }
            let id = match &completion.action.detail {
                Detail::PlayOccupation { card_id }
                | Detail::PlayOccupationChoice { card_id, .. }
                | Detail::PlayOccupationWithRoundSpaces { card_id, .. } => card_id,
                _ => return false,
            };
            pending.context["occupation"].as_str() == Some(id.as_str())
                && owner.played_cards.contains(id)
                && !completion.previous_player.played_cards.contains(id)
        }
        _ => false,
    }
}

/// The ordinary D095 purchase may be followed by one typed oven grant.
/// The worker/card cursor must be the actual occupation play, not another
/// granted or returning-home purchase of the same card.
pub(crate) fn site_manager_registered_parent(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    matches!(
        &pending.kind,
        crate::pending::PendingKind::SiteManagerPurchase { .. }
    ) && site_manager_ordinary_cursor(game, pending)
        && has_owned_minor_baking_slot(
            game.card_set.card_set(),
            &game.public.players[pending.player],
        )
}

pub(crate) fn site_manager_ordinary_work(action: &crate::engine::Action) -> bool {
    use crate::engine::Detail;
    use crate::model::Space;
    let detail = match &action.detail {
        Detail::WithCostSubstitution { detail, .. } => detail.as_ref(),
        detail => detail,
    };
    matches!(action.space, Space::Lessons | Space::ExtraLessons)
        && matches!(detail, Detail::PlayOccupation {card_id} if card_id == "D095")
}

fn site_manager_ordinary_cursor(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    use crate::pending::{ChainStep, Continuation};
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return false;
    };
    let Some(owner) = game.public.players.get(pending.player) else {
        return false;
    };
    *player == pending.player
        && resume.step == ChainStep::AfterCardPlay
        && site_manager_ordinary_work(&completion.action)
        && !completion
            .previous_player
            .played_cards
            .iter()
            .any(|id| id == "D095")
        && owner
            .played_cards
            .get(resume.after.card_index)
            .is_some_and(|id| id == "D095")
        && game.card_set.definition("D095").is_some_and(|card| {
            matches!(
                card.effects.get(resume.after.effect_index),
                Some(crate::cards::CardEffect::OnPlaySiteManagerPurchase)
            )
        })
        && pending.context.get("ordered_effects").is_none()
}

pub(crate) fn site_manager_registered_oven_offer(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
    item: Improvement,
) -> Option<crate::pending::PendingDecision> {
    use crate::pending::{Continuation, PendingDecision, PendingKind};
    let Continuation::PostWork {
        resume, completion, ..
    } = &pending.continuation
    else {
        return None;
    };
    let owner = game.public.players.get(pending.player)?;
    if !site_manager_ordinary_cursor(game, pending)
        || !matches!(item, Improvement::ClayOven | Improvement::StoneOven)
        || completion.previous_player.improvements.contains(&item)
        || !owner.improvements.contains(&item)
        || !has_owned_minor_baking_slot(game.card_set.card_set(), owner)
        || owner.supply.grain == 0
        || !can_open_typed_bake_grant(game.card_set.card_set(), owner)
    {
        return None;
    }
    Some(PendingDecision::new(
        0,
        pending.player,
        PendingKind::GrantedAction {
            source_card: "D095".into(),
            action: crate::turn_flow_ops::GrantedActionKind::BakeBread,
            trigger_space: completion.action.space,
            optional: true,
        },
        String::new(),
        serde_json::json!({
            "card_index":resume.after.card_index,"effect_index":resume.after.effect_index,
            "phase":"After","site_manager_oven_purchase":item,
        }),
    ))
}

pub(crate) fn typed_bake_grant_is_genuine(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    use crate::pending::{ChainStep, Continuation, PendingKind};
    use crate::turn_flow_ops::GrantedActionKind;
    let PendingKind::GrantedAction {
        source_card,
        action: GrantedActionKind::BakeBread,
        trigger_space,
        optional,
    } = &pending.kind
    else {
        return false;
    };
    let Some(owner) = game.public.players.get(pending.player) else {
        return false;
    };
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return false;
    };
    if *player != pending.player || completion.action.space != *trigger_space {
        return false;
    }
    if source_card == "C025" {
        return c025_bake_grant_is_genuine(game, pending);
    }
    if let Some(item) = pending
        .context
        .get("site_manager_oven_purchase")
        .and_then(|value| serde_json::from_value::<Improvement>(value.clone()).ok())
    {
        return *optional
            && source_card == "D095"
            && site_manager_registered_oven_offer(game, pending, item).is_some_and(|expected| {
                expected.kind == pending.kind && expected.context == pending.context
            });
    }
    if pending.context.get("major_oven_on_purchase").is_some() {
        return *optional
            && resume.step == ChainStep::AfterCardPlay
            && major_oven_purchase_offer(
                game.card_set.card_set(),
                owner,
                &completion.previous_player,
                &completion.action,
            )
            .is_some_and(|expected| {
                expected.kind == pending.kind && expected.context == pending.context
            });
    }
    if !owner.played_cards.contains(source_card) {
        return false;
    }
    if pending.context["minor_oven_on_play"] == true {
        return *optional
            && resume.step == ChainStep::AfterCardPlay
            && !completion
                .previous_player
                .played_cards
                .contains(source_card)
            && owner
                .played_cards
                .get(resume.after.card_index)
                .map(String::as_str)
                == Some(source_card.as_str())
            && on_play_bake_offer(
                game.card_set.card_set(),
                owner,
                source_card,
                completion.action.space,
                resume.after.card_index,
                resume.after.effect_index,
            )
            .is_some_and(|expected| expected.kind == pending.kind);
    }
    game.card_set.definition(source_card).is_some_and(|card| {
        card.effects.iter().any(|effect| {
            matches!(effect,
                crate::cards::CardEffect::GrantActionAfterSpace {
                    spaces, action: GrantedActionKind::BakeBread, optional: printed_optional,
                } if spaces.contains(trigger_space) && printed_optional == optional
            )
        })
    })
}

/// Extra grain granted by B067-like `BeforeBakeGainPerAccumulationWorker`
/// effects if the owner executes C025's Bake Bread grant right now.
pub(crate) fn c025_b067_bonus_grain(
    game: &crate::model::Game,
    owner_idx: usize,
    trigger_space: crate::model::Space,
    space_applied: bool,
) -> u32 {
    let Some(owner) = game.public.players.get(owner_idx) else {
        return 0;
    };
    let extra = u32::from(
        !space_applied && game.public.space_occupant_owner.get(&trigger_space) != Some(&owner_idx),
    );
    let accum_workers = game
        .count_player_workers_on_accumulation_spaces(owner_idx)
        .saturating_add(extra);
    if accum_workers == 0 {
        return 0;
    }
    owner
        .played_cards
        .iter()
        .filter_map(|id| game.card_set.definition(id))
        .flat_map(|card| card.effects.iter())
        .filter_map(|effect| match effect {
            crate::cards::CardEffect::BeforeBakeGainPerAccumulationWorker {
                good: crate::model::Good::Grain,
                amount,
            } => Some(amount.saturating_mul(accum_workers)),
            _ => None,
        })
        .fold(0u32, u32::saturating_add)
}

/// Whether C025's typed Bake Bread grant can currently bake at least 1 grain
/// (including automatic B067 grain delivered before baking). Unlike
/// `can_open_typed_bake_grant`, this allows pre/post-bake optional exchanges
/// because C025 chains them through its own parent continuation.
pub(crate) fn c025_can_open_bake_grant_in_game(
    game: &crate::model::Game,
    owner_idx: usize,
    trigger_space: crate::model::Space,
    space_applied: bool,
) -> bool {
    let Some(owner) = game.public.players.get(owner_idx) else {
        return false;
    };
    let available_grain = owner.supply.grain.saturating_add(c025_b067_bonus_grain(
        game,
        owner_idx,
        trigger_space,
        space_applied,
    ));
    available_grain > 0 && owned_baking_count(game.card_set.card_set(), owner) > 0
}

pub(crate) fn c025_bake_grant_is_genuine(
    game: &crate::model::Game,
    pending: &crate::pending::PendingDecision,
) -> bool {
    use crate::pending::{ChainStep, Continuation, PendingKind};
    use crate::turn_flow_ops::GrantedActionKind;
    let PendingKind::GrantedAction {
        source_card,
        action: GrantedActionKind::BakeBread,
        trigger_space,
        optional,
    } = &pending.kind
    else {
        return false;
    };
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return false;
    };
    let Some(owner) = game.public.players.get(pending.player) else {
        return false;
    };
    let must_bake = pending.context["c025_must_bake"] == true;
    source_card == "C025"
        && *player == pending.player
        && resume.step == ChainStep::AfterWorker
        && completion.action.space == *trigger_space
        && *optional == !must_bake
        && pending.context["worker_is_last"] == true
        && trigger_space.is_accumulation_space(game.public.players.len(), true)
        && owner.played_cards.iter().any(|id| id == "C025")
        && game.card_set.definition("C025").is_some_and(|card| {
            card.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::AfterLastAccumulationSpaceBakeBread
                )
            })
        })
        && c025_can_open_bake_grant_in_game(
            game,
            pending.player,
            *trigger_space,
            resume.space_applied,
        )
}

/// A preceding E122 after-minor choice remains associated with the actual
/// oven purchase, so the Web sequence can continue into the on-play bake.
pub(crate) fn oven_cottar_pending(pending: &crate::pending::PendingDecision) -> bool {
    use crate::pending::{ChainStep, Continuation, PendingKind};
    let Continuation::PostWork {
        player,
        resume,
        completion,
    } = &pending.continuation
    else {
        return false;
    };
    *player == pending.player
        && resume.step == ChainStep::AfterCardPlay
        && oven_purchase_card(&completion.action).is_some()
        && matches!(&pending.kind, PendingKind::ChooseGain { source_card, .. } if source_card == "E122")
}

pub const fn major_baking_profile(improvement: Improvement) -> Option<BakingProfile> {
    BakingSource::Major(improvement).profile()
}

/// Physical and card oven identities are distinct. A single action may use
/// multiple already-owned slots, but at most once each with its printed cap.
/// The caller provides the verified ownership predicate; this calculation does
/// not grant or register a capability or mutate the player's resources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BakingQuote {
    pub grain: u32,
    pub food: u32,
    pub cooking_grain: u32,
}

pub(crate) fn quote_baking(
    allocation: impl IntoIterator<Item = (BakingSource, u32)>,
    owns: impl Fn(BakingSource) -> bool,
) -> Result<BakingQuote, String> {
    let mut used = std::collections::BTreeSet::new();
    let mut quote = BakingQuote::default();
    for (source, grain) in allocation {
        if grain == 0 || !used.insert(source) || !owns(source) {
            return Err("invalid baking improvement or repeated use".into());
        }
        let profile = source.profile().ok_or("improvement cannot bake")?;
        if grain > profile.max_grain {
            return Err("oven baking cap exceeded".into());
        }
        if profile.cooking_symbol {
            quote.cooking_grain = quote
                .cooking_grain
                .checked_add(grain)
                .ok_or("grain count overflow")?;
        }
        quote.grain = quote
            .grain
            .checked_add(grain)
            .ok_or("grain count overflow")?;
        quote.food = quote
            .food
            .checked_add(
                grain
                    .checked_mul(profile.food_per_grain)
                    .ok_or("food count overflow")?,
            )
            .ok_or("food count overflow")?;
    }
    Ok(quote)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn major_baking_profiles_are_the_six_existing_physical_pieces() {
        let actual = Improvement::ALL
            .into_iter()
            .filter_map(|improvement| {
                major_baking_profile(improvement).map(|profile| {
                    assert_eq!(profile.cooking_symbol, improvement.is_cooking());
                    (improvement, profile.max_grain, profile.food_per_grain)
                })
            })
            .collect::<Vec<_>>();
        assert_eq!(
            actual,
            vec![
                (Improvement::Fireplace2, u32::MAX, 2),
                (Improvement::Fireplace3, u32::MAX, 2),
                (Improvement::Hearth4, u32::MAX, 3),
                (Improvement::Hearth5, u32::MAX, 3),
                (Improvement::ClayOven, 1, 5),
                (Improvement::StoneOven, 2, 4),
            ]
        );
        assert!(major_baking_profile(Improvement::LargePottery).is_none());
    }

    #[test]
    fn typed_card_oven_slots_are_separate_and_require_ownership() {
        let iron = BakingSource::Minor(MinorBakingSlot::IronOven);
        let clay = BakingSource::Minor(MinorBakingSlot::SimpleOven);
        let earth = BakingSource::Minor(MinorBakingSlot::EarthOven);
        let physical = BakingSource::Major(Improvement::ClayOven);
        let pot = BakingSource::Major(Improvement::Fireplace2);
        assert_eq!(MinorBakingSlot::IronOven.external_id(), "E063");
        assert_eq!(MinorBakingSlot::SimpleOven.external_id(), "E064");
        assert_eq!(MinorBakingSlot::EarthOven.external_id(), "D059");
        assert_eq!(
            earth.profile(),
            Some(BakingProfile {
                max_grain: u32::MAX,
                food_per_grain: 2,
                cooking_symbol: true,
            })
        );
        let owned = |source| [iron, clay, physical, pot].contains(&source);
        assert_eq!(
            quote_baking([(iron, 1), (clay, 1), (physical, 1), (pot, 2)], owned).unwrap(),
            BakingQuote {
                grain: 5,
                food: 18,
                cooking_grain: 2
            }
        );
        assert!(quote_baking([(iron, 2)], owned).is_err());
        assert!(quote_baking([(clay, 1), (clay, 1)], owned).is_err());
        assert!(quote_baking([(iron, 1)], |source| source == physical).is_err());
        assert!(quote_baking([(pot, 0)], owned).is_err());
        assert!(quote_baking([(pot, u32::MAX)], owned).is_err());
    }

    pub(crate) fn real_oven_game(rounds: usize, grant: bool) -> crate::model::Game {
        real_oven_game_for_owner(rounds, grant, 0)
    }

    pub(crate) fn real_oven_game_for_owner(
        rounds: usize,
        grant: bool,
        owner: usize,
    ) -> crate::model::Game {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        // Use real catalog definitions in an explicit held fixed-deal test,
        // not a normal random deal or injected played-card/market piece.
        let ids = ["E063", "E064"];
        let mut set = card_set_for_game(2, true);
        for id in ids {
            assert!(
                set.definition(id).is_some(),
                "{id} must now be in the normal deal pool"
            );
        }
        if grant && set.definition("E115").is_none() {
            set.definitions
                .push(crate::cards::card_definition("E115").unwrap());
        }
        set.definitions
            .sort_by_key(|card| !(ids.contains(&card.id.as_str()) || (grant && card.id == "E115")));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for seat in [owner, 1 - owner] {
                hands[seat].extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            owner,
        )
        .unwrap();
        let iron = BakingSource::Minor(MinorBakingSlot::IronOven);
        let one = |source| BakingSourceAllocation { source, grain: 1 };
        assert!(game.preview_registered_baking(owner, &[one(iron)]).is_err());
        let first_round_second = if grant {
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E115".into(),
                },
            )
        } else {
            (Space::ClayPit, Detail::None)
        };
        for (first, first_detail, second, second_detail) in [
            (
                Space::ResourceMarket,
                Detail::None,
                first_round_second.0,
                first_round_second.1,
            ),
            (
                Space::ResourceMarket,
                Detail::None,
                Space::ClayPit,
                Detail::None,
            ),
            (
                Space::ResourceMarket,
                Detail::None,
                Space::GrainSeeds,
                Detail::None,
            ),
            (
                Space::MajorImprovement,
                Detail::PlayMinor {
                    card_id: "E063".into(),
                },
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "E064".into(),
                },
            ),
            (
                Space::ClayPit,
                Detail::None,
                Space::GrainSeeds,
                Detail::None,
            ),
            (
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
                Space::GrainSeeds,
                Detail::None,
            ),
        ]
        .into_iter()
        .take(rounds)
        {
            for (space, detail) in [
                (first, first_detail),
                (Space::Fishing, Detail::None),
                (second, second_detail),
                (Space::Forest, Detail::None),
            ] {
                game.apply(Action { space, detail }).unwrap();
            }
        }
        game
    }

    #[test]
    fn actual_minor_oven_ownership_is_dealt_and_quoted_only_after_play() {
        use crate::model::Game;
        use crate::predicate_expr::{CountSource, PredicateContext};
        let registry = crate::registry::build_default_registry().unwrap();
        let ids = ["E063", "E064", "D059"];
        for players in 2..=4 {
            let pool = crate::registry::CardPool::new(&registry, players);
            for id in ids {
                let card = registry
                    .get_by_external(id)
                    .expect("typed minor oven definition");
                assert!(
                    pool.contains(card.id),
                    "{id} must be dealt through the normal pool at {players} players"
                );
            }
        }

        let game = real_oven_game(6, false);
        let iron = BakingSource::Minor(MinorBakingSlot::IronOven);
        let simple = BakingSource::Minor(MinorBakingSlot::SimpleOven);
        let pot = BakingSource::Major(Improvement::Fireplace2);
        let one = |source| BakingSourceAllocation { source, grain: 1 };
        assert_eq!(game.public.round, 7);
        let owner = &game.public.players[0];
        assert_eq!(owner.improvements, vec![Improvement::Fireplace2]);
        assert_eq!(game.public.improvement_market.len(), 9);
        assert_eq!(owner.supply.grain, 3);
        let context = PredicateContext::new(&game.public, game.card_set.card_set(), 0);
        assert_eq!(CountSource::BakingImprovementsInPlay.eval(&context), 3);
        assert_eq!(CountSource::MajorImprovementsInPlay.eval(&context), 1);
        assert_eq!(CountSource::CookingImprovementsInPlay.eval(&context), 1);

        let before = game.save_json().unwrap();
        let result = game
            .preview_registered_baking(0, &[one(iron), one(simple), one(pot)])
            .unwrap();
        assert_eq!(result.supply.grain, 0);
        assert_eq!(result.supply.food, owner.supply.food + 11);
        assert!(game.preview_registered_baking(1, &[one(iron)]).is_err());
        assert!(game
            .preview_registered_baking(0, &[one(iron), one(iron)])
            .is_err());
        assert!(game
            .preview_registered_baking(
                0,
                &[BakingSourceAllocation {
                    source: simple,
                    grain: 2,
                }]
            )
            .is_err());
        assert_eq!(game.save_json().unwrap(), before);

        let mut wrong = game.card_set.card_set().clone();
        let definition = wrong
            .definitions
            .iter_mut()
            .find(|card| card.id == "E063")
            .unwrap();
        definition.effects = vec![crate::cards::CardEffect::Passive {
            rule: crate::cards::PassiveRule::MinorBakingSlot(MinorBakingSlot::SimpleOven),
        }];
        assert_eq!(owned_baking_count(&wrong, owner), 2);
        assert!(!owns_baking_source(&wrong, owner, iron));
        let loaded = Game::load_json(&before).unwrap();
        assert_eq!(loaded.public, game.public);
        assert_eq!(
            owned_baking_count(loaded.card_set.card_set(), &loaded.public.players[0]),
            3
        );
    }

    #[test]
    fn registered_oven_only_grain_utilization_is_real_and_replayable() {
        use crate::engine::{Action, Detail};
        use crate::model::{Game, Space};
        let mut game = real_oven_game(4, false);
        assert_eq!(game.public.round, 5);
        assert!(game.public.players[0].improvements.is_empty());
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));
        let iron = BakingSourceAllocation {
            source: BakingSource::Minor(MinorBakingSlot::IronOven),
            grain: 1,
        };
        let before = game.save_json().unwrap();
        for baking in [
            vec![],
            vec![iron, iron],
            vec![BakingSourceAllocation { grain: 2, ..iron }],
        ] {
            assert!(game
                .apply_with_decisions(Action {
                    space: Space::GrainUtilization,
                    detail: Detail::BakeWithSources { baking },
                })
                .is_err());
            assert_eq!(game.save_json().unwrap(), before);
        }
        let detail = Detail::BakeWithSources { baking: vec![iron] };
        assert!(game
            .apply_with_decisions(Action {
                space: Space::DayLaborer,
                detail: detail.clone()
            })
            .is_err());
        assert_eq!(game.save_json().unwrap(), before);
        let nested = Detail::WithConstructionPayment {
            detail: Box::new(Detail::None),
            payment: crate::engine::ConstructionPayment::B150MoveToOther {
                second: Box::new(Action {
                    space: Space::GrainUtilization,
                    detail: detail.clone(),
                }),
            },
        };
        assert!(game
            .apply_with_decisions(Action {
                space: Space::FarmExpansion,
                detail: nested
            })
            .is_err());
        assert_eq!(game.save_json().unwrap(), before);
        let food = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::GrainUtilization,
            detail,
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].supply.food, food + 6);
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        assert_eq!(game.public.active_player, 1);
        assert!(game.public.used.contains(&Space::GrainUtilization));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    #[test]
    fn mixed_oven_ordinary_and_e115_granted_bakes_use_same_actual_receipts() {
        use crate::engine::{Action, Detail};
        use crate::model::{Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        use crate::turn_flow_ops::GrantedActionKind;
        let allocation = [
            BakingSource::Minor(MinorBakingSlot::IronOven),
            BakingSource::Minor(MinorBakingSlot::SimpleOven),
            BakingSource::Major(Improvement::Fireplace2),
        ]
        .into_iter()
        .map(|source| BakingSourceAllocation { source, grain: 1 })
        .collect::<Vec<_>>();
        let mut ordinary = real_oven_game(6, false);
        let food = ordinary.public.players[0].supply.food;
        ordinary
            .apply(Action {
                space: Space::GrainUtilization,
                detail: Detail::BakeWithSources {
                    baking: allocation.clone(),
                },
            })
            .unwrap();
        assert_eq!(ordinary.public.players[0].supply.food, food + 11);
        assert_eq!(ordinary.public.players[0].supply.grain, 0);
        assert_eq!(
            Game::load_json(&ordinary.save_json().unwrap())
                .unwrap()
                .public,
            ordinary.public
        );

        let mut granted = real_oven_game(6, true);
        let food = granted.public.players[0].supply.food;
        let grain = granted.public.players[0].supply.grain;
        assert_eq!(grain, 3);
        let transition = granted
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(ref pending)
            if matches!(&pending.kind, PendingKind::GrantedAction {
                source_card, action: GrantedActionKind::BakeBread, ..
            } if source_card == "E115")));
        let paused = granted.save_json().unwrap();
        let mut forged = granted.clone();
        let pending = forged.pending_mut().unwrap();
        if let PendingKind::GrantedAction { source_card, .. } = &mut pending.kind {
            *source_card = "E064".to_owned();
        }
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
        assert!(forged
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::BakeWithSources {
                    baking: allocation.clone()
                }),
            })
            .is_err());
        let mut declined = granted.clone();
        declined
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .unwrap();
        assert_eq!(declined.public.players[0].supply.grain, grain + 1);
        assert_eq!(declined.public.players[0].supply.food, food);
        assert!(granted
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::BakeWithSources {
                    baking: vec![allocation[0], allocation[0]]
                }),
            })
            .is_err());
        assert_eq!(granted.save_json().unwrap(), paused);
        granted = Game::load_json(&paused).unwrap();
        granted
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::BakeWithSources { baking: allocation }),
            })
            .unwrap();
        assert_eq!(granted.public.players[0].supply.food, food + 11);
        assert_eq!(granted.public.players[0].supply.grain, grain - 2);
        assert!(granted.public.used.contains(&Space::GrainSeeds));
        assert!(!granted.public.used.contains(&Space::GrainUtilization));
        assert_eq!(granted.public.workers_placed, vec![1, 0]);
        assert_eq!(granted.public.active_player, 1);
        assert_eq!(
            Game::load_json(&granted.save_json().unwrap())
                .unwrap()
                .public,
            granted.public
        );
    }

    #[test]
    fn physical_only_e115_grant_also_rejects_a_forged_saved_source() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        let mut set = card_set_for_game(2, true);
        if set.definition("E115").is_none() {
            set.definitions
                .push(crate::cards::card_definition("E115").unwrap());
        }
        set.definitions.sort_by_key(|card| card.id != "E115");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        assert!(set.definition("E063").is_some());
        assert!(set.definition("E064").is_some());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (first, first_detail, second, second_detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "E115".into(),
                },
                Space::ClayPit,
                Detail::None,
            ),
            (
                Space::DayLaborer,
                Detail::None,
                Space::ClayPit,
                Detail::None,
            ),
            (
                Space::DayLaborer,
                Detail::None,
                Space::GrainSeeds,
                Detail::None,
            ),
            (
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
                Space::MeetingPlace,
                Detail::None,
            ),
        ] {
            for (space, detail) in [
                (first, first_detail),
                (Space::Fishing, Detail::None),
                (second, second_detail),
                (Space::Forest, Detail::None),
            ] {
                game.apply(Action { space, detail }).unwrap();
            }
        }
        assert_eq!(game.public.round, 5);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainSeeds,
                detail: Detail::None,
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Paused(ref p) if matches!(&p.kind,
            PendingKind::GrantedAction { source_card, .. } if source_card == "E115"))
        );
        let saved = game.save_json().unwrap();
        let mut forged = game.clone();
        if let PendingKind::GrantedAction { source_card, .. } =
            &mut forged.pending_mut().unwrap().kind
        {
            *source_card = "E064".into();
        }
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
        game = Game::load_json(&saved).unwrap();
        let food = game.public.players[0].supply.food;
        let grain = game.public.players[0].supply.grain;
        game.resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Major(Improvement::Fireplace2),
                    grain: 1,
                }],
            }),
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.food, food + 2);
        assert_eq!(game.public.players[0].supply.grain, grain - 1);
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    pub(crate) fn final_oven_choice_game(
        owner: usize,
        occupation: &str,
        grain_seed_grant: bool,
    ) -> crate::model::Game {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        let opponent = 1 - owner;
        let mut set = card_set_for_game(2, true);
        let featured = ["E063", "E064", occupation];
        for id in featured {
            if set.definition(id).is_none() {
                set.definitions
                    .push(crate::cards::card_definition(id).unwrap());
            }
        }
        set.definitions
            .sort_by_key(|card| !featured.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for seat in [owner, opponent] {
                hands[seat].extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            owner,
        )
        .unwrap();
        for round in 1..=3 {
            let second = match round {
                1 => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: occupation.into(),
                    },
                ),
                2 => (Space::ClayPit, Detail::None),
                _ => (Space::GrainSeeds, Detail::None),
            };
            for (seat, space, detail) in [
                (owner, Space::ResourceMarket, Detail::None),
                (opponent, Space::Fishing, Detail::None),
                (owner, second.0, second.1),
                (
                    opponent,
                    if round == 3 {
                        Space::MeetingPlace
                    } else {
                        Space::Forest
                    },
                    Detail::None,
                ),
            ] {
                assert_eq!(game.public.active_player, seat);
                game.apply(Action { space, detail }).unwrap();
            }
        }
        assert_eq!(game.public.round, 4);
        assert_eq!(game.public.active_player, opponent);
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .unwrap();
        if grain_seed_grant {
            // Headless ordinary purchase declines the new oven grant, so the
            // real last-worker Grain Seeds still has a separate E115 choice.
            game.apply(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: "E063".into(),
                },
            })
            .unwrap();
        } else {
            game.apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        }
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, owner);
        assert!(game.will_harvest_after_work());
        game
    }

    #[test]
    fn oven_paid_on_play_grants_own_source_and_resumes_once_without_fake_action() {
        use crate::engine::{Action, Detail};
        use crate::model::{Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};
        let mut game = real_oven_game(3, false);
        let stone = game.public.players[0].supply.stone;
        let grain = game.public.players[0].supply.grain;
        let food = game.public.players[0].supply.food;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::PlayMinor {
                    card_id: "E063".into(),
                },
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(ref pending)
            if matches!(&pending.kind, PendingKind::GrantedAction {
                source_card, ..
            } if source_card == "E063")));
        assert_eq!(game.public.players[0].supply.stone, stone - 3);
        assert_eq!(game.public.players[0].supply.grain, grain);
        assert_eq!(game.public.players[0].card_points, 2);
        let paused = game.save_json().unwrap();
        let mut invalid = game.clone();
        assert!(invalid
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::Sow {
                    plantings: vec![],
                    bake: 1
                }),
            })
            .is_err());
        assert_eq!(invalid.save_json().unwrap(), paused);
        let mut forged = game.clone();
        forged.pending_mut().unwrap().context["minor_oven_on_play"] = serde_json::json!(false);
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());

        let mut declined = Game::load_json(&paused).unwrap();
        declined
            .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
            .unwrap();
        assert_eq!(declined.public.players[0].supply.grain, grain);
        assert_eq!(declined.public.workers_placed, vec![1, 0]);
        declined
            .apply(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .unwrap();
        declined
            .apply_with_decisions(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "E064".into(),
                },
            })
            .unwrap();
        assert!(declined.pending().is_some_and(|p| matches!(&p.kind,
            PendingKind::GrantedAction { source_card, .. } if source_card == "E064")));
        let after_purchase = declined.public.players[0].supply.food;
        declined
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::BakeWithSources {
                    baking: vec![BakingSourceAllocation {
                        // E064's grant may use the earlier owned E063, not just itself.
                        source: BakingSource::Minor(MinorBakingSlot::IronOven),
                        grain: 1,
                    }],
                }),
            })
            .unwrap();
        assert_eq!(declined.public.players[0].supply.food, after_purchase + 6);
        assert_eq!(declined.public.workers_placed, vec![2, 1]);
        assert_eq!(
            Game::load_json(&declined.save_json().unwrap())
                .unwrap()
                .public,
            declined.public
        );

        game = Game::load_json(&paused).unwrap();
        game.resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Minor(MinorBakingSlot::IronOven),
                    grain: 1,
                }],
            }),
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.grain, grain - 1);
        assert_eq!(game.public.players[0].supply.food, food + 6);
        assert_eq!(game.public.workers_placed, vec![1, 0]);
        assert!(!game.public.used.contains(&Space::GrainUtilization));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }

    pub(crate) fn final_b025_minor_oven_game(owner: usize) -> crate::model::Game {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let opponent = 1 - owner;
        let mut set = card_set_for_game(2, true);
        let featured = ["B025", "E064", "A104"];
        set.definitions
            .sort_by_key(|card| !featured.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for seat in [owner, opponent] {
                hands[seat].extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            owner,
        )
        .unwrap();
        for (first, second, detail, opponent_last) in [
            (
                Space::Forest,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B025".into(),
                },
                Space::ReedBank,
            ),
            (
                Space::ClayPit,
                Space::DayLaborer,
                Detail::None,
                Space::Forest,
            ),
            (
                Space::GrainSeeds,
                Space::DayLaborer,
                Detail::None,
                Space::MeetingPlace,
            ),
        ] {
            for (seat, space, detail) in [
                (owner, first, Detail::None),
                (opponent, Space::Fishing, Detail::None),
                (owner, second, detail),
                (opponent, opponent_last, Detail::None),
            ] {
                assert_eq!(game.public.active_player, seat);
                game.apply(Action { space, detail }).unwrap();
            }
        }
        assert_eq!(game.public.round, 4);
        for (seat, space, detail) in [
            (opponent, Space::Fishing, Detail::None),
            (
                owner,
                Space::MajorImprovement,
                Detail::PlayMinor {
                    card_id: "E064".into(),
                },
            ),
            (opponent, Space::Forest, Detail::None),
        ] {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.active_player, owner);
        assert!(game.will_harvest_after_work());
        assert!(game.public.players[owner].improvements.is_empty());
        assert_eq!(game.public.players[owner].supply.grain, 1);
        game
    }

    /// Real-play fixture for the C025 canonical route (Issue #3454): the
    /// owner has played Steam Machine, holds exactly 2 grain entering
    /// round 7, and is to move with the round's last worker unplaced
    /// while the opponent has already placed both workers, so
    /// `will_harvest_after_work()` holds for the owner's final placement.
    /// Playing Forest (an accumulation space) as that last worker must
    /// pause with the C025 Bake Bread decision before the round-7
    /// harvest. `registered` picks the owned oven: E064's minor slot
    /// (1 grain -> 3 food) or a bought Fireplace2 (2 grain -> 4 food).
    /// Every round is driven by per-seat move queues. The opponent
    /// starts round 1 and takes MeetingPlace in round 6, so round 7
    /// also starts with the opponent (MeetingPlace user becomes the
    /// next round's start player) and the scripted order above holds.
    pub(crate) fn final_c025_game(owner: usize, registered: bool) -> crate::model::Game {
        final_c025_game_inner(owner, registered, false, false)
    }

    /// Like [`final_c025_game`] with the physical Fireplace2, except the
    /// owner also plays the bake-exchange card C061 (round 5, at the
    /// MeetingPlace visit the script already contains). Playing it through
    /// the engine keeps the card history consistent, unlike pushing it into
    /// `played_cards`.
    pub(crate) fn final_c025_exchange_game(owner: usize) -> crate::model::Game {
        final_c025_game_inner(owner, false, true, false)
    }

    /// Exact P1 reproduction fixture: real default 2p card pool (no E064 or
    /// out-of-pool injection), C025 and C061 played through the engine,
    /// ClayOven only (capacity 1 grain -> 5 food), and 2 grain entering
    /// round 7 before the owner's final Forest placement.
    pub(crate) fn final_c025_clay_oven_exchange_game(owner: usize) -> crate::model::Game {
        final_c025_game_inner(owner, false, true, true)
    }

    /// Like [`final_c025_exchange_game`], using E064 (injected for test
    /// coverage only because E064 is held from the default pool) with C061.
    pub(crate) fn final_c025_minor_oven_exchange_game(owner: usize) -> crate::model::Game {
        final_c025_game_inner(owner, true, true, false)
    }

    fn final_c025_game_inner(
        owner: usize,
        registered: bool,
        exchange: bool,
        clay_oven: bool,
    ) -> crate::model::Game {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Improvement, Space};
        use std::collections::VecDeque;

        let opponent = 1 - owner;
        let mut set = crate::cards::card_set_for_game(2, true);
        if registered && set.definition("E064").is_none() {
            set.definitions
                .push(crate::cards::card_definition("E064").unwrap());
        }
        let featured: &[&str] = if exchange && registered {
            &["C025", "C061", "E064"]
        } else if exchange {
            &["C025", "C061"]
        } else if registered {
            &["C025", "E064"]
        } else {
            &["C025"]
        };
        set.definitions
            .sort_by_key(|card| !featured.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 2];
        for kind in [
            crate::cards::CardKind::Occupation,
            crate::cards::CardKind::MinorImprovement,
        ] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for seat in [owner, opponent] {
                hands[seat].extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            opponent,
        )
        .unwrap();

        let mut owner_q: VecDeque<(Space, Detail)> = VecDeque::new();
        let mut opponent_q: VecDeque<(Space, Detail)> = VecDeque::new();
        let drive = |game: &mut Game,
                     owner_q: &mut VecDeque<(Space, Detail)>,
                     opponent_q: &mut VecDeque<(Space, Detail)>| {
            loop {
                let seat = game.public.active_player;
                let queue = if seat == owner {
                    &mut *owner_q
                } else {
                    &mut *opponent_q
                };
                let Some((space, detail)) = queue.pop_front() else {
                    break;
                };
                game.apply(Action { space, detail }).unwrap();
            }
        };

        // Rounds 1-3: the owner plays C025 in round 1 and otherwise takes
        // accumulation spaces on a fixed per-seat script.
        for (owner_moves, opponent_moves) in [
            (
                vec![
                    (Space::Forest, Detail::None),
                    (
                        Space::MeetingPlace,
                        Detail::PlayMinor {
                            card_id: "C025".into(),
                        },
                    ),
                ],
                vec![
                    (Space::Fishing, Detail::None),
                    (Space::ReedBank, Detail::None),
                ],
            ),
            (
                vec![
                    (Space::ClayPit, Detail::None),
                    (
                        if clay_oven {
                            Space::ResourceMarket
                        } else {
                            Space::DayLaborer
                        },
                        Detail::None,
                    ),
                ],
                vec![
                    (Space::Fishing, Detail::None),
                    (Space::Forest, Detail::None),
                ],
            ),
            (
                vec![
                    (Space::ClayPit, Detail::None),
                    (Space::MeetingPlace, Detail::None),
                ],
                vec![
                    (Space::Fishing, Detail::None),
                    (Space::DayLaborer, Detail::None),
                ],
            ),
        ] {
            owner_q.extend(owner_moves);
            opponent_q.extend(opponent_moves);
            drive(&mut game, &mut owner_q, &mut opponent_q);
        }
        assert_eq!(game.public.round, 4);

        // Round 4: the owner buys the oven; the round's last worker lands
        // on a non-accumulation space, so C025 must stay silent here.
        owner_q.extend([
            (
                Space::MajorImprovement,
                if registered {
                    Detail::PlayMinor {
                        card_id: "E064".into(),
                    }
                } else {
                    Detail::Buy {
                        improvement: if clay_oven {
                            Improvement::ClayOven
                        } else {
                            Improvement::Fireplace2
                        },
                        instant_bake: 0,
                    }
                },
            ),
            (Space::DayLaborer, Detail::None),
        ]);
        opponent_q.extend([
            (Space::Fishing, Detail::None),
            (Space::Forest, Detail::None),
        ]);
        drive(&mut game, &mut owner_q, &mut opponent_q);
        assert_eq!(game.public.round, 5);
        assert!(game.public.players[owner]
            .played_cards
            .iter()
            .any(|id| id == "C025"));

        // Round 5: when ClayOven spent all 3 clay, visit ClayPit to gather
        // the 1 clay needed for C061 (leaving 1 clay spare); otherwise take
        // the first grain here (kept at zero through round 4 so E064's
        // on-play bake has nothing to consume). MeetingPlace keeps round 6
        // starting with the owner.
        owner_q.extend([
            (
                if clay_oven {
                    Space::ClayPit
                } else {
                    Space::GrainSeeds
                },
                Detail::None,
            ),
            (
                Space::MeetingPlace,
                if exchange {
                    Detail::PlayMinor {
                        card_id: "C061".into(),
                    }
                } else {
                    Detail::None
                },
            ),
        ]);
        opponent_q.extend([
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
        ]);
        drive(&mut game, &mut owner_q, &mut opponent_q);
        assert_eq!(game.public.round, 6);
        // Round 6: the opponent takes MeetingPlace as the round's last
        // placement, so round 7 starts with the opponent and the R7
        // scripted order below (opponent, owner, opponent) holds.
        // Owner's second placement must not be an accumulation space:
        // as the round's last owner placement it would fire C025 here.
        owner_q.extend([
            (
                if clay_oven {
                    Space::GrainSeeds
                } else {
                    Space::DayLaborer
                },
                Detail::None,
            ),
            (
                if clay_oven {
                    Space::DayLaborer
                } else {
                    Space::ResourceMarket
                },
                Detail::None,
            ),
        ]);
        opponent_q.extend([
            (Space::Fishing, Detail::None),
            (Space::MeetingPlace, Detail::None),
        ]);
        drive(&mut game, &mut owner_q, &mut opponent_q);
        assert_eq!(game.public.round, 7);
        // Round 7: with the opponent starting, the scripted order is
        // opponent, owner, opponent — the owner's first worker takes the
        // second grain and the Forest placement that must trigger C025
        // is left to the caller as the round's final placement.
        owner_q.push_back((Space::GrainSeeds, Detail::None));
        opponent_q.extend([
            (Space::Fishing, Detail::None),
            (Space::ReedBank, Detail::None),
        ]);
        drive(&mut game, &mut owner_q, &mut opponent_q);
        assert_eq!(game.public.round, 7);
        assert_eq!(game.public.active_player, owner);
        assert_eq!(game.public.workers_placed[owner], 1);
        assert_eq!(game.public.workers_placed[opponent], 2);
        assert!(game.will_harvest_after_work());
        assert_eq!(game.public.players[owner].supply.grain, 2);
        assert!(game.public.players[owner]
            .played_cards
            .iter()
            .any(|id| id == "C025"));
        game
    }

    #[test]
    fn a024_farmland_uses_owned_minor_oven_without_second_worker() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut set = card_set_for_game(2, true);
        assert!(set.definition("E064").is_some());
        let required = ["A104", "A105", "A024", "E064"];
        set.definitions
            .sort_by_key(|card| !required.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3600,
                additional_action_space_enabled: true,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (first, first_detail, second, second_detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A104".into(),
                },
                Space::Forest,
                Detail::None,
            ),
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A105".into(),
                },
                Space::ClayPit,
                Detail::None,
            ),
            (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "A024".into(),
                },
                Space::GrainSeeds,
                Detail::None,
            ),
            (
                Space::MajorImprovement,
                Detail::PlayMinor {
                    card_id: "E064".into(),
                },
                Space::DayLaborer,
                Detail::None,
            ),
        ] {
            for (space, detail) in [
                (first, first_detail),
                (Space::Fishing, Detail::None),
                (second, second_detail),
                (Space::ReedBank, Detail::None),
            ] {
                game.apply(Action { space, detail }).unwrap();
            }
        }
        assert_eq!(game.public.round, 5);
        assert!(game.public.players[0].improvements.is_empty());
        assert_eq!(game.public.players[0].supply.grain, 1);
        let cell = game.public.players[0]
            .farm
            .iter()
            .enumerate()
            .find_map(|(cell, _)| {
                let mut probe = game.clone();
                probe
                    .apply(Action {
                        space: Space::Farmland,
                        detail: Detail::Plow { cell },
                    })
                    .ok()
                    .map(|_| cell)
            })
            .expect("legal plow");
        let step = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell },
            })
            .unwrap();
        assert!(matches!(step, Transition::Paused(ref pending)
            if matches!(&pending.kind, PendingKind::BakeBread { source_card, .. }
                if source_card == "A024")));
        let paused = game.save_json().unwrap();
        let mut forged = game.clone();
        let pending = forged.pending_mut().unwrap();
        if let PendingKind::BakeBread { source_card, .. } = &mut pending.kind {
            *source_card = "E064".to_owned();
        }
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
        let mut restored = Game::load_json(&paused).unwrap();
        let mut declined = restored.clone();
        declined
            .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: false })
            .unwrap();
        restored
            .resolve_pending_and_resume(PendingResolution::BakeBread { confirmed: true })
            .unwrap();
        assert_eq!(declined.public.players[0].supply.grain, 1);
        assert_eq!(restored.public.players[0].supply.grain, 0);
        assert_eq!(
            restored.public.players[0].supply.food,
            declined.public.players[0].supply.food + 3
        );
        assert_eq!(restored.public.workers_placed, vec![1, 0]);
        assert_eq!(restored.public.active_player, 1);
        assert!(!restored.public.used.contains(&Space::GrainUtilization));
        assert_eq!(
            Game::load_json(&restored.save_json().unwrap())
                .unwrap()
                .public,
            restored.public
        );
    }

    #[test]
    fn b130_actual_sibling_bake_uses_registered_minor_source_once() {
        use crate::cards::{card_set_for_game, CardKind};
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut set = card_set_for_game(3, true);
        let featured = ["B130", "E064"];
        set.definitions
            .sort_by_key(|card| !featured.contains(&card.id.as_str()));
        let mut hands = vec![Vec::new(); 3];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut definitions = set.definitions.iter().filter(|card| card.kind == kind);
            for hand in &mut hands {
                hand.extend(definitions.by_ref().take(7).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3600,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for (space, detail) in [
            (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "B130".into(),
                },
            ),
            (Space::Fishing, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Forest, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::Forest, Detail::None),
            (Space::GrainSeeds, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::Forest, Detail::None),
            (Space::Fishing, Detail::None),
            (Space::ClayPit, Detail::None),
            (Space::DayLaborer, Detail::None),
            (Space::ReedBank, Detail::None),
            (Space::GrainSeeds, Detail::None),
        ] {
            game.apply(Action { space, detail }).unwrap();
        }
        assert_eq!(game.public.round, 4);
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "E064".into(),
            },
        })
        .unwrap();
        for space in [Space::Fishing, Space::ClayPit] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert!(game.public.players[0].improvements.is_empty());
        let cell = crate::engine::single_cell_pasture(&game.public.players[0]).unwrap();
        let step = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![cell]],
                },
            })
            .unwrap();
        assert!(matches!(&step,Transition::Paused(p)
            if matches!(&p.kind,PendingKind::Custom {source_card,..} if source_card=="B130")));
        let saved = game.save_json().unwrap();
        let mut forged = game.clone();
        if let PendingKind::Custom { source_card, .. } = &mut forged.pending_mut().unwrap().kind {
            *source_card = "E064".into();
        }
        assert!(Game::load_json(&forged.save_json().unwrap()).is_err());
        let mut game = Game::load_json(&saved).unwrap();
        let food = game.public.players[0].supply.food;
        let entry = BakingSourceAllocation {
            source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
            grain: 1,
        };
        let answer = |baking| PendingResolution::Custom {
            payload: serde_json::json!({
                "confirmed":true,"detail":Detail::BakeWithSources {baking}
            }),
        };
        assert!(game
            .resolve_pending_and_resume(answer(vec![entry, entry]))
            .is_err());
        assert_eq!(game.save_json().unwrap(), saved);
        let mut declined = game.clone();
        declined
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed":false}),
            })
            .unwrap();
        assert!(declined.public.used.contains(&Space::Fencing));
        game.resolve_pending_and_resume(answer(vec![entry]))
            .unwrap();
        assert_eq!(game.public.players[0].supply.food, food + 2);
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::GrainUtilization));
        assert!(!game.public.used.contains(&Space::Fencing));
        assert_eq!(
            Game::load_json(&game.save_json().unwrap()).unwrap().public,
            game.public
        );
    }
}
