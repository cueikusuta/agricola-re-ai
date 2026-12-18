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
    let field_tiles = p.farm_fields();
    c.insert(
        "fields".into(),
        if field_tiles <= 1 {
            -1
        } else {
            (field_tiles as i32 - 1).min(4)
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
    let unused = crate::cards::unused_scoring_spaces(p) as i32;
    c.insert("unused".into(), -unused);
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

/// C031 awards bonus points rather than removing the original penalties.
/// Printed negative card points must not be cancelled by positive cards.
pub(crate) fn writing_chamber_bonus(
    p: &Player,
    printed: impl Iterator<Item = i32>,
    bonus_vegetables: bool,
    hand_card_penalties: usize,
) -> i32 {
    let (printed_sum, printed_penalties) =
        printed.fold((0_i64, 0_u64), |(sum, penalties), value| {
            (
                sum + i64::from(value),
                penalties + u64::from(value.min(0).unsigned_abs()),
            )
        });
    let other_card_penalties = (printed_sum - i64::from(p.card_points)).max(0) as u64;
    let penalties = score(p)
        .categories
        .into_iter()
        .filter(|(category, _)| {
            category != "cards" && !(bonus_vegetables && category == "vegetables")
        })
        .map(|(_, points)| u64::from(points.min(0).unsigned_abs()))
        .sum::<u64>()
        + printed_penalties
        + other_card_penalties
        + hand_card_penalties as u64;
    crate::end_scoring_c031_c033_ops::writing_chamber_bonus_points(
        u32::try_from(penalties).unwrap_or(u32::MAX),
    ) as i32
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

/// Input accepted by scoring helpers: either a validated [`ScoringInput`] or a
/// bare `&Player` (compatibility path with hand length zero).
pub trait ScoringArg<'a> {
    fn into_scoring_input(self) -> ScoringInput<'a>;
}

impl<'a> ScoringArg<'a> for ScoringInput<'a> {
    fn into_scoring_input(self) -> ScoringInput<'a> {
        self
    }
}

impl<'a> ScoringArg<'a> for &'a Player {
    fn into_scoring_input(self) -> ScoringInput<'a> {
        ScoringInput::new(self, 0)
    }
}

impl<'a, 'b> ScoringArg<'a> for &'b &'a Player {
    fn into_scoring_input(self) -> ScoringInput<'a> {
        ScoringInput::new(*self, 0)
    }
}

/// Full public score when a declared implemented card set is in use.
/// The ordinary cardless score remains byte-for-byte compatible with M1-M4.
pub fn score_with_cards<'a>(input: impl ScoringArg<'a>, cards: &crate::cards::CardSet) -> Score {
    let input = input.into_scoring_input();
    let player = input.player();
    let bonus_veg = crate::cards::end_scoring_bonus_vegetables(cards, player);
    let mut result = if bonus_veg > 0 {
        let mut adjusted = player.clone();
        adjusted.supply.set(
            crate::model::Good::Vegetable,
            adjusted
                .supply
                .get(crate::model::Good::Vegetable)
                .saturating_add(bonus_veg),
        );
        score(&adjusted)
    } else {
        score(player)
    };
    let extra = crate::cards::end_game_bonus(cards, input);
    result.categories.insert("card_bonus".to_owned(), extra);
    result.total += extra;
    result
}

fn adjusted_players_for_cards(players: &[Player], cards: &crate::cards::CardSet) -> Vec<Player> {
    players
        .iter()
        .map(|p| {
            let bonus_veg = crate::cards::end_scoring_bonus_vegetables(cards, p);
            if bonus_veg > 0 {
                let mut adjusted = p.clone();
                adjusted.supply.set(
                    crate::model::Good::Vegetable,
                    adjusted
                        .supply
                        .get(crate::model::Good::Vegetable)
                        .saturating_add(bonus_veg),
                );
                adjusted
            } else {
                p.clone()
            }
        })
        .collect()
}

fn apply_cross_bonuses(scores: &mut [Score], bonuses: Vec<i32>) {
    for (i, bonus) in bonuses.into_iter().enumerate() {
        if bonus != 0 {
            scores[i]
                .categories
                .insert("cross_player_card_bonus".to_owned(), bonus);
            scores[i].total += bonus;
        }
    }
}

fn standings_rank(scores: &[Score]) -> Vec<usize> {
    let mut rank = vec![1; scores.len()];
    for i in 0..scores.len() {
        rank[i] = 1 + scores
            .iter()
            .filter(|other| {
                other.total > scores[i].total
                    || (other.total == scores[i].total
                        && other.tiebreak_resources > scores[i].tiebreak_resources)
            })
            .count();
    }
    rank
}

