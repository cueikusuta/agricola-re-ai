//! Observation-consistent Information-Set card tracker and determinization sampler (#223).
//!
//! Tracks strictly observable card history for one observer seat (own hand, publicly played
//! cards, known discards, and cards seen/passed during draft) without ever inspecting true
//! opponent hidden hands or the game's internal RNG seed:
//! - Rejects pool violations, duplicate card assignments, and seat-bound contradictions.
//! - Generates deterministic, observation-consistent hidden-hand determinizations suitable
//!   for multi-sample Information-Set PUCT / ISMCTS.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Location of a card whose status is known to the observer seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnownCardLocation {
    ObserverHand,
    PlayedBySeat(usize),
    Discarded,
}

/// Information-Set belief tracker for a single observer seat (#223).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfoSetCardTracker {
    pub observer_seat: usize,
    pub player_count: usize,
    pub legal_pool: BTreeSet<String>,
    pub known_locations: BTreeMap<String, KnownCardLocation>,
    /// Cards observed by the observer and passed toward a specific seat during draft.
    pub draft_passed_clues: BTreeMap<String, usize>,
}

impl InfoSetCardTracker {
    pub fn new(
        observer_seat: usize,
        player_count: usize,
        legal_pool: BTreeSet<String>,
    ) -> Result<Self, String> {
        if !(2..=4).contains(&player_count) {
            return Err(format!("player_count must be 2..=4, got {}", player_count));
        }
        if observer_seat >= player_count {
            return Err(format!(
                "observer_seat {} out of range for {} players",
                observer_seat, player_count
            ));
        }
        Ok(Self {
            observer_seat,
            player_count,
            legal_pool,
            known_locations: BTreeMap::new(),
            draft_passed_clues: BTreeMap::new(),
        })
    }

    fn verify_in_pool(&self, card_id: &str) -> Result<(), String> {
        if !self.legal_pool.contains(card_id) {
            return Err(format!("card {} is not in the legal deck pool", card_id));
        }
        Ok(())
    }

    /// Records a card in the observer's own hand.
    pub fn record_own_hand_card(&mut self, card_id: &str) -> Result<(), String> {
        self.verify_in_pool(card_id)?;
        if let Some(&existing) = self.known_locations.get(card_id) {
            if existing != KnownCardLocation::ObserverHand {
                return Err(format!(
                    "contradiction: card {} already recorded at {:?}",
                    card_id, existing
                ));
            }
        }
        self.known_locations
            .insert(card_id.to_string(), KnownCardLocation::ObserverHand);
        self.draft_passed_clues.remove(card_id);
        Ok(())
    }

    /// Records a card publicly played by `seat`.
    pub fn record_public_played_card(&mut self, seat: usize, card_id: &str) -> Result<(), String> {
        self.verify_in_pool(card_id)?;
        if seat >= self.player_count {
            return Err(format!("seat {} out of range", seat));
        }
        if let Some(&existing) = self.known_locations.get(card_id) {
            let valid_transition = existing == KnownCardLocation::PlayedBySeat(seat)
                || (seat == self.observer_seat && existing == KnownCardLocation::ObserverHand);
            if !valid_transition {
                return Err(format!(
                    "contradiction: card {} played by seat {} but known at {:?}",
                    card_id, seat, existing
                ));
            }
        }
        self.known_locations
            .insert(card_id.to_string(), KnownCardLocation::PlayedBySeat(seat));
        self.draft_passed_clues.remove(card_id);
        Ok(())
    }

    /// Records a card publicly known to be discarded / unused.
    pub fn record_known_discarded_card(&mut self, card_id: &str) -> Result<(), String> {
        self.verify_in_pool(card_id)?;
        if let Some(&existing) = self.known_locations.get(card_id) {
            if existing != KnownCardLocation::Discarded {
                return Err(format!(
                    "contradiction: card {} cannot be discarded while at {:?}",
                    card_id, existing
                ));
            }
        }
        self.known_locations
            .insert(card_id.to_string(), KnownCardLocation::Discarded);
        self.draft_passed_clues.remove(card_id);
        Ok(())
    }

    /// Records that the observer saw `card_id` during draft and passed it toward `recipient_seat`.
    pub fn record_draft_passed_card(
        &mut self,
        card_id: &str,
        recipient_seat: usize,
    ) -> Result<(), String> {
        self.verify_in_pool(card_id)?;
        if recipient_seat >= self.player_count || recipient_seat == self.observer_seat {
            return Err(format!(
                "invalid draft pass recipient_seat {}",
                recipient_seat
            ));
        }
        if !self.known_locations.contains_key(card_id) {
            self.draft_passed_clues
                .insert(card_id.to_string(), recipient_seat);
        }
        Ok(())
    }

    /// Returns all pool cards whose current location is still hidden to the observer.
    pub fn unknown_pool_cards(&self) -> Vec<String> {
        self.legal_pool
            .iter()
            .filter(|c| !self.known_locations.contains_key(*c))
            .cloned()
            .collect()
    }

