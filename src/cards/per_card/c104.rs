// Issue #3459. Ledger C104 and BGA wiki /cardlist_440/ (secondary).
// Lookout Revised Appendix, Goods. See docs/rule-decisions.md C104:
// the 1st-4th uses grant 6/7/8/9 distinct goods and 1 begging marker.
// The 2026-12-27 user-approved provisional ruling allows a 5th+ use with
// 1 begging marker and 0 goods; selection() returns the empty mask for it.
use crate::card_action_space_ops::{
    CardSpaceEffect, SpaceAccess, SpaceAvailability, SpaceUseBlockReason,
};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Animal, Good, Player, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "C104".into(),
        kind: CardKind::Occupation,
        use_limit: None,
        cost: vec![],
        points: 0,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::CardActionSpace {
            space: Space::Collector,
            access: SpaceAccess::OwnerOnly,
            availability: SpaceAvailability::Always,
            non_owner_toll: None,
            effect: CardSpaceEffect::Collector { uses: 0 },
        }],
    }
}

// CardActionSpaceChoice indexes masks in ascending order. Bits 0..6 are
// stock goods, 7..9 are livestock. Option zero is the plain-action default.
pub(crate) fn selection(uses: u8, index: usize) -> Result<u16, SpaceUseBlockReason> {
    let Some(&count) = [210, 120, 45, 10].get(usize::from(uses)) else {
        return if index == 0 {
            Ok(0)
        } else {
            Err(SpaceUseBlockReason::InvalidExchangeOption { index, count: 1 })
        };
    };
    (0u16..1024)
        .filter(|mask| mask.count_ones() == 6 + u32::from(uses))
        .nth(index)
        .ok_or(SpaceUseBlockReason::InvalidExchangeOption { index, count })
}

pub(crate) fn collect(player: &mut Player, mask: u16) -> impl Iterator<Item = Animal> {
    player.begging += 1;
    let goods = [
        Good::Wood,
        Good::Clay,
        Good::Reed,
        Good::Stone,
        Good::Food,
        Good::Grain,
        Good::Vegetable,
    ];
    for (bit, good) in goods.into_iter().enumerate() {
        if mask & (1 << bit) != 0 {
            player.supply.set(good, player.supply.get(good) + 1);
        }
    }
    [Animal::Sheep, Animal::Boar, Animal::Cattle]
        .into_iter()
        .enumerate()
        .filter_map(move |(bit, animal)| (mask & (128 << bit) != 0).then_some(animal))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    const CARD: &str = "C104";

    fn c104_game() -> Game {
        let set = card_set_for_game(4, true);
        assert!(
            set.definition(CARD).is_some(),
            "C104 must be in the 4-player deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
        hands[0].push(CARD.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD)
                .map(|card| card.id.clone())
                .collect();
            deck.sort();
            let mut deck = deck.into_iter();
            for hand in hands.iter_mut() {
                let fixed = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(deck.by_ref().take(7 - fixed));
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3722,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("C104 four-player game setup")
    }

    #[test]
    fn c104_all_distinct_selections() {
        for (uses, count) in [210, 120, 45, 10].into_iter().enumerate() {
            let mut previous = 0;
            for index in 0..count {
                let mask = selection(uses as u8, index).unwrap();
                assert!(mask > previous && mask < 1024);
                assert_eq!(mask.count_ones(), 6 + uses as u32);
                previous = mask;
            }
            assert!(selection(uses as u8, count).is_err());
        }
        assert_eq!(selection(4, 0), Ok(0));
        assert!(selection(4, 1).is_err());
        assert_eq!(selection(9, 0), Ok(0));
    }

    #[test]
    fn c104_owner_only_and_atomic_choice() {
        let mut game = c104_game();
        assert!(!game.available_spaces().contains(&Space::Collector));
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.into(),
            },
        })
        .unwrap();
        let choose = |option| Action {
            space: Space::Collector,
            detail: Detail::CardActionSpaceChoice { option },
        };
        assert!(game.apply(choose(0)).is_err());
        for space in [Space::Forest, Space::Grove, Space::Copse] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.active_player, 0);
        let before = game.public.clone();
        assert!(game.apply(choose(210)).is_err());
        assert_eq!(game.public, before);
        game.apply(choose(0)).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.begging, 1);
        assert_eq!(owner.supply.food, before.players[0].supply.food + 1);
        assert_eq!(owner.supply.wood, before.players[0].supply.wood + 1);
        assert_eq!(owner.supply.vegetable, before.players[0].supply.vegetable);
        assert!(game.public.used.contains(&Space::Collector));

        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
        let mut changed: serde_json::Value = serde_json::from_str(&saved).unwrap();
        let uses = changed
            .pointer_mut("/public/card_action_spaces/spaces/C104/effect/Collector/uses")
            .unwrap();
        assert_eq!(*uses, 1);
        *uses = 3.into();
        assert!(Game::load_json(&changed.to_string())
            .unwrap_err()
            .contains("C104"));

        // Finish each work phase with ordinary placements. The first harvest
        // is after round four, so no feeding can affect the begging counts.
        for round in 2..=4 {
            while game.public.round < round {
                let space = [
                    Space::DayLaborer,
                    Space::Fishing,
                    Space::Forest,
                    Space::ClayPit,
                    Space::Grove,
                    Space::Hollow,
                    Space::Copse,
                    Space::TravelingPlayers,
                ]
                .into_iter()
                .find(|space| game.available_spaces().contains(space))
                .unwrap();
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
            assert_eq!(game.public.active_player, 0);
            let vegetables = game.public.players[0].supply.vegetable;
            game.apply(choose(0)).unwrap();
            let owner = &game.public.players[0];
            assert_eq!(owner.begging, u32::from(round));
            assert_eq!(owner.supply.vegetable, vegetables + 1);
        }
        let mut registry = game.public.card_action_spaces.clone();
        registry.clear_round_occupancy();
        assert!(matches!(
            registry.get(CARD).unwrap().effect,
            CardSpaceEffect::Collector { uses: 4 }
        ));
        let board = game.card_action_board();
        assert!(registry
            .can_use_space(CARD, 0, &game.public.players[0].supply, &board)
            .is_ok());
        let mut owner = game.public.players[0].clone();
        let begging_before = owner.begging;
        let wood_before = owner.supply.wood;
        let mut supplies: Vec<_> = game.public.players.iter().map(|p| p.supply.clone()).collect();
        let mut bonus_points = vec![0; 4];
        for _ in 0..2 {
            let outcome = registry
                .resolve_space_with_choice(
                    CARD,
                    0,
                    &mut supplies,
                    &mut bonus_points,
                    &board,
                    Some(0),
                )
                .expect("the 5th and later uses remain legal");
            assert_eq!(outcome.collector_mask, Some(0));
            let mut gained = collect(&mut owner, outcome.collector_mask.unwrap());
            assert!(gained.next().is_none(), "5th+ uses grant no goods");
        }
        assert_eq!(owner.begging, begging_before + 2);
        assert_eq!(owner.supply.wood, wood_before);
    }
}
