//! Harvest-window offers at the field, breeding, and end-of-harvest stages.

use super::super::*;

impl Game {
    pub(super) fn apply_harvest_bonus_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        let round = self.public.round;
        let player = &mut self.public.players[pending.player];
        if payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::FieldPhaseAfterFields
            || !payload.offer.optional
            || !payload.follow_up_choices.is_empty()
            || !payload.offer.discard_down_to.is_empty()
            || !matches!(
                &pending.continuation,
                crate::pending::Continuation::HarvestWindow(window)
                    if window.round == round
                        && window.paused_stage == HarvestSubStage::FieldPhaseAfterFields
            )
            || !player.played_cards.contains(&payload.offer.card_id)
        {
            return Err("bonus-point exchange requires its active field offer".into());
        }
        let rule =
            crate::harvest::field_bonus_exchange_rule(&self.card_set, &payload.offer.card_id)
                .ok_or("bonus-point exchange requires a valid played card")?;
        if choice == HarvestDecisionChoice::Accept {
            let other_gain = rule.other_players_gain;
            crate::bonus_scoring_ops::apply_harvest_bonus_exchange(player, rule, 1)?;
            if let Some((good, amount)) = other_gain {
                let owner = pending.player;
                for (i, other) in self.public.players.iter_mut().enumerate() {
                    if i != owner {
                        let next = other
                            .supply
                            .get(good)
                            .checked_add(amount)
                            .ok_or("resource overflow")?;
                        other.supply.set(good, next);
                    }
                }
            }
        }
        Ok(())
    }

    /// Compatibility with the existing site-only answer. New owner choices
    /// use the explicit Plant payload and share the same validation.
    pub(super) fn apply_c071_sow_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
        sites: &[usize],
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::HarvestDecisionChoice;
        if choice == HarvestDecisionChoice::Decline {
            return self.apply_c071_sow_plantings(pending, None);
        }
        let plantings: Vec<_> = sites
            .iter()
            .map(|site| {
                payload
                    .valid_sow_plantings
                    .iter()
                    .find(|planting| planting.cell == *site)
                    .cloned()
                    .ok_or("chosen sow site was not offered by the harvest decision")
            })
            .collect::<std::result::Result<_, _>>()?;
        self.apply_c071_sow_plantings(pending, Some(&plantings))
    }

    /// A genuine breeding-phase Sow grant must preserve the chosen crop,
    /// not reconstruct the first (grain) option for a selected field.
    pub(super) fn apply_c071_sow_plantings(
        &mut self,
        pending: &PendingDecision,
        plantings: Option<&[crate::engine::Plant]>,
    ) -> Result<(), String> {
        let offered = pending
            .c071_sow_options()
            .ok_or("C071 sow requires its breeding-phase harvest offer")?;
        if !matches!(&pending.continuation, crate::pending::Continuation::HarvestWindow(window)
            if window.round == self.public.round)
        {
            return Err("C071 sow offer is from another round".into());
        }
        let owner = pending.player;
        let player = self.public.players.get(owner).ok_or("invalid C071 owner")?;
        if self.card_set.definition("C071").is_none()
            || !player.played_cards.iter().any(|id| id == "C071")
            || player.c108_next_harvest_skip.armed
        {
            return Err("C071 sow requires the played C071 owner".into());
        }
        let Some(plantings) = plantings else {
            return Ok(());
        };
        if plantings.is_empty() {
            return Ok(());
        }
        if plantings.iter().any(|planting| !offered.contains(planting)) {
            return Err("chosen sow planting was not offered by the harvest decision".into());
        }
        crate::engine::sow(&mut self.public.players[owner], plantings)?;
        let player = &self.public.players[owner];
        let sow_payload =
            crate::sow_hooks::SowPayload::from_plantings(player, None, false, plantings, &[]);
        self.dispatch_after_sow_with_payload(owner, sow_payload)
    }

    pub(super) fn apply_harvest_breeding_buy_offer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        let round = self.public.round;
        let harvest_idx = crate::harvest::harvest_index_for_round(round)
            .ok_or("breeding-phase buy requires a harvest round")?;
        let player = &mut self.public.players[pending.player];
        if payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::BreedingPhase
            || !player
                .played_cards
                .iter()
                .any(|id| id == &payload.offer.card_id)
        {
            return Err("breeding-phase buy requires a valid played card".into());
        }
        let (costs, gain_good, gain_amount) =
            crate::harvest::breeding_optional_buy_rule(&self.card_set, &payload.offer.card_id)
                .ok_or("breeding-phase buy requires a matching card effect")?;
        // C108 居候: the owner's breeding phase is skipped in this harvest,
        // so a C124 offer that somehow reaches resolution cannot buy.
        if player.c108_next_harvest_skip.armed {
            return Ok(());
        }
        if choice == HarvestDecisionChoice::Accept {
            player.supply.pay(Good::Food, costs[harvest_idx])?;
            player
                .supply
                .set(gain_good, player.supply.get(gain_good) + gain_amount);
        }
        Ok(())
    }

    /// D132 隠れ農夫 (Hide Farmer): commit the owner's scoring-time
    /// exemption. Accepting pays 1 food per selected unused farm space and
    /// records the count once on
    /// `Player::unused_space_food_exemptions`; declining (or an empty
    /// selection) commits nothing. The decision must still be its own
    /// round-14 EndOfHarvest offer held by a D132 owner, and every named
    /// cell must be one of the owner's unused scoring spaces at resolution
    /// time, so a stale or tampered answer is refused instead of buying off
    /// a used space or another player's farm.
    pub(super) fn apply_d132_unused_space_exemption(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        choice: crate::harvest_window_and_adjacency::HarvestDecisionChoice,
        sites: &[usize],
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
        if self.public.round != 14
            || self.public.finished
            || !matches!(
                &pending.continuation,
                crate::pending::Continuation::HarvestWindow(window)
                    if window.round == 14
                        && window.paused_stage == HarvestSubStage::EndOfHarvest
            )
            || payload.offer.player != pending.player
            || payload.offer.stage != HarvestSubStage::EndOfHarvest
            || payload.offer.follow_up.as_ref()
                != Some(
                    &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                        "d132_unused_space_exemption".to_string(),
                    ),
                )
        {
            return Err("unused-space exemption requires its real final harvest offer".into());
        }
        let player = &mut self.public.players[pending.player];
        if !player
            .played_cards
            .iter()
            .any(|id| id == &payload.offer.card_id)
        {
            return Err("unused-space exemption requires the played D132".into());
        }
        if choice == HarvestDecisionChoice::Decline {
            return Ok(());
        }
        crate::player_targeting::commit_unused_space_food_exemption(player, sites).map(|_| ())
    }

    /// C099 ガーデンデザイナー (Garden Designer): commit the owner's
    /// start-of-scoring food placement. Declining (or an empty allocation)
    /// commits nothing; accepting spends the placed food and records the
    /// amounts on `Player::garden_designer_food_on_fields` exactly once via
    /// `bonus_scoring_ops::apply_empty_field_food_placement` (1/4/7 food on
    /// a field scores 1/2/3 bonus points; any other count scores 0 but is
    /// still spent and still counts as planted). The decision must still be
    /// its own round-14 EndOfHarvest offer held by a C099 owner whose
    /// printed scoring hook is in the live card set, and every named cell
    /// must be one of the owner's empty fields with enough food held, so a
    /// stale or tampered answer is refused instead of placing food on a
    /// used field or spending food that is not there.
    pub(super) fn apply_c099_garden_designer(
        &mut self,
        pending: &PendingDecision,
        payload: &crate::harvest_window_and_adjacency::HarvestDecisionWindowPayload,
        placements: Option<std::collections::BTreeMap<usize, u32>>,
    ) -> Result<(), String> {
        use crate::harvest_window_and_adjacency::{HarvestFollowUpAction, HarvestSubStage};
        if self.public.round != 14
            || self.public.finished
            || !matches!(
                &pending.continuation,
                crate::pending::Continuation::HarvestWindow(window)
                    if window.round == 14
                        && window.paused_stage == HarvestSubStage::EndOfHarvest
            )
            || payload.offer.player != pending.player
            || payload.offer.card_id != "C099"
            || payload.offer.stage != HarvestSubStage::EndOfHarvest
            || payload.offer.follow_up.as_ref()
                != Some(
                    &HarvestFollowUpAction::Custom(
                        "c099_garden_designer_food_placement".to_string(),
                    ),
                )
        {
            return Err("garden designer placement requires its real final harvest offer".into());
        }
        let holds_hook = self.card_set.definition("C099").is_some_and(|def| {
            def.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::cards::CardEffect::EndGameBonus {
                        rule: crate::cards::ScoreBonusRule::GardenDesignerEmptyFieldFood
                    }
                )
            })
        });
        if !holds_hook {
            return Err("garden designer placement requires the printed C099 scoring hook".into());
        }
        let player = &mut self.public.players[pending.player];
        if !player.played_cards.iter().any(|id| id == "C099") {
            return Err("garden designer placement requires the played C099".into());
        }
        let Some(placements) = placements else {
            return Ok(());
        };
        if placements.is_empty() {
            return Ok(());
        }
        let placement =
            crate::bonus_scoring_ops::EmptyFieldFoodPlacement { placements };
        let table = crate::bonus_scoring_ops::PerFieldThresholdTable::c099_garden_designer();
        crate::bonus_scoring_ops::apply_empty_field_food_placement(player, &placement, &table)
            .map(|_| ())
    }
}
