//! Scoring table from the 2016 Revised Edition appendix, part 10.
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    pub player_id: usize,
    pub categories: BTreeMap<String, i32>,
    pub total: i32,
    pub tiebreak_resources: u32,
}
fn at_least(n: u32, threshold: &[u32]) -> i32 {
    if n == 0 {
        -1
    } else {
        threshold.iter().filter(|&&x| n >= x).count() as i32
    }
}
fn craft_bonus(p: &Player) -> i32 {
    let mut bonus = 0;
    if p.improvements.contains(&Improvement::Joinery) {
        bonus += at_least_bonus(p.supply.wood, &[3, 5, 7])
    }
    if p.improvements.contains(&Improvement::Pottery) {
        bonus += at_least_bonus(p.supply.clay, &[3, 5, 7])
    }
    if p.improvements.contains(&Improvement::Basketry) {
        bonus += at_least_bonus(p.supply.reed, &[2, 4, 5])
    }
    bonus
}
fn at_least_bonus(n: u32, threshold: &[u32]) -> i32 {
    threshold.iter().filter(|&&x| n >= x).count() as i32
}
pub fn score(p: &Player) -> Score {
    let mut c = BTreeMap::new();
    c.insert(
        "fields".into(),
        if p.fields() <= 1 {
            -1
        } else {
            (p.fields() as i32 - 1).min(4)
        },
    );
    c.insert(
        "pastures".into(),
        if p.pastures.is_empty() {
            -1
        } else {
            (p.pastures.len() as i32).min(4)
        },
    );
    c.insert(
        "grain".into(),
        at_least(p.total_crop(Crop::Grain), &[1, 4, 6, 8]),
    );
    c.insert(
        "vegetables".into(),
        if p.total_crop(Crop::Vegetable) == 0 {
            -1
        } else {
            (p.total_crop(Crop::Vegetable) as i32).min(4)
        },
    );
    c.insert(
        "sheep".into(),
        at_least(p.animal_count(Animal::Sheep), &[1, 4, 6, 8]),
    );
    c.insert(
        "boar".into(),
        at_least(p.animal_count(Animal::Boar), &[1, 3, 5, 7]),
    );
    c.insert(
        "cattle".into(),
        at_least(p.animal_count(Animal::Cattle), &[1, 2, 4, 6]),
    );
    // B038 建設予定地 (Future Building Site): while the card is in play and
    // every other farm space is used, the unused spaces adjacent to the house
    // count as used (they do not count against the unused-space penalty).
    c.insert(
        "unused".into(),
        -(p.farm
            .iter()
            .enumerate()
            .filter(|(i, x)| {
                matches!(x.tile, Tile::Empty)
                    && !x.stable
                    && !crate::cards::future_site_score_exempt(p, *i)
            })
            .count() as i32),
    );
    c.insert(
        "fenced_stables".into(),
        p.farm
            .iter()
            .filter(|x| x.stable && matches!(x.tile, Tile::Pasture { .. }))
            .count() as i32,
    );
    c.insert(
        "rooms".into(),
        p.rooms() as i32
            * match p.house {
                House::Wood => 0,
                House::Clay => 1,
                House::Stone => 2,
            },
    );
    c.insert("family".into(), p.family as i32 * 3);
    c.insert(
        "improvements".into(),
        p.improvements.iter().map(|i| i.points()).sum(),
    );
    c.insert("craft_bonus".into(), craft_bonus(p));
    c.insert(
        "cards".into(),
        p.card_points + p.animal_acquisition_bonus_points,
    );
    c.insert("bonus_points".into(), p.bonus_points);
    c.insert("begging".into(), -(p.begging as i32) * 3);
    let total = c.values().sum();
    Score {
        player_id: p.id,
        categories: c,
        total,
        tiebreak_resources: p.supply.building_total(),
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standings {
    pub scores: Vec<Score>,
    pub rank: Vec<usize>,
}
pub fn standings(players: &[Player]) -> Standings {
    let scores = players.iter().map(score).collect::<Vec<_>>();
    let mut rank = vec![1; players.len()];
    for i in 0..players.len() {
        rank[i] = 1 + scores
            .iter()
            .filter(|other| {
                other.total > scores[i].total
                    || other.total == scores[i].total
                        && other.tiebreak_resources > scores[i].tiebreak_resources
            })
            .count()
    }
    Standings { scores, rank }
}

/// Errors raised when constructing validated read-only scoring inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScoringInputError {
    SeatCountMismatch {
        players: usize,
        hand_counts: usize,
    },
    SeatIdMismatch {
        expected: usize,
        actual: usize,
    },
    ObserverSeatOutOfBounds {
        player_id: usize,
        players: usize,
    },
    ObserverHandLenMismatch {
        player_id: usize,
        hand_len: usize,
        hand_count: usize,
    },
}

impl std::fmt::Display for ScoringInputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SeatCountMismatch {
                players,
                hand_counts,
            } => write!(
                f,
                "scoring input seat count mismatch: {players} players vs {hand_counts} hand counts"
            ),
            Self::SeatIdMismatch { expected, actual } => write!(
                f,
                "scoring input seat id mismatch: expected seat {expected}, found player.id {actual}"
            ),
            Self::ObserverSeatOutOfBounds { player_id, players } => write!(
                f,
                "observer player_id {player_id} out of bounds for {players} players"
            ),
            Self::ObserverHandLenMismatch {
                player_id,
                hand_len,
                hand_count,
            } => write!(
                f,
                "observer seat {player_id} hand length {hand_len} does not match public hand_count {hand_count}"
            ),
        }
    }
}