fn standings_for_players_ref(players: &[Player], cards: &crate::cards::CardSet) -> Standings {
    let cross_player_bonuses =
        crate::cards::highest_capacity_cross_player_bonuses(&cards.definitions, players);
    let mut scores = players
        .iter()
        .zip(cross_player_bonuses)
        .map(|(p, cross_player_bonus)| {
            let mut result = score_with_cards(p, cards);
            if cross_player_bonus != 0 {
                if let Some(card_bonus) = result.categories.get_mut("card_bonus") {
                    *card_bonus += cross_player_bonus;
                }
                result.total += cross_player_bonus;
            }
            result
        })
        .collect::<Vec<_>>();
    let adjusted_players = adjusted_players_for_cards(players, cards);
    let cross_bonuses =
        crate::cards::compute_cross_player_end_game_bonuses(&adjusted_players, &cards.definitions);
    apply_cross_bonuses(&mut scores, cross_bonuses);
    let rank = standings_rank(&scores);
    Standings { scores, rank }
}

fn standings_from_scoring_inputs(
    inputs: &[ScoringInput<'_>],
    cards: &crate::cards::CardSet,
) -> Result<Standings, ScoringInputError> {
    for (seat, input) in inputs.iter().enumerate() {
        if input.player().id != seat {
            return Err(ScoringInputError::SeatIdMismatch {
                expected: seat,
                actual: input.player().id,
            });
        }
    }
    let players: Vec<Player> = inputs.iter().map(|input| input.player().clone()).collect();
    let capacity_bonuses =
        crate::cards::highest_capacity_cross_player_bonuses(&cards.definitions, &players);
    let mut scores = inputs
        .iter()
        .zip(capacity_bonuses)
        .map(|(&input, cross_player_bonus)| {
            let mut result = score_with_cards(input, cards);
            if cross_player_bonus != 0 {
                if let Some(card_bonus) = result.categories.get_mut("card_bonus") {
                    *card_bonus += cross_player_bonus;
                }
                result.total += cross_player_bonus;
            }
            result
        })
        .collect::<Vec<_>>();
    let adjusted_players = adjusted_players_for_cards(&players, cards);
    let cross_bonuses =
        crate::cards::compute_cross_player_end_game_bonuses(&adjusted_players, &cards.definitions);
    apply_cross_bonuses(&mut scores, cross_bonuses);
    let rank = standings_rank(&scores);
    Ok(Standings { scores, rank })
}

/// Argument types accepted by [`standings_with_cards`]. Player slices keep the
/// legacy infallible `Standings` result; scoring-input slices return a
/// validated `Result`.
pub trait StandingsWithCardsArg {
    type Output;
    fn compute_standings(self, cards: &crate::cards::CardSet) -> Self::Output;
}

impl<'a> StandingsWithCardsArg for &'a [Player] {
    type Output = Standings;
    fn compute_standings(self, cards: &crate::cards::CardSet) -> Standings {
        standings_for_players_ref(self, cards)
    }
}

impl<'a> StandingsWithCardsArg for &'a Vec<Player> {
    type Output = Standings;
    fn compute_standings(self, cards: &crate::cards::CardSet) -> Standings {
        standings_for_players_ref(self.as_slice(), cards)
    }
}

impl<'a, 'b> StandingsWithCardsArg for &'a [ScoringInput<'b>] {
    type Output = Result<Standings, ScoringInputError>;
    fn compute_standings(
        self,
        cards: &crate::cards::CardSet,
    ) -> Result<Standings, ScoringInputError> {
        standings_from_scoring_inputs(self, cards)
    }
}

impl<'a, 'b> StandingsWithCardsArg for &'a Vec<ScoringInput<'b>> {
    type Output = Result<Standings, ScoringInputError>;
    fn compute_standings(
        self,
        cards: &crate::cards::CardSet,
    ) -> Result<Standings, ScoringInputError> {
        standings_from_scoring_inputs(self.as_slice(), cards)
    }
}

impl<'a, 'b, const N: usize> StandingsWithCardsArg for &'a [ScoringInput<'b>; N] {
    type Output = Result<Standings, ScoringInputError>;
    fn compute_standings(
        self,
        cards: &crate::cards::CardSet,
    ) -> Result<Standings, ScoringInputError> {
        standings_from_scoring_inputs(self.as_slice(), cards)
    }
}

/// Compute standings with card bonuses using validated read-only scoring inputs.
/// This includes per-player end-game bonuses and cross-player bonuses (e.g., C136, E135).
pub fn standings_with_cards<I: StandingsWithCardsArg>(
    inputs: I,
    cards: &crate::cards::CardSet,
) -> I::Output {
    inputs.compute_standings(cards)
}

/// Compute validated standings for a [`Game`] using its authoritative hand lengths.
pub fn standings_for_game(game: &Game) -> Result<Standings, ScoringInputError> {
    let inputs = scoring_inputs_for_game(game)?;
    standings_with_cards(&inputs, &game.card_set)
}
