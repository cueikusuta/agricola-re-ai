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
const CRAFT_SCORING: [(Improvement, Good, [u32; 3]); 3] = [
    (Improvement::Joinery, Good::Wood, [3, 5, 7]),
    (Improvement::Pottery, Good::Clay, [3, 5, 7]),
    (Improvement::Basketry, Good::Reed, [2, 4, 5]),
];

fn craft_tier(available: u32, thresholds: &[u32]) -> (i32, u32) {
    let levels = thresholds.partition_point(|&amount| available >= amount);
    (
        levels as i32,
        levels.checked_sub(1).map_or(0, |index| thresholds[index]),
    )
}

fn craft_bonus(p: &Player) -> i32 {
    CRAFT_SCORING
        .iter()
        .filter(|(improvement, _, _)| p.improvements.contains(improvement))
        .map(|(_, good, thresholds)| craft_tier(p.supply.get(*good), thresholds).0)
        .sum()
}

fn a136_craft_allocation(p: &Player, reserve: u32) -> (i32, i32) {
    let mut craft = 0;
    let mut remaining = p.supply.stone;
    for (improvement, good, thresholds) in &CRAFT_SCORING {
        let owned = p.supply.get(*good);
        let (points, spent) = if p.improvements.contains(improvement) {
            craft_tier(owned.saturating_sub(reserve), thresholds)
        } else {
            (0, 0)
        };
        craft += points;
        remaining = remaining.min(owned - spent);
    }
    let reeve = match remaining {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 5,
    };
    (craft, reeve)
}

/// Each A136 tier needs the same reserve of every resource. For each reserve
/// 0..=3, buy the best affordable bonus at each craft building independently.
/// This includes declining any craft payment and covers every possible
/// A136 tier without allocating or changing the player's supply.
pub(crate) fn a136_craft_and_card_bonus(p: &Player) -> (i32, i32) {
    (0..=3)
        .map(|reserve| a136_craft_allocation(p, reserve))
        .max_by_key(|&(craft, reeve)| (craft + reeve, craft))
        .unwrap_or_default()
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

    let a136_in_play = crate::cards::a136_building_resource_bonus_in_play(cards, players);

    // First compute base scores for all players
    let mut scores = players
        .iter()
        .zip(cross_player_bonuses)
        .map(|(p, cross_player_bonus)| {
            let mut result = score_with_cards(p, cards);
            if a136_in_play {
                let (craft, _) = a136_craft_and_card_bonus(p);
                if let Some(previous) = result.categories.insert("craft_bonus".to_owned(), craft) {
                    result.total += craft - previous;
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

    // Compute and apply cross-player end-game bonuses (e.g., E135 MostTotalVegetables)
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
    let cross_bonuses =
        crate::cards::compute_cross_player_end_game_bonuses(&adjusted_players, &cards.definitions);
    for (i, bonus) in cross_bonuses.into_iter().enumerate() {
        if bonus != 0 {
            scores[i]
                .categories
                .insert("cross_player_card_bonus".to_owned(), bonus);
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
        assert_eq!(a136_craft_allocation(&potter, 0), (1, 0));
        assert_eq!(a136_craft_allocation(&potter, 3), (0, 5));
        let mut rich_crafter = staffed_farm(2, 10);
        rich_crafter.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]);
        let players = vec![owner, potter, rich_crafter];
        let result = standings_with_cards(&players, &cards);
        assert_eq!(result.scores[1].categories["craft_bonus"], 0);
        assert_eq!(result.scores[1].categories["card_bonus"], 5);
        assert_eq!(result.scores[1].tiebreak_resources, 12);
        assert_eq!(result.scores[2].categories["craft_bonus"], 9);
        assert_eq!(result.scores[2].categories["card_bonus"], 5);
        assert_eq!(players[1].supply.clay, 3);

        let mut without_reeve = players.clone();
        without_reeve[0].played_cards.clear();
        let result = standings_with_cards(&without_reeve, &cards);
        assert_eq!(result.scores[1].categories["craft_bonus"], 1);
        assert_eq!(result.scores[1].categories["card_bonus"], 0);
        assert_eq!(result.scores[1].tiebreak_resources, 12);
    }

    #[test]
    fn a136_can_pay_a_lower_craft_tier_without_reusing_resources() {
        let mut player = staffed_farm(0, 3);
        player.supply.clay = 5;
        player.improvements.push(Improvement::Pottery);
        assert_eq!(a136_craft_allocation(&player, 0), (2, 0));
        assert_eq!(a136_craft_allocation(&player, 2), (1, 3));
        assert_eq!(a136_craft_and_card_bonus(&player), (0, 5));
        player.supply.clay = 6;
        assert_eq!(a136_craft_and_card_bonus(&player), (1, 5));
    }
}