impl std::error::Error for ScoringInputError {}

/// Read-only per-seat scoring input pairing a player's public state with their
/// public hand count from the single source of truth (`Game.cards.hands` or
/// `Observation.hand_counts`). Never exposes private hand card IDs.
#[derive(Clone, Copy, Debug)]
pub struct ScoringInput<'a> {
    player: &'a Player,
    hand_len: usize,
}

impl<'a> ScoringInput<'a> {
    /// Construct a scoring input with an explicit hand card count (including zero).
    pub fn new(player: &'a Player, hand_len: usize) -> Self {
        Self { player, hand_len }
    }

    pub fn player(self) -> &'a Player {
        self.player
    }

    pub fn hand_len(self) -> usize {
        self.hand_len
    }
}

/// Build validated per-seat scoring inputs for every player in `game`,
/// reading only `game.cards.hands[seat].len()` from the private card state.
pub fn scoring_inputs_for_game(game: &Game) -> Result<Vec<ScoringInput<'_>>, ScoringInputError> {
    let players = &game.public.players;
    let hands = &game.cards.hands;
    if players.len() != hands.len() {
        return Err(ScoringInputError::SeatCountMismatch {
            players: players.len(),
            hand_counts: hands.len(),
        });
    }
    let mut inputs = Vec::with_capacity(players.len());
    for (seat, (player, hand)) in players.iter().zip(hands.iter()).enumerate() {
        if player.id != seat {
            return Err(ScoringInputError::SeatIdMismatch {
                expected: seat,
                actual: player.id,
            });
        }
        inputs.push(ScoringInput::new(player, hand.len()));
    }
    Ok(inputs)
}

/// Build a validated scoring input for one seat in `game`.
pub fn scoring_input_for_game_player(
    game: &Game,
    player_id: usize,
) -> Result<ScoringInput<'_>, ScoringInputError> {
    let players = &game.public.players;
    let hands = &game.cards.hands;
    if players.len() != hands.len() {
        return Err(ScoringInputError::SeatCountMismatch {
            players: players.len(),
            hand_counts: hands.len(),
        });
    }
    let player = players
        .get(player_id)
        .ok_or(ScoringInputError::ObserverSeatOutOfBounds {
            player_id,
            players: players.len(),
        })?;
    if player.id != player_id {
        return Err(ScoringInputError::SeatIdMismatch {
            expected: player_id,
            actual: player.id,
        });
    }
    Ok(ScoringInput::new(player, hands[player_id].len()))
}

