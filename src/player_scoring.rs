//! Cross-player end-game scoring evaluation engine.
//!
//! Holds scoring rules whose printed text reaches ACROSS the player table
//! instead of stopping at the card owner, so they cannot be answered by the
//! owner-only `cards::end_game_bonus` path. Today that is `A136` 監督官
//! (Drudgery Reeve): every player holding at least 1/2/3 of each building
//! resource (wood, clay, reed, stone) receives 1/3/5 bonus points (single
//! tier); the rule fires as soon as any player has played the card and is
//! then evaluated for every player from the live final state.
//!
//! Public entry points (`score_with_cards_in_players`,
//! `score_with_cards_in_state`, `standings_with_cards_in_state`) intentionally
//! mirror the existing `score` module surface so downstream reconciliation is
//! straightforward. `score::score_with_cards` delegates here with a one-player
//! table, keeping the single-player API byte-for-byte compatible.

use crate::cards::{CardDefinition, CardEffect, CardSet, ScoreBonusRule};
use crate::model::{Player, PublicState};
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

/// Evaluates cross-player endgame bonuses for `player` given all `players` in
/// the game. The value is read from the live final state and never joins the
/// printed `card_points`; it is reported through the `card_bonus` category.
fn cross_player_end_game_bonus(
    definitions: &[CardDefinition],
    players: &[Player],
    player: &Player,
) -> i32 {
    let mut bonus = 0i32;

    // A136 監督官 (Drudgery Reeve): at end scoring, EACH player with at least
    // 1/2/3 of each building resource (wood, clay, reed, stone) receives
    // 1/3/5 bonus points (single tier; the highest reached threshold scores).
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

    bonus
}

/// Computes a player's full score given the full table of `players` and a
/// borrowed slice of `CardDefinition`s.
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
    let mut result = score(player);
    let own_bonus = crate::cards::end_game_bonus_for_definitions(definitions, player);
    let cross_bonus = cross_player_end_game_bonus(definitions, players, player);
    let extra = own_bonus + cross_bonus;
    result.categories.insert("card_bonus".to_owned(), extra);
    result.total += extra;
    result
}

/// Computes a player's full score given all `players` in the game and an
/// active `CardSet`.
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
    use crate::cards::{verified_band_a_cards, CardKind, PostPlayDestination};
    use crate::model::Good;

    fn a136_card() -> CardDefinition {
        verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A136")
            .expect("A136 must be defined in verified_band_a_cards")
    }

    fn filler_def(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn a136_set() -> CardSet {
        CardSet {
            definitions: vec![
                a136_card(),
                filler_def("occ1"),
                filler_def("occ2"),
                filler_def("occ3"),
            ],
        }
    }

    fn building_player(id: usize, each: u32) -> Player {
        let mut player = Player::new(id, 0);
        player.supply.wood = each;
        player.supply.clay = each;
        player.supply.reed = each;
        player.supply.stone = each;
        player
    }

    #[test]
    fn a136_scores_all_players_at_thresholds() {
        let cards = a136_set();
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
    fn a136_bonus_reaches_players_without_the_card() {
        let cards = a136_set();
        let mut holder = Player::new(1, 0);
        holder.played_cards.push("A136".to_owned());
        holder.supply.wood = 1;
        holder.supply.clay = 1;
        holder.supply.reed = 1;
        holder.supply.stone = 1;
        let non_holder = building_player(0, 2);

        let players = vec![non_holder, holder];
        // The non-holder still scores the printed 3-point tier.
        assert_eq!(
            score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
            3
        );
    }

    #[test]
    fn a136_grants_nothing_when_no_player_holds_the_card() {
        let cards = a136_set();
        let players = vec![building_player(0, 3), building_player(1, 4)];
        assert_eq!(
            score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
            0
        );
        assert_eq!(
            score_with_cards_in_players(&players, 1, &cards).categories["card_bonus"],
            0
        );
    }

    #[test]
    fn a136_thresholds_are_single_tier() {
        let cards = a136_set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("A136".to_owned());
        owner.supply.wood = 4;
        owner.supply.clay = 5;
        owner.supply.reed = 4;
        owner.supply.stone = 6;
        let players = vec![owner];
        // 4+ of every building resource is still the single 5-point tier,
        // never the cumulative 1+3+5.
        let scored = score_with_cards_in_players(&players, 0, &cards);
        assert_eq!(scored.categories["card_bonus"], 5);
        assert_eq!(scored.total, score(&players[0]).total + 5);
    }

    #[test]
    fn a136_owner_only_path_stays_zero() {
        // The owner-only `end_game_bonus` path must not double-count the rule;
        // `player_scoring` is the single evaluation point.
        let cards = a136_set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("A136".to_owned());
        owner.supply.wood = 3;
        owner.supply.clay = 3;
        owner.supply.reed = 3;
        owner.supply.stone = 3;
        assert_eq!(
            crate::cards::end_game_bonus_for_definitions(&cards.definitions, &owner),
            0
        );
    }

    #[test]
    fn a136_all_building_resources_are_required() {
        let cards = a136_set();
        for missing in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
            let mut owner = building_player(0, 2);
            owner.played_cards.push("A136".to_owned());
            owner.supply.set(missing, 0);
            let players = vec![owner];
            assert_eq!(
                score_with_cards_in_players(&players, 0, &cards).categories["card_bonus"],
                0,
                "a single empty building resource column blocks the bonus ({missing:?})"
            );
        }
    }
}
