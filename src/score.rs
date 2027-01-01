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

const CRAFT_SCORING: [(Improvement, Good, [u32; 4]); 3] = [
    (Improvement::Joinery, Good::Wood, [0, 3, 5, 7]),
    (Improvement::Pottery, Good::Clay, [0, 3, 5, 7]),
    (Improvement::Basketry, Good::Reed, [0, 2, 4, 5]),
];

fn craft_tier(available: u32, thresholds: &[u32; 4]) -> usize {
    thresholds.partition_point(|&amount| available >= amount) - 1
}

fn craft_bonus(p: &Player) -> i32 {
    if p.played_cards.iter().any(|id| id == "D060") {
        return craft_allocation(p, 0).points;
    }
    CRAFT_SCORING
        .iter()
        .filter(|(improvement, _, _)| p.improvements.contains(improvement))
        .map(|(_, good, thresholds)| craft_tier(p.supply.get(*good), thresholds) as i32)
        .sum()
}

struct CraftAllocation {
    remaining: Supply,
    points: i32,
}

fn craft_allocation(p: &Player, reserve: u32) -> CraftAllocation {
    let mut remaining = p.supply.clone();
    let mut points = 0;
    for (improvement, good, thresholds) in &CRAFT_SCORING {
        if *improvement == Improvement::Pottery && p.played_cards.iter().any(|id| id == "D060") {
            let available = p.supply.clay.saturating_sub(reserve);
            let (bonus, left) = crate::cards::per_card_generated::d060::allocate(
                available,
                p.improvements.contains(improvement),
            );
            remaining.clay -= available - left;
            points += bonus;
        } else if p.improvements.contains(improvement) {
            let owned = p.supply.get(*good);
            let tier = craft_tier(owned.saturating_sub(reserve), thresholds);
            remaining.set(*good, owned - thresholds[tier]);
            points += tier as i32;
        }
    }
    CraftAllocation { remaining, points }
}

/// Reserve 0, 1, 2 or 3 of each building material, then buy the highest
/// legal tier at each owned craft building. Spending more within a reserve
/// never lowers craft points or increases E124's penalty, so no lower tier
/// can improve the result unless it reaches a higher A136 reserve — or, with
/// C133 兵士 in play, a higher soldier stone+wood pair count on the shared
/// scoring pool.
fn a136_craft_allocation(
    p: &Player,
    cards: &crate::cards::CardSet,
    reeve_rules: i64,
) -> CraftAllocation {
    let mut wood_stone_penalties = 0i64;
    let mut soldier_rules = 0i64;
    for effect in p
        .played_cards
        .iter()
        .filter_map(|id| cards.definition(id))
        .flat_map(|card| &card.effects)
    {
        if let crate::cards::CardEffect::EndGameBonus { rule } = effect {
            match rule {
                crate::cards::ScoreBonusRule::WoodStoneSupplyPenalty => {
                    wood_stone_penalties += 1;
                }
                crate::cards::ScoreBonusRule::StoneWoodPairExclusive => {
                    soldier_rules += 1;
                }
                _ => {}
            }
        }
    }
    (0..=3)
        .map(|reserve| craft_allocation(p, reserve))
        .max_by_key(|allocation| {
            // C133 兵士 spends its automatic stone+wood pairs from the shared
            // scoring pool before A136 reads the thresholds, so the reeve term
            // is evaluated on the pool the exclusivity rule leaves to other
            // scoring sources and the soldier's own bonus joins the objective.
            let post_pair_pool = crate::cards::supply_after_soldier_pairs(
                &allocation.remaining,
                soldier_rules as usize,
            );
            let reeve = crate::cards::building_resources_threshold_bonus(&post_pair_pool);
            let soldier_pairs = i64::from(crate::scoring_and_pair_ops::available_stone_wood_pairs(
                &allocation.remaining,
            )) * soldier_rules;
            let penalty = i64::from(crate::cards::wood_stone_supply_penalty(
                &allocation.remaining,
            )) * wood_stone_penalties;
            (
                i64::from(allocation.points)
                    + i64::from(reeve) * reeve_rules
                    + soldier_pairs
                    + penalty,
                allocation.remaining.building_total(),
                allocation.points,
            )
        })
        .expect("the no-reserve craft allocation is always available")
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
    let unused = crate::cards::unused_scoring_spaces(p);
    // D132 隠れ農夫 (Hide Farmer): each unused space whose -1 penalty the
    // owner paid 1 food to negate stops counting (「それらのスペースは
    // マイナス点にならない」). The exemption count is committed once before
    // the score is finalized and only ever reduces this category — never a
    // positive value — so C135 村長's zero-negative-points test reads the
    // same exempted state. The cap guards a stale record against a farm that
    // changed after the payment.
    let exempted = p.unused_space_food_exemptions.min(unused as u32) as usize;
    c.insert("unused".into(), -((unused - exempted) as i32));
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
        tiebreak_resources: if p.played_cards.iter().any(|id| id == "D060") {
            craft_allocation(p, 0).remaining.building_total()
        } else {
            p.supply.building_total()
        },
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
    card_counters: Option<&'a BTreeMap<String, BTreeMap<Good, u32>>>,
}

