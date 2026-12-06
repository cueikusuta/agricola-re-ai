//! Cross-player and start-of-scoring evaluation engine for endgame scoring cards.
//!
//! Coordinates scoring rules that either:
//! - mutate the effective scoring state at the start of scoring (e.g., `B133` Village Peasant
//!   gaining vegetables equal to `min(major_improvements, minor_improvements, occupations)` before
//!   base categories and zero-negative checks are evaluated), or
//! - read across all players in the game (e.g., `A136` Drudgery Reeve, `C135` Constable,
//!   `D154` Chimney Sweep, `D157` Party Organizer, `E154` Margrave).
//!
//! Public entry points intentionally mirror the PR #726 (`B6: V12+V06`) scoring surface
//! (`score_with_cards_in_players`, `score_with_cards_in_state`, `standings_with_cards_in_state`)
//! so downstream reconciliation is straightforward.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet, ScoreBonusRule};
use crate::model::{House, Player, PublicState};
use crate::score::{score, Score, Standings};

fn player_has_rule(
    definitions: &[CardDefinition],
    player: &Player,
    target: ScoreBonusRule,
) -> bool {
    player.played_cards.iter().any(|id| {
        definitions
            .iter()
            .find(|c| &c.id == id)
            .is_some_and(|card| {
                card.effects
                    .iter()
                    .any(|e| matches!(e, CardEffect::EndGameBonus { rule } if *rule == target))
            })
    })
}

fn any_player_has_rule(
    definitions: &[CardDefinition],
    players: &[Player],
    target: ScoreBonusRule,
) -> bool {
    players
        .iter()
        .any(|p| player_has_rule(definitions, p, target))
}

/// Returns a scoring-time clone of `player` after applying start-of-scoring gains
/// (such as `B133` Village Peasant).
fn apply_start_of_scoring_gains(definitions: &[CardDefinition], player: &Player) -> Player {
    let mut effective = player.clone();
    if player_has_rule(
        definitions,
        player,
        ScoreBonusRule::StartOfScoringVegetablesByMinCardTriplet,
    ) {
        let majors = player.improvements.len() as u32;
        let mut minors = 0u32;
        let mut occupations = 0u32;
        for id in &player.played_cards {
            if let Some(card) = definitions.iter().find(|c| &c.id == id) {
                match card.kind {
                    CardKind::MinorImprovement => minors += 1,
                    CardKind::Occupation => occupations += 1,
                }
            }
        }
        let gained_veg = majors.min(minors).min(occupations);
        effective.supply.vegetable = effective.supply.vegetable.saturating_add(gained_veg);
    }
    effective
}

/// Evaluates cross-player endgame bonuses for `player` given all `players` in the game.
fn cross_player_end_game_bonus(
    definitions: &[CardDefinition],
    players: &[Player],
    player: &Player,
    base_score: &Score,
) -> i32 {
    let mut bonus = 0i32;

    // A136 監督官 (Drudgery Reeve): at end scoring, EACH player with at least 1/2/3 of each
    // building resource (wood, clay, reed, stone) receives 1/3/5 bonus points (single tier).
    if any_player_has_rule(
        definitions,
        players,
        ScoreBonusRule::AllBuildingResourcesThresholds,
    ) {
        let min_building = player
            .supply
            .wood
            .min(player.supply.clay)
            .min(player.supply.reed)
            .min(player.supply.stone);
        bonus += match min_building {
            0 => 0,
            1 => 1,
            2 => 3,
            _ => 5,
        };
    }

    // C135 村長 (Constable): at end scoring, EACH player with zero negative points receives
    // 3 bonus points. Evaluated on `base_score` (after start-of-scoring B133 vegetables,
    // including all base categories & begging, and excluding E159's positive family-rate override).
    if any_player_has_rule(
        definitions,
        players,
        ScoreBonusRule::NoNegativePointsAllPlayers,
    ) && base_score.categories.values().all(|&v| v >= 0)
    {
        bonus += 3;
    }

    // D154 煙突掃除人 (Chimney Sweep): owner gets +1 bonus point per OTHER player living in a
    // stone house.
    if player_has_rule(
        definitions,
        player,
        ScoreBonusRule::OtherPlayersInStoneHouse,
    ) {
        let others_in_stone = players
            .iter()
            .filter(|other| other.id != player.id && other.house == House::Stone)
            .count() as i32;
        bonus += others_in_stone;
    }

    // D157 パーティー主催者 (Party Organizer): owner gets +3 bonus points if ONLY the owner
    // has 5 people (0 on ties).
    if player_has_rule(definitions, player, ScoreBonusRule::SoleFivePeople)
        && player.family == 5
        && players
            .iter()
            .all(|other| other.id == player.id || other.family != 5)
    {
        bonus += 3;
    }

    // E154 辺境伯 (Margrave): if the owner lives in a stone house, owner gets +1 bonus point
    // per player living in a wood or clay house.
    if player_has_rule(
        definitions,
        player,
        ScoreBonusRule::WoodOrClayHousePlayersIfStoneHouse,
    ) && player.house == House::Stone
    {
        let wood_or_clay = players
            .iter()
            .filter(|p| matches!(p.house, House::Wood | House::Clay))
            .count() as i32;
        bonus += wood_or_clay;
    }

    bonus
}

