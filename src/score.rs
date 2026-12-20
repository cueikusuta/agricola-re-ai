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

/// Full public score when a declared implemented card set is in use.
/// The ordinary cardless score remains byte-for-byte compatible with M1-M4.
pub fn score_with_cards(player: &Player, cards: &crate::cards::CardSet) -> Score {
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
    let extra = crate::cards::end_game_bonus(cards, player);
    result.categories.insert("card_bonus".to_owned(), extra);
    result.total += extra;
    result
}

pub fn standings_with_cards(players: &[Player], cards: &crate::cards::CardSet) -> Standings {
    // Cross-player rules that belong in `card_bonus` are computed before the
    // per-player scores: C136 compares the best single-pasture capacity and
    // E136's AllPlayerEndGameBonus compares every seat. Single-farm projection
    // cannot decide either rule, so their all-player maxima are folded in here.
    let mut cross_player_bonuses =
        crate::cards::highest_capacity_cross_player_bonuses(&cards.definitions, players);
    // E136's "most pastures" (and every CardEffect::AllPlayerEndGameBonus rule)
    // compares ALL players, so the shared bonuses are computed up front and
    // folded into the same cross-player `card_bonus` total.
    let shared_bonuses = crate::cards::all_player_end_game_bonuses(cards, players);
    for (slot, shared) in cross_player_bonuses.iter_mut().zip(shared_bonuses) {
        *slot += shared;
    }

    // First compute base scores for all players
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

    // Compute and apply cross-player end-game bonuses (e.g., E135 MostTotalVegetables).
    // Awards to E135 holders stay in `cross_player_card_bonus`; tied non-holders
    // are folded into the general `card_bonus` total below.
    let adjusted_players: Vec<Player> = players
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
        .collect();
    let e135_non_holder_bonuses = crate::cards::compute_e135_non_holder_end_game_bonuses(
        &adjusted_players,
        &cards.definitions,
    );
    let cross_bonuses =
        crate::cards::compute_cross_player_end_game_bonuses(&adjusted_players, &cards.definitions);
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

    let mut rank = vec![1; players.len()];
    for i in 0..players.len() {
        rank[i] = 1 + scores
            .iter()
            .filter(|other| {
                other.total > scores[i].total
                    || (other.total == scores[i].total
                        && other.tiebreak_resources > scores[i].tiebreak_resources)
            })
            .count();
    }
    Standings { scores, rank }
}
