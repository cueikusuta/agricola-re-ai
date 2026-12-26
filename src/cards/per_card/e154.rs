// E154 辺境伯 (Margrave) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger card_text, data/bga-card-base-ledger.csv, E154):
//   石の家に住み次第、あなたを含むプレイヤーが改築するたびに食料2を得るとともに、
//   得点計算時に木の家かレンガの家のプレイヤー1人につきボーナス1点を得る。
// Occupation, no cost, 0 printed points, no prerequisite.
//
// Mechanism:
// - Renovation half: `CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse`
//   (food 2). Fired from `dispatch_other_player_renovation` over every seat:
//   any completed renovation (the owner's own included, once the card is in
//   play) gives the owner 2 food when the owner lives in a stone house after
//   the renovation. Renovations made before the owner reaches stone give
//   nothing (non-retroactive). Evidence for the "owner's own renovation
//   counts" reading is the card text's「あなたを含むプレイヤー」; the
//   BGA live-log confirmation is still open (see the spec's review notes).
// - Scoring half: `CardEffect::EndGameBonus { ScoreBonusRule::StoneHouseWoodClayOpponents }`.
//   At end scoring, while the holder lives in a stone house, 1 bonus point per
//   player (any seat) living in a wood or clay house. Computed cross-player in
//   `scoring::compute_cross_player_end_game_bonuses`, like D157.
//
// Spec: data/bga-card-specs/E154.json (review.status needs_resolution, kept as
// is), test contract: data/bga-card-tests/E154.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, ScoreBonusRule};
use crate::model::Good;

/// Returns the CardDefinition for E154 辺境伯 (Margrave).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E154".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse {
                good: Good::Food,
                amount: 2,
            },
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::StoneHouseWoodClayOpponents,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{CardEffect, CardKind, CardSet, ScoreBonusRule};
    use crate::model::{DEFAULT_EVENT_BUDGET, Good, House, Player};
    use crate::score::ScoringInput;
    use std::collections::BTreeMap;

    const E154: &str = "E154";

    fn e154_set() -> CardSet {
        CardSet::new(vec![card_definition()])
    }

    /// Owner (seat 0) holding E154 and living in `owner_house`.
    fn owner_with_card(owner_house: House) -> Player {
        let mut owner = Player::new(0, 0);
        owner.house = owner_house;
        owner.played_cards.push(E154.to_string());
        owner
    }

    /// Apply one renovation: `actor` changes its house from `from` to `to`.
    /// `players` is the table after the renovation; `previous` is the actor's
    /// pre-action snapshot. Returns the table after the reactions.
    fn renovate(
        set: &CardSet,
        mut players: Vec<Player>,
        actor: usize,
        from: House,
        to: House,
    ) -> Vec<Player> {
        let mut previous = players[actor].clone();
        previous.house = from;
        players[actor].house = to;
        let mut budget = DEFAULT_EVENT_BUDGET;
        crate::card_events::dispatch_other_player_renovation(
            set,
            actor,
            &previous,
            &mut players,
            &mut budget,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
        )
        .unwrap();
        players
    }

    // ---- definition contract ---------------------------------------------

    #[test]
    fn e154_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, E154);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.effects.contains(
            &CardEffect::AfterAnyPlayerRenovationGainWhileStoneHouse {
                good: Good::Food,
                amount: 2,
            }
        ));
        assert!(definition.effects.contains(&CardEffect::EndGameBonus {
            rule: ScoreBonusRule::StoneHouseWoodClayOpponents,
        }));
    }

    // ---- renovation half ---------------------------------------------------

    #[test]
    fn e154_other_player_renovation_gives_owner_food_while_owner_is_in_stone() {
        let set = e154_set();
        let owner = owner_with_card(House::Stone);
        let actor = Player::new(1, 0);
        let players = renovate(&set, vec![owner, actor], 1, House::Wood, House::Clay);
        assert_eq!(players[0].supply.get(Good::Food), 2);
        assert_eq!(players[1].supply.get(Good::Food), 0);
    }

    #[test]
    fn e154_other_player_renovation_gives_nothing_before_owner_reaches_stone() {
        let set = e154_set();
        let owner = owner_with_card(House::Clay);
        let actor = Player::new(1, 0);
        let players = renovate(&set, vec![owner, actor], 1, House::Wood, House::Stone);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    #[test]
    fn e154_owner_renovating_into_stone_counts_its_own_renovation() {
        let set = e154_set();
        let owner = owner_with_card(House::Stone);
        let other = Player::new(1, 0);
        let players = renovate(&set, vec![owner, other], 0, House::Clay, House::Stone);
        assert_eq!(players[0].supply.get(Good::Food), 2);
    }

    #[test]
    fn e154_owner_renovation_without_card_in_play_before_it_gives_nothing() {
        let set = e154_set();
        let mut owner = owner_with_card(House::Stone);
        owner.played_cards.clear();
        let other = Player::new(1, 0);
        // The card is not in the owner's pre-action snapshot, so the owner's
        // own renovation is not a reaction (the table has no card either).
        let players = renovate(&set, vec![owner, other], 0, House::Clay, House::Stone);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    #[test]
    fn e154_renovation_without_house_change_gives_nothing() {
        let set = e154_set();
        let owner = owner_with_card(House::Stone);
        let other = Player::new(1, 0);
        let players = renovate(&set, vec![owner, other], 1, House::Stone, House::Stone);
        assert_eq!(players[0].supply.get(Good::Food), 0);
    }

    // ---- scoring half -------------------------------------------------------

    #[test]
    fn e154_scores_one_point_per_wood_or_clay_house_while_owner_is_in_stone() {
        let definitions = vec![card_definition()];
        let owner = owner_with_card(House::Stone);
        let mut wood = Player::new(1, 0);
        wood.house = House::Wood;
        let mut clay = Player::new(2, 0);
        clay.house = House::Clay;
        let mut stone = Player::new(3, 0);
        stone.house = House::Stone;
        let players = vec![owner, wood, clay, stone];
        let inputs = ScoringInput::with_uniform_hand_len(&players, 0);
        assert_eq!(
            crate::cards::compute_cross_player_end_game_bonuses(&inputs, &definitions),
            vec![2, 0, 0, 0]
        );
    }

    #[test]
    fn e154_scores_nothing_while_owner_is_not_in_stone() {
        let definitions = vec![card_definition()];
        let owner = owner_with_card(House::Clay);
        let mut wood = Player::new(1, 0);
        wood.house = House::Wood;
        let players = vec![owner, wood];
        let inputs = ScoringInput::with_uniform_hand_len(&players, 0);
        assert_eq!(
            crate::cards::compute_cross_player_end_game_bonuses(&inputs, &definitions),
            vec![0, 0]
        );
    }
}