impl<'a> ScoringInput<'a> {
    /// Construct a scoring input with an explicit hand card count (including zero).
    pub fn new(player: &'a Player, hand_len: usize) -> Self {
        Self {
            player,
            hand_len,
            card_counters: None,
        }
    }

    /// Build a table with the same explicit hand count for every seat.
    pub fn with_uniform_hand_len(players: &'a [Player], hand_len: usize) -> Vec<Self> {
        players.iter().map(|p| Self::new(p, hand_len)).collect()
    }

    pub fn player(self) -> &'a Player {
        self.player
    }

    pub fn hand_len(self) -> usize {
        self.hand_len
    }

    pub(crate) fn with_card_counters(
        mut self,
        counters: Option<&'a BTreeMap<String, BTreeMap<Good, u32>>>,
    ) -> Self {
        self.card_counters = counters;
        self
    }

    /// Public card reserve for this seat, excluding the personal supply.
    pub(crate) fn card_counter(self, card_id: &str, good: Good) -> u32 {
        self.card_counters
            .and_then(|cards| cards.get(card_id))
            .and_then(|goods| goods.get(&good))
            .copied()
            .unwrap_or(0)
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
        inputs.push(
            ScoringInput::new(player, hand.len())
                .with_card_counters(game.public.card_accumulations.get(&seat)),
        );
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
    Ok(ScoringInput::new(player, hands[player_id].len())
        .with_card_counters(game.public.card_accumulations.get(&player_id)))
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
        inputs.push(
            ScoringInput::new(player, hand_len)
                .with_card_counters(obs.public.card_accumulations.get(&seat)),
        );
    }
    Ok(inputs)
}

/// Build a validated scoring input for the observing player in `obs` without
/// allocating a table vector.
pub fn scoring_input_for_observer(
    obs: &Observation,
) -> Result<ScoringInput<'_>, ScoringInputError> {
    let _hp_guard = crate::hotpath_profile::guard("scoring_input");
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
    Ok(ScoringInput::new(player, hand_count)
        .with_card_counters(obs.public.card_accumulations.get(&obs.player_id)))
}