/// Build validated per-seat scoring inputs from an [`Observation`].
/// Checks seat alignment and that the observer's own `hand.len()` matches
/// `hand_counts[player_id]`, without reading or requiring opponent hand IDs.
pub fn scoring_inputs_for_observation(
    obs: &Observation,
) -> Result<Vec<ScoringInput<'_>>, ScoringInputError> {
    let players = &obs.public.players;
    let hand_counts = &obs.hand_counts;
    if players.len() != hand_counts.len() {
        return Err(ScoringInputError::SeatCountMismatch {
            players: players.len(),
            hand_counts: hand_counts.len(),
        });
    }
    if obs.player_id >= players.len() {
        return Err(ScoringInputError::ObserverSeatOutOfBounds {
            player_id: obs.player_id,
            players: players.len(),
        });
    }
    if obs.hand.len() != hand_counts[obs.player_id] {
        return Err(ScoringInputError::ObserverHandLenMismatch {
            player_id: obs.player_id,
            hand_len: obs.hand.len(),
            hand_count: hand_counts[obs.player_id],
        });
    }
    let mut inputs = Vec::with_capacity(players.len());
    for (seat, (player, &hand_len)) in players.iter().zip(hand_counts.iter()).enumerate() {
        if player.id != seat {
            return Err(ScoringInputError::SeatIdMismatch {
                expected: seat,
                actual: player.id,
            });
        }
        inputs.push(ScoringInput::new(player, hand_len));
    }
    Ok(inputs)
}

/// Build a validated scoring input for the observing player in `obs` without
/// allocating a table vector.
pub fn scoring_input_for_observer(
    obs: &Observation,
) -> Result<ScoringInput<'_>, ScoringInputError> {
    let players = &obs.public.players;
    let hand_counts = &obs.hand_counts;
    if players.len() != hand_counts.len() {
        return Err(ScoringInputError::SeatCountMismatch {
            players: players.len(),
            hand_counts: hand_counts.len(),
        });
    }
    let player = players
        .get(obs.player_id)
        .ok_or(ScoringInputError::ObserverSeatOutOfBounds {
            player_id: obs.player_id,
            players: players.len(),
        })?;
    if player.id != obs.player_id {
        return Err(ScoringInputError::SeatIdMismatch {
            expected: obs.player_id,
            actual: player.id,
        });
    }
    let hand_count = hand_counts[obs.player_id];
    if obs.hand.len() != hand_count {
        return Err(ScoringInputError::ObserverHandLenMismatch {
            player_id: obs.player_id,
            hand_len: obs.hand.len(),
            hand_count,
        });
    }
    Ok(ScoringInput::new(player, hand_count))
}

/// Full public score when a declared implemented card set is in use.
/// The ordinary cardless score remains byte-for-byte compatible with M1-M4.
pub fn score_with_cards(input: ScoringInput<'_>, cards: &crate::cards::CardSet) -> Score {
    let mut result = score(input.player());
    let extra = crate::cards::end_game_bonus(cards, input);
    result.categories.insert("card_bonus".to_owned(), extra);
    result.total += extra;
    result
}

/// Compute standings with card bonuses using validated read-only scoring inputs.
/// This includes per-player end-game bonuses and cross-player bonuses (e.g., E135 MostTotalVegetables).
pub fn standings_with_cards(
    inputs: &[ScoringInput<'_>],
    cards: &crate::cards::CardSet,
) -> Result<Standings, ScoringInputError> {
    // Validate seat alignment
    for (seat, input) in inputs.iter().enumerate() {
        if input.player().id != seat {
            return Err(ScoringInputError::SeatIdMismatch {
                expected: seat,
                actual: input.player().id,
            });
        }
    }

    // First compute base scores for all players (including per-player end-game bonuses)
    let mut scores = inputs
        .iter()
        .map(|&input| score_with_cards(input, cards))
        .collect::<Vec<_>>();

    // Compute and apply cross-player end-game bonuses (e.g., E135 MostTotalVegetables)
    // Adapt the cross-player bonus computation to work with ScoringInput
    let players: Vec<&Player> = inputs.iter().map(|input| input.player()).collect();
    let cross_bonuses =
        crate::cards::compute_cross_player_end_game_bonuses(&players, &cards.definitions);
    for (i, bonus) in cross_bonuses.into_iter().enumerate() {
        if bonus != 0 {
            scores[i]
                .categories
                .insert("cross_player_card_bonus".to_owned(), bonus);
            scores[i].total += bonus;
        }
    }

    let mut rank = vec![1; inputs.len()];
    for i in 0..inputs.len() {
        rank[i] = 1 + scores
            .iter()
            .filter(|other| {
                other.total > scores[i].total
                    || (other.total == scores[i].total
                        && other.tiebreak_resources > scores[i].tiebreak_resources)
            })
            .count();
    }
    Ok(Standings { scores, rank })
}

/// Compute validated standings for a [`Game`] using its authoritative hand lengths.
pub fn standings_for_game(game: &Game) -> Result<Standings, ScoringInputError> {
    let inputs = scoring_inputs_for_game(game)?;
    standings_with_cards(&inputs, &game.card_set)
}
