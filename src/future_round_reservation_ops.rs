//! Shared foundation for future-round space reservations supporting goods, animals,
//! player-chosen target rounds, and optional round-start payments (#806).

use crate::model::{Animal, Good, Supply};
use serde::{Deserialize, Serialize};

/// Final round number in Agricola Revised Edition.
pub const FINAL_ROUND: u8 = 14;

/// Payload placed onto a future round space and resolved at that round's start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReservedPayload {
    Good {
        good: Good,
        amount: u32,
    },
    Animal {
        animal: Animal,
        count: u32,
    },
    OptionalPayment {
        pay: Vec<(Good, u32)>,
        gain_good: Option<(Good, u32)>,
        gain_animal: Option<(Animal, u32)>,
    },
}

/// Strategy selecting which future rounds receive a reservation when a card is played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FutureRoundSelector {
    /// Next `count` future rounds (`current_round + 1 ..= min(14, current_round + count)`).
    NextNRounds(u8),
    /// All remaining future rounds (`current_round + 1 ..= 14`).
    AllRemainingRounds,
    /// Specific explicit rounds (only those strictly greater than `current_round` and `<= 14`).
    SpecificRounds(Vec<u8>),
    /// Player-selected future rounds (validated for uniqueness, `> current_round`, `<= 14`, and `<= max_picks`).
    PlayerChosen { max_picks: usize, chosen: Vec<u8> },
}

/// Error returned when scheduling or resolving a future-round reservation fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReservationError {
    TooManyChosenRounds {
        max_picks: usize,
        actual: usize,
    },
    InvalidTargetRound {
        round: u8,
        current_round: u8,
    },
    DuplicateTargetRound(u8),
    InsufficientGoodForPayment {
        good: Good,
        required: u32,
        available: u32,
    },
}

/// A single scheduled entry residing on a future round space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FutureRoundReservation {
    pub round: u8,
    pub owner_player: usize,
    pub card_id: String,
    pub payload: ReservedPayload,
}

/// Ledger storing all active future-round reservations across players.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FutureRoundReservationLedger {
    pub entries: Vec<FutureRoundReservation>,
}

impl FutureRoundReservationLedger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resolves `selector` relative to `current_round` and schedules `payload` onto each target round.
    /// Returns the sorted list of scheduled round numbers.
    pub fn schedule(
        &mut self,
        owner_player: usize,
        card_id: impl Into<String>,
        current_round: u8,
        selector: &FutureRoundSelector,
        payload: ReservedPayload,
    ) -> Result<Vec<u8>, ReservationError> {
        let target_rounds = resolve_target_rounds(current_round, selector)?;
        let card = card_id.into();
        for &r in &target_rounds {
            self.entries.push(FutureRoundReservation {
                round: r,
                owner_player,
                card_id: card.clone(),
                payload: payload.clone(),
            });
        }
        Ok(target_rounds)
    }

    /// Drains all reservations scheduled for `round` in deterministic turn order
    /// starting from `start_player`, then by `card_id`.
    pub fn drain_for_round_start(
        &mut self,
        round: u8,
        start_player: usize,
        player_count: usize,
    ) -> Vec<FutureRoundReservation> {
        let mut due = Vec::new();
        let mut remaining = Vec::new();
        for entry in self.entries.drain(..) {
            if entry.round == round {
                due.push(entry);
            } else {
                remaining.push(entry);
            }
        }
        self.entries = remaining;

        due.sort_by(|a, b| {
            let a_seat = if player_count > 0 {
                (a.owner_player + player_count - (start_player % player_count)) % player_count
            } else {
                a.owner_player
            };
            let b_seat = if player_count > 0 {
                (b.owner_player + player_count - (start_player % player_count)) % player_count
            } else {
                b.owner_player
            };
            a_seat.cmp(&b_seat).then_with(|| a.card_id.cmp(&b.card_id))
        });
        due
    }
}