    /// Samples one observation-consistent assignment of hidden opponent hands using
    /// deterministic SplitMix64 shuffling. Never duplicates any known or sampled card.
    pub fn sample_consistent_opponent_hands(
        &self,
        opponent_hand_sizes: &BTreeMap<usize, usize>,
        sample_seed: u64,
    ) -> Result<BTreeMap<usize, Vec<String>>, String> {
        let mut total_needed = 0usize;
        for (&seat, &size) in opponent_hand_sizes {
            if seat >= self.player_count || seat == self.observer_seat {
                return Err(format!("invalid opponent seat {}", seat));
            }
            total_needed += size;
        }
        let mut pool = self.unknown_pool_cards();
        if pool.len() < total_needed {
            return Err(format!(
                "insufficient unknown pool cards: need {}, have {}",
                total_needed,
                pool.len()
            ));
        }

        // Deterministic Fisher-Yates shuffle via SplitMix64
        let mut state = sample_seed ^ 0x9e3779b97f4a7c15;
        for i in (1..pool.len()).rev() {
            let j = (splitmix64_next(&mut state) as usize) % (i + 1);
            pool.swap(i, j);
        }

        let mut assigned: BTreeMap<usize, Vec<String>> = opponent_hand_sizes
            .keys()
            .map(|&s| (s, Vec::new()))
            .collect();
        let mut used = BTreeSet::new();

        // First place draft-passed clues onto their hinted seat if capacity remains.
        for card in &pool {
            if let Some(&hint_seat) = self.draft_passed_clues.get(card) {
                if let Some(&limit) = opponent_hand_sizes.get(&hint_seat) {
                    if let Some(hand) = assigned.get_mut(&hint_seat) {
                        if hand.len() < limit {
                            hand.push(card.clone());
                            used.insert(card.clone());
                        }
                    }
                }
            }
        }

        // Fill remaining slots from the shuffled unknown pool.
        let mut remaining_iter = pool.into_iter().filter(|c| !used.contains(c));
        for (&seat, &limit) in opponent_hand_sizes {
            if let Some(hand) = assigned.get_mut(&seat) {
                while hand.len() < limit {
                    let card = remaining_iter
                        .next()
                        .ok_or_else(|| "pool exhausted during determinization".to_string())?;
                    hand.push(card);
                }
            }
        }

        Ok(assigned)
    }

    /// Generates `k` independent determinizations for multi-sample ISMCTS / IS-PUCT.
    pub fn sample_k_determinizations(
        &self,
        opponent_hand_sizes: &BTreeMap<usize, usize>,
        base_seed: u64,
        k: usize,
    ) -> Result<Vec<BTreeMap<usize, Vec<String>>>, String> {
        let mut out = Vec::with_capacity(k);
        for idx in 0..k {
            let seed = base_seed.wrapping_add((idx as u64).wrapping_mul(0x517cc1b727220a95));
            out.push(self.sample_consistent_opponent_hands(opponent_hand_sizes, seed)?);
        }
        Ok(out)
    }
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pool() -> BTreeSet<String> {
        (0..12).map(|i| format!("C{:02}", i)).collect()
    }

    #[test]
    fn rejects_unknown_pool_cards_and_location_contradictions() {
        let mut tracker = InfoSetCardTracker::new(0, 4, sample_pool()).expect("valid");
        assert!(tracker.record_own_hand_card("ZZ99").is_err());

        tracker.record_own_hand_card("C00").expect("own hand");
        // Another player cannot play a card that is in observer's hand
        assert!(tracker.record_public_played_card(1, "C00").is_err());
        // Observer playing their own card IS a valid transition
        tracker
            .record_public_played_card(0, "C00")
            .expect("self play");
        // Once played, cannot be discarded
        assert!(tracker.record_known_discarded_card("C00").is_err());
    }

    #[test]
    fn multi_determinization_is_consistent_duplicate_free_and_respects_draft_clues() {
        let mut tracker = InfoSetCardTracker::new(0, 4, sample_pool()).expect("valid");
        tracker.record_own_hand_card("C00").expect("own");
        tracker.record_own_hand_card("C01").expect("own");
        tracker.record_public_played_card(1, "C02").expect("played");
        tracker.record_known_discarded_card("C03").expect("discard");
        tracker.record_draft_passed_card("C04", 2).expect("clue");

        let mut sizes = BTreeMap::new();
        sizes.insert(1, 2);
        sizes.insert(2, 2);
        sizes.insert(3, 2);

        let samples = tracker
            .sample_k_determinizations(&sizes, 777, 5)
            .expect("5 determinizations");
        assert_eq!(samples.len(), 5);

        for sample in &samples {
            let mut all_sampled = BTreeSet::new();
            assert!(sample[&2].contains(&"C04".to_string()));
            for (&seat, hand) in sample {
                assert_eq!(hand.len(), sizes[&seat]);
                for card in hand {
                    assert!(!tracker.known_locations.contains_key(card));
                    assert!(all_sampled.insert(card.clone()));
                }
            }
        }
    }
}