/// Full public score when a declared implemented card set is in use.
/// The ordinary cardless score remains byte-for-byte compatible with M1-M4.
pub fn score_with_cards(input: ScoringInput<'_>, cards: &crate::cards::CardSet) -> Score {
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

pub fn standings_with_cards(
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
    // Apply scoring-only resource choices to a single private copy per seat.
    let mut farms: Vec<_> = inputs.iter().map(|input| input.player().clone()).collect();
    let reeve_rules = crate::cards::building_resources_threshold_rule_count(cards, &farms);
    let allocations = (reeve_rules > 0).then(|| {
        farms
            .iter_mut()
            .map(|player| {
                let allocation = a136_craft_allocation(player, cards, reeve_rules);
                player.supply = allocation.remaining.clone();
                allocation
            })
            .collect::<Vec<_>>()
    });
    let scoring_players = farms.as_slice();

    // Cross-player rules that belong in `card_bonus` are computed before the
    // per-player scores: every CardEffect::AllPlayerEndGameBonus rule (C136's
    // highest single-pasture capacity, E136's "most pastures", D135's "most
    // field vegetables", ...) compares ALL seats, which the single-farm
    // projection cannot decide. The shared bonuses are folded into the same
    // cross-player `card_bonus` total.
    let cross_player_bonuses = crate::cards::all_player_end_game_bonuses(cards, scoring_players);

    // First compute base scores for all players
    let mut scores = scoring_players
        .iter()
        .zip(cross_player_bonuses)
        .enumerate()
        .map(|(seat, (p, cross_player_bonus))| {
            let input = ScoringInput::new(p, inputs[seat].hand_len())
                .with_card_counters(inputs[seat].card_counters);
            let mut result = score_with_cards(input, cards);
            if let Some(allocations) = &allocations {
                result.tiebreak_resources = allocations[seat].remaining.building_total();
                let points = allocations[seat].points;
                if let Some(previous) = result.categories.insert("craft_bonus".to_owned(), points) {
                    result.total += points - previous;
                }
            }
            if cross_player_bonus != 0 {
                if let Some(card_bonus) = result.categories.get_mut("card_bonus") {
                    *card_bonus += cross_player_bonus;
                }
                result.total += cross_player_bonus;
            }
            result
        })
        .collect::<Vec<_>>();

    // Compute and apply cross-player end-game bonuses (e.g., E135 MostTotalVegetables).
    // Awards to E135 holders stay in `cross_player_card_bonus`; tied non-holders
    // are folded into the general `card_bonus` total below.
    for player in &mut farms {
        let bonus_veg = crate::cards::end_scoring_bonus_vegetables(cards, player);
        if bonus_veg > 0 {
            let vegetables = player.supply.get(Good::Vegetable).saturating_add(bonus_veg);
            player.supply.set(Good::Vegetable, vegetables);
        }
    }
    let adjusted_players = farms;
    let e135_non_holder_bonuses = crate::cards::compute_e135_non_holder_end_game_bonuses(
        &adjusted_players,
        &cards.definitions,
    );
    let adjusted_inputs: Vec<_> = adjusted_players
        .iter()
        .zip(inputs)
        .map(|(player, input)| {
            ScoringInput::new(player, input.hand_len()).with_card_counters(input.card_counters)
        })
        .collect();
    let cross_bonuses =
        crate::cards::compute_cross_player_end_game_bonuses(&adjusted_inputs, &cards.definitions);
    for (i, bonus) in cross_bonuses.into_iter().enumerate() {
        let holder_cross_bonus = bonus - e135_non_holder_bonuses[i];
        if holder_cross_bonus != 0 {
            scores[i]
                .categories
                .insert("cross_player_card_bonus".to_owned(), holder_cross_bonus);
            scores[i].total += holder_cross_bonus;
        }
    }
    for (i, bonus) in e135_non_holder_bonuses.into_iter().enumerate() {
        if bonus != 0 {
            *scores[i]
                .categories
                .entry("card_bonus".to_owned())
                .or_default() += bonus;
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

#[cfg(test)]
mod a136_tests {
    use super::*;

    fn staffed_farm(id: usize, amount: u32) -> Player {
        let mut player = Player::new(id, 0);
        for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            player.supply.set(good, amount);
        }
        player
    }

    #[test]
    fn a136_preserves_the_option_not_to_spend_at_pottery() {
        let cards = crate::cards::card_set_for_game(3, true);
        let mut owner = staffed_farm(0, 3);
        owner.played_cards.push("A136".to_owned());
        let mut potter = staffed_farm(1, 3);
        potter.improvements.push(Improvement::Pottery);
        let paid = craft_allocation(&potter, 0);
        assert_eq!(paid.points, 1);
        assert_eq!(
            crate::cards::building_resources_threshold_bonus(&paid.remaining),
            0
        );
        let skipped = craft_allocation(&potter, 3);
        assert_eq!(skipped.points, 0);
        assert_eq!(
            crate::cards::building_resources_threshold_bonus(&skipped.remaining),
            5
        );
        let mut rich_crafter = staffed_farm(2, 10);
        rich_crafter.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]);
        let players = vec![owner, potter, rich_crafter];
        let result =
            standings_with_cards(&ScoringInput::with_uniform_hand_len(&players, 0), &cards)
                .unwrap();
        assert_eq!(result.scores[1].categories["craft_bonus"], 0);
        assert_eq!(result.scores[1].categories["card_bonus"], 5);
        assert_eq!(result.scores[1].tiebreak_resources, 12);
        assert_eq!(result.scores[2].categories["craft_bonus"], 9);
        assert_eq!(result.scores[2].categories["card_bonus"], 5);
        assert_eq!(players[1].supply.clay, 3);

        let mut without_reeve = players.clone();
        without_reeve[0].played_cards.clear();
        let result = standings_with_cards(
            &ScoringInput::with_uniform_hand_len(&without_reeve, 0),
            &cards,
        )
        .unwrap();
        assert_eq!(result.scores[1].categories["craft_bonus"], 1);
        assert_eq!(result.scores[1].categories["card_bonus"], 0);
        assert_eq!(result.scores[1].tiebreak_resources, 12);
    }

    #[test]
    fn a136_can_pay_a_lower_craft_tier_without_reusing_resources() {
        let mut player = staffed_farm(0, 3);
        player.supply.clay = 5;
        player.improvements.push(Improvement::Pottery);
        let cards = crate::cards::card_set_for_game(3, true);
        let paid = craft_allocation(&player, 0);
        assert_eq!((paid.points, paid.remaining.clay), (2, 0));
        let lower = craft_allocation(&player, 2);
        assert_eq!((lower.points, lower.remaining.clay), (1, 2));
        let best = a136_craft_allocation(&player, &cards, 1);
        assert_eq!((best.points, best.remaining.clay), (0, 5));
        player.supply.clay = 6;
        let best = a136_craft_allocation(&player, &cards, 1);
        assert_eq!((best.points, best.remaining.clay), (1, 3));
    }

    #[test]
    fn a136_tied_craft_allocations_keep_more_resources() {
        let cards = crate::cards::card_set_for_game(3, true);
        let mut potter = staffed_farm(0, 1);
        potter.improvements.push(Improvement::Pottery);
        potter.supply.clay = 3;

        // Buying the point leaves all other materials but no clay.
        let paid = craft_allocation(&potter, 0);
        assert_eq!((paid.points, paid.remaining.clay), (1, 0));
        let best = a136_craft_allocation(&potter, &cards, 1);
        assert_eq!((best.points, best.remaining.clay), (0, 3));
        assert_eq!(best.remaining.building_total(), 6);
    }

    #[test]
    fn a136_and_e124_use_post_payment_resources_for_points_and_rank() {
        let cards = crate::cards::card_set_for_game(3, true);
        let mut reeve = staffed_farm(0, 3);
        reeve.played_cards.push("A136".to_owned());
        let mut mayor = staffed_farm(1, 3);
        mayor.played_cards.push("E124".to_owned());
        mayor.improvements.push(Improvement::Joinery);
        mayor.supply.wood = 7;
        let mut other = staffed_farm(2, 0);
        other.supply.wood = 5;
        other.supply.clay = 5;
        other.supply.reed = 2;
        other.bonus_points = 2;
        let mut players = [reeve, mayor, other];

        // Spending 5 or 7 ties at zero net points from the three cards.
        // Spending 5 leaves 11 resources, while spending 7 leaves just 9.
        let mut without_penalty = players[1].clone();
        without_penalty.played_cards.clear();
        let plan = a136_craft_allocation(&without_penalty, &cards, 1);
        assert_eq!((plan.points, plan.remaining.wood), (1, 4));

        let plan = a136_craft_allocation(&players[1], &cards, 1);
        assert_eq!((plan.points, plan.remaining.wood), (2, 2));
        let result =
            standings_with_cards(&ScoringInput::with_uniform_hand_len(&players, 0), &cards)
                .unwrap();
        let score = &result.scores[1];
        assert_eq!(score.categories["craft_bonus"], 2);
        assert_eq!(score.categories["card_bonus"], -2);
        assert_eq!(score.tiebreak_resources, 11);
        assert_eq!(score.total, result.scores[2].total);
        assert_eq!(result.rank, vec![1, 3, 2]);

        players[2].supply.wood -= 1;
        let result =
            standings_with_cards(&ScoringInput::with_uniform_hand_len(&players, 0), &cards)
                .unwrap();
        assert_eq!(result.rank, vec![1, 2, 2]);

        players[2].supply.wood -= 1;
        let result =
            standings_with_cards(&ScoringInput::with_uniform_hand_len(&players, 0), &cards)
                .unwrap();
        assert_eq!(result.rank, vec![1, 2, 3]);
        assert_eq!(players[1].supply.wood, 7);
    }
}
