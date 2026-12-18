//! Prototype for the B003 work transaction. No public game state is exposed
//! here. The caller must commit the drawn option in owner-only pending state
//! before showing it, and must resume with that same option.
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Stable across full history, replay, and search clones that omit the log.
pub(crate) fn placement_slot(round: u8, workers_already_placed: u8) -> u64 {
    (u64::from(round) << 8) | u64::from(workers_already_placed)
}

/// One deterministic private draw per worker slot. The slot is the original
/// round and placement ordinal, not a continuation or policy call.
/// Sorting only gives a canonical ordering: the selected index is random.
pub(crate) fn draw_occupation(
    rules_seed: u64,
    placement_slot: u64,
    actor: usize,
    mut occupations: Vec<&str>,
) -> Option<&str> {
    if occupations.is_empty() {
        return None;
    }
    occupations.sort_unstable();
    let mixed = rules_seed
        ^ 0xB003_F918_704A_E52D
        ^ placement_slot.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (actor as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
    let mut private = ChaCha8Rng::seed_from_u64(mixed);
    Some(occupations[private.gen_range(0..occupations.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_rounds_and_ordinals_never_reuse_a_placement_slot() {
        let slots: std::collections::BTreeSet<_> = (1..=14)
            .flat_map(|round| (0..5).map(move |placed| placement_slot(round, placed)))
            .collect();
        assert_eq!(slots.len(), 70);
    }

    #[test]
    fn empty_and_singleton_are_exact() {
        assert_eq!(draw_occupation(0, 0, 0, vec![]), None);
        assert_eq!(draw_occupation(1, 0, 0, vec!["A101"]), Some("A101"));
    }

    #[test]
    fn hand_order_and_reopening_do_not_change_a_committed_draw() {
        let hand = vec!["C144", "E098", "E101", "B103", "B120", "C100", "E002"];
        let mut reversed = hand.clone();
        reversed.reverse();
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..128 {
            for actor in 0..4 {
                let result = draw_occupation(seed, 28, actor, hand.clone());
                assert_eq!(result, draw_occupation(seed, 28, actor, reversed.clone()));
                assert_eq!(result, draw_occupation(seed, 28, actor, hand.clone()));
                let result = result.unwrap();
                assert!(hand.contains(&result));
                seen.insert(result);
            }
        }
        assert_eq!(seen.len(), hand.len());
    }
}

use crate::card_zones::{hand_to_hand, handle_post_play_destination, play_from_hand, CardMoveCtx};
use crate::cards::{payer_before_card_cost, BeforeCardCostError, CardKind};
use crate::model::{Game, Good, Space};
use crate::pending::{PendingDecision, PendingKind, PendingResolution};

/// Canonical, owner-only data. Never send the whole payload with an
/// opponent observation. The answer cannot substitute a different card.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct MoonshineOffer {
    actor: usize,
    card_id: String,
    placement_slot: u64,
    food_cost: u32,
    pay_available: bool,
}
impl MoonshineOffer {
    pub(crate) fn draw(
        game: &Game,
        actor: usize,
        placement_slot: u64,
    ) -> Result<Option<Self>, String> {
        let player = game
            .public
            .players
            .get(actor)
            .ok_or("invalid Moonshine player")?;
        if !player.played_cards.iter().any(|id| id == "B003") {
            return Err("Moonshine was not played by this player".into());
        }
        let food_cost = game
            .card_set
            .definition("B003")
            .and_then(|card| {
                card.effects.iter().find_map(|effect| match effect {
                    crate::cards::CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost } => {
                        Some(*food_cost)
                    }
                    _ => None,
                })
            })
            .ok_or("missing Moonshine rule")?;
        let choices = game
            .cards
            .hands
            .get(actor)
            .ok_or("invalid Moonshine hand")?
            .iter()
            .filter(|id| {
                game.card_set
                    .definition(id)
                    .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .map(String::as_str)
            .collect();
        let Some(chosen) = draw_occupation(game.log.round_seed, placement_slot, actor, choices)
        else {
            return Ok(None);
        };
        let card = game
            .card_set
            .definition(chosen)
            .ok_or("unknown drawn occupation")?;
        let pay_available = match payer_before_card_cost(
            &game.card_set.definitions,
            card,
            player,
            game.public.card_accumulations.get(&actor),
        ) {
            Ok(payer) => payer.supply.food >= food_cost,
            Err(BeforeCardCostError::OccupationForbidden) => false,
            Err(error) => return Err(error.into()),
        };
        Ok(Some(Self {
            actor,
            card_id: chosen.to_owned(),
            placement_slot,
            food_cost,
            pay_available,
        }))
    }

    /// Serialize the fixed draw into the engine's private pending record.
    /// The caller stamps the actual worker continuation and decision ID.
    pub(crate) fn pending(&self) -> PendingDecision {
        PendingDecision::new(
            0,
            self.actor,
            PendingKind::Custom {
                source_card: "B003".into(),
                payload: serde_json::json!({"type": "b003_moonshine", "draw": self}),
            },
            String::new(),
            serde_json::json!({"phase": "After", "card_index": 0, "effect_index": 0}),
        )
    }

    pub(crate) fn read_pending(pending: &PendingDecision) -> Option<Self> {
        let PendingKind::Custom {
            source_card,
            payload,
        } = &pending.kind
        else {
            return None;
        };
        if source_card != "B003" || payload.get("type")?.as_str()? != "b003_moonshine" {
            return None;
        }
        let offer: Self = serde_json::from_value(payload.get("draw")?.clone()).ok()?;
        (offer.actor == pending.player).then_some(offer)
    }

    /// No card ID is supplied by the answer, and the viewing seat must own
    /// the decision. Browser cancellation must not roll this committed draw
    /// back to an unplayed state.
    pub(crate) fn answer(
        pending: &PendingDecision,
        viewer: usize,
        id: u64,
        pay: bool,
    ) -> Result<PendingResolution, String> {
        let offer = Self::read_pending(pending).ok_or("no Moonshine decision")?;
        if viewer != offer.actor || pending.id != id || (pay && !offer.pay_available) {
            return Err("invalid Moonshine answer".into());
        }
        Ok(PendingResolution::Custom {
            payload: serde_json::json!({"pay": pay}),
        })
    }

    pub(crate) fn headless_answer(&self) -> PendingResolution {
        PendingResolution::Custom {
            payload: serde_json::json!({"pay": self.pay_available}),
        }
    }

    pub(crate) fn can_pay(&self) -> bool {
        self.pay_available
    }

    pub(crate) fn owner_view(&self, viewer: usize, id: u64) -> Option<serde_json::Value> {
        (viewer == self.actor).then(|| {
            serde_json::json!({
                "type": "b003_moonshine", "decision_id": id,
                "drawn_card": self.card_id, "food_cost": self.food_cost,
                "pay_available": self.pay_available,
            })
        })
    }

    /// Settle the chosen occupation and then the traveling improvement,
    /// atomically. A nested canonical occupation trigger remains pending for
    /// the outer work continuation, rather than being guessed or discarded.
    pub(crate) fn settle(
        &self,
        game: &mut Game,
        pay: bool,
        space: Space,
    ) -> Result<Option<PendingDecision>, String> {
        if Self::draw(game, self.actor, self.placement_slot)?.as_ref() != Some(self) {
            return Err("Moonshine draw does not match this transaction".into());
        }
        let mut next = game.clone();
        let player = next
            .public
            .players
            .get(self.actor)
            .ok_or("invalid Moonshine player")?;
        if !player.played_cards.iter().any(|id| id == "B003")
            || !next
                .cards
                .hands
                .get(self.actor)
                .is_some_and(|hand| hand.contains(&self.card_id))
        {
            return Err("Moonshine offer no longer matches the game".into());
        }
        let occupation = next
            .card_set
            .definition(&self.card_id)
            .filter(|card| card.kind == CardKind::Occupation)
            .ok_or("invalid drawn occupation")?;
        let count = next.public.players.len();
        let mut nested = None;
        if pay {
            if !self.pay_available {
                return Err("the drawn occupation cannot be played for food".into());
            }
            let mut supply = payer_before_card_cost(
                &next.card_set.definitions,
                occupation,
                player,
                next.public.card_accumulations.get(&self.actor),
            )?
            .supply
            .clone();
            supply.pay(Good::Food, self.food_cost)?;
            next.public.players[self.actor].supply = supply;
            play_from_hand(
                &mut CardMoveCtx {
                    cards: &mut next.cards,
                    players: &mut next.public.players,
                    improvement_market: &mut next.public.improvement_market,
                },
                self.actor,
                &self.card_id,
            )
            .map_err(|error| error.to_string())?;
            crate::card_events::dispatch_play_with_accumulations_and_space(
                &next.card_set,
                self.actor,
                &self.card_id,
                self.food_cost,
                &mut next.cards,
                &mut next.public.players,
                &mut next.public.card_accumulations,
                &mut next.public.improvement_market,
                &mut next.delayed_well,
                next.public.round,
                &next.public.used,
                &mut next.event_budget,
                &mut next.public.card_uses,
                &next.card_use_limits,
                &mut nested,
                false,
                Some(space),
            )?;
            // Site Manager's rule lives in the post-work path, not the
            // generic on-play dispatcher. Offer the same typed purchase
            // after Moonshine's owner has chosen to play the occupation.
            if self.card_id == "D095" && nested.is_none() {
                let options = next.site_manager_options(self.actor)?;
                if !options.is_empty() {
                    nested = Some(PendingDecision::new(
                        0,
                        self.actor,
                        PendingKind::SiteManagerPurchase { options },
                        String::new(),
                        serde_json::Value::Null,
                    ));
                }
            }
        } else if let Some(left) =
            crate::post_play_destination::left_neighbor_seat(self.actor, count)
        {
            hand_to_hand(&mut next.cards.hands, self.actor, left, &self.card_id)
                .map_err(|error| error.to_string())?;
        }
        handle_post_play_destination(
            &mut CardMoveCtx {
                cards: &mut next.cards,
                players: &mut next.public.players,
                improvement_market: &mut next.public.improvement_market,
            },
            &next.card_set,
            self.actor,
            "B003",
            count,
        )
        .map_err(|error| error.to_string())?;
        *game = next;
        Ok(nested)
    }
}
