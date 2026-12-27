use crate::card_action_space_ops::{
    CardSpaceEffect, NonOwnerToll, SpaceAccess, SpaceAvailability,
};
use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

// E081 Alchemists Lab (錬金術師の研究室, Issue #3733). 台帳 card_text:
// 「このカードは全員が使えるアクションスペースとなる。使ったプレイヤーは
// すでにストックにある種類の建築資材を1つずつ得る。ほかのプレイヤーが
// 使うときは、まずあなたに食料1を渡さなければならない。」
// Cost: none. Prerequisite: 3 played occupations. Printed points: 1.
// Non-owner use requires paying the owner 1 food first; when the user
// cannot pay, the use is illegal (no space may charge an unpayable toll).
// The owner uses the space without paying the toll.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "E081".into(),
        kind: CardKind::MinorImprovement,
        use_limit: None,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3),
            },
            CardEffect::CardActionSpace {
                space: Space::AlchemistsLab,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: Some(NonOwnerToll {
                    good: Good::Food,
                    amount: 1,
                }),
                effect: CardSpaceEffect::OneEachPresentBuildingResource,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{all_per_card_definitions, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    const ID: &str = "E081";

    fn game_with_e081_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "E081 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3733,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.into(),
            },
        }
    }

    fn plain(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }

    fn use_lab() -> Action {
        plain(Space::AlchemistsLab)
    }

    /// Moves `n` occupations from player 0's hand into their played area
    /// (preserving the card-location partition), plays E081, and asserts
    /// the card space was registered.
    fn played_game_with_occupations(n: usize) -> Game {
        let mut g = game_with_e081_in_hand();
        let occs: Vec<String> = g.cards.hands[0]
            .iter()
            .filter(|id| {
                g.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .collect();
        assert!(occs.len() >= n, "hand holds {}", occs.len());
        for id in &occs[..n] {
            let pos = g.cards.hands[0].iter().position(|x| x == id).unwrap();
            g.cards.hands[0].remove(pos);
        }
        g.public.players[0].played_cards = occs[..n].to_vec();
        g.apply(play()).unwrap();
        assert!(g.public.players[0].played_cards.iter().any(|id| id == ID));
        assert_eq!(
            g.public.card_action_spaces.space_for_card(ID),
            Some(Space::AlchemistsLab)
        );
        g
    }

    /// Moves `n` occupations from player 0's hand into their played area
    /// without playing E081 (for the prerequisite rejection case).
    fn game_with_played_occupations(n: usize) -> Game {
        let mut g = game_with_e081_in_hand();
        let occs: Vec<String> = g.cards.hands[0]
            .iter()
            .filter(|id| {
                g.card_set
                    .definition(id)
                    .is_some_and(|c| c.kind == CardKind::Occupation)
            })
            .cloned()
            .collect();
        for id in &occs[..n] {
            let pos = g.cards.hands[0].iter().position(|x| x == id).unwrap();
            g.cards.hands[0].remove(pos);
        }
        g.public.players[0].played_cards = occs[..n].to_vec();
        g
    }

    fn rejected(g: &mut Game, a: Action) {
        let before = g.clone();
        assert!(g.validate_action(&a).is_err());
        assert!(g.apply(a).is_err());
        assert_eq!(g.public, before.public);
        assert_eq!(g.integrity_hash(), before.integrity_hash());
    }

    fn supply(g: &Game, seat: usize) -> (u32, u32, u32, u32, u32) {
        let s = &g.public.players[seat].supply;
        (s.wood, s.clay, s.reed, s.stone, s.food)
    }

    #[test]
    fn definition_and_pool() {
        let d = card_definition();
        assert_eq!(d.id, ID);
        assert_eq!(d.kind, CardKind::MinorImprovement);
        assert!(d.cost.is_empty());
        assert_eq!(d.points, 1);
        assert_eq!(d.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .filter(|c| c.id == ID)
                .collect::<Vec<_>>(),
            vec![d.clone()]
        );
        assert_eq!(card_set_for_game(2, true).definition(ID), Some(&d));
    }

    #[test]
    fn e081_owner_use_gains_one_of_each_present_type() {
        // E081-owner-use: the owner has wood and reed only; clay and stone
        // are absent, so exactly wood +1 and reed +1 are gained and no
        // food toll is charged to the owner themself.
        let mut g = played_game_with_occupations(3);
        // After playing E081 it is player 1's turn; one filler action
        // returns the turn to the owner without touching their supply.
        g.apply(plain(Space::DayLaborer)).unwrap();
        assert_eq!(g.public.active_player, 0);
        g.public.players[0].supply.wood = 2;
        g.public.players[0].supply.reed = 1;
        g.public.players[0].supply.clay = 0;
        g.public.players[0].supply.stone = 0;
        g.public.players[0].supply.food = 0;
        assert!(g.legal_spaces().contains(&Space::AlchemistsLab));
        g.apply(use_lab()).unwrap();
        assert_eq!(supply(&g, 0), (3, 0, 2, 0, 0));
    }

    #[test]
    fn e081_other_player_pays_food_toll_then_gains() {
        // E081-other-pays-food: a non-owner user first pays 1 food to the
        // owner, then gains 1 of each present building resource type.
        let mut g = played_game_with_occupations(3);
        assert_eq!(g.public.active_player, 1);
        let owner_food = g.public.players[0].supply.food;
        g.public.players[1].supply.wood = 1;
        g.public.players[1].supply.clay = 2;
        g.public.players[1].supply.reed = 0;
        g.public.players[1].supply.stone = 3;
        g.public.players[1].supply.food = 2;
        assert!(g.legal_spaces().contains(&Space::AlchemistsLab));
        g.apply(use_lab()).unwrap();
        assert_eq!(supply(&g, 1), (2, 3, 0, 4, 1));
        assert_eq!(g.public.players[0].supply.food, owner_food + 1);
    }

    #[test]
    fn e081_other_player_cannot_pay_is_rejected_atomically() {
        // E081-other-cannot-pay: a non-owner without 1 food cannot use the
        // space; the attempted action leaves the state untouched.
        let mut g = played_game_with_occupations(3);
        g.public.players[1].supply.food = 0;
        g.public.players[1].supply.wood = 1;
        assert!(!g.available_spaces().contains(&Space::AlchemistsLab));
        assert!(!g.legal_spaces().contains(&Space::AlchemistsLab));
        let before = supply(&g, 1);
        rejected(&mut g, use_lab());
        assert_eq!(supply(&g, 1), before);
    }

    #[test]
    fn e081_prerequisite_needs_three_occupations() {
        // With fewer than 3 played occupations the free play is illegal and
        // leaves the state untouched.
        let mut g = game_with_played_occupations(2);
        rejected(&mut g, play());
        // Exactly 3 played occupations satisfy the prerequisite.
        let mut g = game_with_played_occupations(3);
        g.apply(play()).unwrap();
        assert!(g.public.players[0].played_cards.iter().any(|id| id == ID));
    }

    #[test]
    fn e081_space_occupied_until_next_round() {
        let mut g = played_game_with_occupations(3);
        g.public.players[1].supply.food = 2;
        g.apply(use_lab()).unwrap();
        assert!(!g.available_spaces().contains(&Space::AlchemistsLab));
        rejected(&mut g, use_lab());
        for space in [Space::DayLaborer, Space::Fishing] {
            g.apply(plain(space)).unwrap();
        }
        assert_eq!(g.public.round, 2);
        assert!(g.available_spaces().contains(&Space::AlchemistsLab));
    }
}