/// Computes and validates target future rounds for `selector` from `current_round`.
pub fn resolve_target_rounds(
    current_round: u8,
    selector: &FutureRoundSelector,
) -> Result<Vec<u8>, ReservationError> {
    match selector {
        FutureRoundSelector::NextNRounds(n) => {
            if *n == 0 || current_round >= FINAL_ROUND {
                return Ok(Vec::new());
            }
            let start = current_round + 1;
            let end = current_round.saturating_add(*n).min(FINAL_ROUND);
            Ok((start..=end).collect())
        }
        FutureRoundSelector::AllRemainingRounds => {
            if current_round >= FINAL_ROUND {
                Ok(Vec::new())
            } else {
                Ok(((current_round + 1)..=FINAL_ROUND).collect())
            }
        }
        FutureRoundSelector::SpecificRounds(rounds) => {
            let mut out: Vec<u8> = rounds
                .iter()
                .copied()
                .filter(|&r| r > current_round && r <= FINAL_ROUND)
                .collect();
            out.sort_unstable();
            out.dedup();
            Ok(out)
        }
        FutureRoundSelector::PlayerChosen { max_picks, chosen } => {
            if chosen.len() > *max_picks {
                return Err(ReservationError::TooManyChosenRounds {
                    max_picks: *max_picks,
                    actual: chosen.len(),
                });
            }
            let mut seen = Vec::with_capacity(chosen.len());
            for &r in chosen {
                if r <= current_round || r > FINAL_ROUND {
                    return Err(ReservationError::InvalidTargetRound {
                        round: r,
                        current_round,
                    });
                }
                if seen.contains(&r) {
                    return Err(ReservationError::DuplicateTargetRound(r));
                }
                seen.push(r);
            }
            seen.sort_unstable();
            Ok(seen)
        }
    }
}

/// Resolves an optional round-start payment atomically against `player_supply`.
/// Returns `Ok(false)` when declined, `Ok(true)` when paid and accepted, or `Err` if unaffordable.
pub fn resolve_optional_reservation_payment(
    pay: &[(Good, u32)],
    player_supply: &mut Supply,
    accept: bool,
) -> Result<bool, ReservationError> {
    if !accept {
        return Ok(false);
    }
    let mut scratch = player_supply.clone();
    for &(good, amount) in pay {
        let available = scratch.get(good);
        if scratch.pay(good, amount).is_err() {
            return Err(ReservationError::InsufficientGoodForPayment {
                good,
                required: amount,
                available,
            });
        }
    }
    *player_supply = scratch;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_14_clipping_and_animal_reservation_delivery() {
        let mut ledger = FutureRoundReservationLedger::new();
        let rounds = ledger
            .schedule(
                0,
                "B093",
                12,
                &FutureRoundSelector::NextNRounds(4),
                ReservedPayload::Animal {
                    animal: Animal::Sheep,
                    count: 1,
                },
            )
            .unwrap();
        assert_eq!(rounds, vec![13, 14]);

        // Round 14 play schedules nothing.
        let none = ledger
            .schedule(
                0,
                "B093",
                14,
                &FutureRoundSelector::NextNRounds(2),
                ReservedPayload::Good {
                    good: Good::Food,
                    amount: 1,
                },
            )
            .unwrap();
        assert!(none.is_empty());

        let r13 = ledger.drain_for_round_start(13, 0, 4);
        assert_eq!(r13.len(), 1);
        assert_eq!(
            r13[0].payload,
            ReservedPayload::Animal {
                animal: Animal::Sheep,
                count: 1
            }
        );
        assert_eq!(ledger.entries.len(), 1);
    }

    #[test]
    fn player_chosen_validation_and_optional_payment() {
        let mut ledger = FutureRoundReservationLedger::new();
        assert_eq!(
            ledger.schedule(
                1,
                "C047",
                5,
                &FutureRoundSelector::PlayerChosen {
                    max_picks: 2,
                    chosen: vec![5, 7],
                },
                ReservedPayload::Good {
                    good: Good::Wood,
                    amount: 1,
                },
            ),
            Err(ReservationError::InvalidTargetRound {
                round: 5,
                current_round: 5
            })
        );
        assert_eq!(
            ledger.schedule(
                1,
                "C047",
                5,
                &FutureRoundSelector::PlayerChosen {
                    max_picks: 2,
                    chosen: vec![7, 7],
                },
                ReservedPayload::Good {
                    good: Good::Wood,
                    amount: 1,
                },
            ),
            Err(ReservationError::DuplicateTargetRound(7))
        );

        let pay = [(Good::Food, 1), (Good::Wood, 1)];
        let mut supply = Supply::default();
        supply.gain(Good::Food, 1);

        // Declining succeeds without touching supply.
        assert_eq!(
            resolve_optional_reservation_payment(&pay, &mut supply, false),
            Ok(false)
        );
        // Accepting without Wood fails atomically (Food untouched).
        assert_eq!(
            resolve_optional_reservation_payment(&pay, &mut supply, true),
            Err(ReservationError::InsufficientGoodForPayment {
                good: Good::Wood,
                required: 1,
                available: 0
            })
        );
        assert_eq!(supply.get(Good::Food), 1);

        supply.gain(Good::Wood, 1);
        assert_eq!(
            resolve_optional_reservation_payment(&pay, &mut supply, true),
            Ok(true)
        );
        assert_eq!(supply.get(Good::Food), 0);
        assert_eq!(supply.get(Good::Wood), 0);
    }
}