/// Computes a player's full score given the full table of `players` and a borrowed slice of
/// `CardDefinition`s.
pub fn score_with_cards_for_definitions_in_players(
    definitions: &[CardDefinition],
    players: &[Player],
    player_id: usize,
) -> Score {
    let player = players
        .iter()
        .find(|p| p.id == player_id)
        .or_else(|| players.get(player_id))
        .expect("player_id must exist in players slice");
    let effective = apply_start_of_scoring_gains(definitions, player);
    let mut result = score(&effective);
    let own_bonus = crate::cards::end_game_bonus_for_definitions(definitions, &effective);
    let cross_bonus = cross_player_end_game_bonus(definitions, players, &effective, &result);
    let extra = own_bonus + cross_bonus;
    result.categories.insert("card_bonus".to_owned(), extra);
    result.total += extra;
    result
}

/// Computes a player's full score given all `players` in the game and an active `CardSet`.
pub fn score_with_cards_in_players(players: &[Player], player_id: usize, cards: &CardSet) -> Score {
    score_with_cards_for_definitions_in_players(&cards.definitions, players, player_id)
}

/// Computes a player's full score from `PublicState` and an active `CardSet`.
pub fn score_with_cards_in_state(public: &PublicState, player_id: usize, cards: &CardSet) -> Score {
    score_with_cards_in_players(&public.players, player_id, cards)
}

/// Computes full standings from `PublicState` and an active `CardSet`.
pub fn standings_with_cards_in_state(public: &PublicState, cards: &CardSet) -> Standings {
    crate::score::standings_with_cards(&public.players, cards)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::verified_endgame_scoring_cards;
    use crate::model::{Animal, Crop, Improvement, Pasture, Tile};

    fn zero_negative_player(id: usize) -> Player {
        let mut p = Player::new(id, 0);
        // 2 rooms already at cells 0 and 5. Fill remaining 13 cells so unused = 0:
        // 2 fields (cells 1, 2) with grain and vegetable
        p.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        // 3 pastures covering cells 3..=14 (skipping room 5)
        let p1_cells = vec![3, 4, 8, 9];
        let p2_cells = vec![6, 7, 11, 12];
        let p3_cells = vec![10, 13, 14];
        for &c in &p1_cells {
            p.farm[c].tile = Tile::Pasture { id: 0 };
        }
        for &c in &p2_cells {
            p.farm[c].tile = Tile::Pasture { id: 1 };
        }
        for &c in &p3_cells {
            p.farm[c].tile = Tile::Pasture { id: 2 };
        }
        p.pastures = vec![
            Pasture {
                id: 0,
                cells: p1_cells,
                animal: Some(Animal::Sheep),
                quantity: 1,
            },
            Pasture {
                id: 1,
                cells: p2_cells,
                animal: Some(Animal::Boar),
                quantity: 1,
            },
            Pasture {
                id: 2,
                cells: p3_cells,
                animal: Some(Animal::Cattle),
                quantity: 1,
            },
        ];
        p
    }

    #[test]
    fn a136_scores_all_players_at_thresholds() {
        let cards = CardSet {
            definitions: verified_endgame_scoring_cards(3),
        };
        let mut p0 = Player::new(0, 0);
        p0.played_cards.push("A136".to_owned());
        p0.supply.wood = 1;
        p0.supply.clay = 1;
        p0.supply.reed = 1;
        p0.supply.stone = 1;

        let mut p1 = Player::new(1, 0);
        p1.supply.wood = 3;
        p1.supply.clay = 4;
        p1.supply.reed = 3;
        p1.supply.stone = 5;

        let mut p2 = Player::new(2, 0);
        p2.supply.wood = 2;
        p2.supply.clay = 2;
        p2.supply.reed = 2;
        p2.supply.stone = 0;

        let players = vec![p0, p1, p2];
        assert_eq!(
            score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
            1
        );
        assert_eq!(
            score_with_cards_in_players(&players, 1, &cards).categories["card_bonus"],
            5
        );
        assert_eq!(
            score_with_cards_in_players(&players, 2, &cards).categories["card_bonus"],
            0
        );
    }

    #[test]
    fn b133_removes_vegetable_penalty_before_c135_check() {
        let cards = CardSet {
            definitions: verified_endgame_scoring_cards(3),
        };
        let mut p0 = zero_negative_player(0);
        // Remove vegetable so base vegetables would be -1 without B133.
        p0.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p0.improvements.push(Improvement::Fireplace2);
        p0.played_cards.push("B133".to_owned());
        p0.played_cards.push("D029".to_owned()); // 1 minor, 1 occ (B133), 1 major -> min = 1 veg

        let mut p1 = Player::new(1, 0);
        p1.played_cards.push("C135".to_owned());

        let players = vec![p0, p1];
        let s0 = score_with_cards_in_players(&players, 0, &cards);
        assert_eq!(s0.categories["vegetables"], 1);
        assert_eq!(s0.categories["card_bonus"], 3);
    }

    #[test]
    fn d157_sole_five_people_awards_three_and_zero_on_tie() {
        let cards = CardSet {
            definitions: verified_endgame_scoring_cards(4),
        };
        let mut p0 = Player::new(0, 0);
        p0.played_cards.push("D157".to_owned());
        p0.family = 5;
        let mut p1 = Player::new(1, 0);
        p1.family = 4;

        let solo = vec![p0.clone(), p1.clone()];
        assert_eq!(
            score_with_cards_in_players(&solo, 0, &cards).categories["card_bonus"],
            3
        );

        p1.family = 5;
        let tied = vec![p0, p1];
        assert_eq!(
            score_with_cards_in_players(&tied, 0, &cards).categories["card_bonus"],
            0
        );
    }
}
