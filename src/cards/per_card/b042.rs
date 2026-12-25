// B042 Forest Inn (Issue #3085). The printed costs and play window follow
// data/bga-card-specs/B042.json. Compendium v4.1 (unofficial), entry B042,
// clarifies that the visitor pays first and chooses one of three exchanges.
use crate::card_action_space_ops::{
    CardSpaceEffect, CardSpaceExchangeOption, NonOwnerToll, SpaceAccess, SpaceAvailability,
};
use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundFilter,
};
use crate::model::{Good, Space};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "B042".into(),
        kind: CardKind::MinorImprovement,
        use_limit: None,
        cost: vec![(Good::Clay, 1), (Good::Reed, 1)],
        points: 0,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(RoundFilter::range(1, 6)),
            },
            CardEffect::CardActionSpace {
                space: Space::ForestInn,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: Some(NonOwnerToll {
                    good: Good::Food,
                    amount: 1,
                }),
                effect: CardSpaceEffect::ChoiceExchange(
                    [(5, 2), (7, 4), (9, 7)]
                        .into_iter()
                        .map(|(wood, food)| CardSpaceExchangeOption {
                            give: vec![(Good::Wood, wood)],
                            receive: vec![(Good::Wood, 8), (Good::Food, food)],
                        })
                        .collect(),
                ),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{all_per_card_definitions, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};
    const ID: &str = "B042";
    fn game_with_b042_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "B042 must be registered in the default deal pool"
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
                seed: 2793,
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
            detail: Detail::PlayMinor { card_id: ID.into() },
        }
    }
    fn plain(space: Space) -> Action {
        Action {
            space,
            detail: Detail::None,
        }
    }
    fn choose(option: usize) -> Action {
        Action {
            space: Space::ForestInn,
            detail: Detail::CardActionSpaceChoice { option },
        }
    }
    fn funded(round: u8) -> Game {
        let mut g = game_with_b042_in_hand();
        g.public.round = round;
        g.public.players[0].supply.clay = 1;
        g.public.players[0].supply.reed = 1;
        g
    }
    fn ready(actor: usize, wood: u32, food: u32) -> Game {
        let mut g = funded(1);
        g.apply(play()).unwrap();
        if actor == 0 {
            g.apply(plain(Space::DayLaborer)).unwrap();
        }
        assert_eq!(g.public.active_player, actor);
        g.public.players[actor].supply.wood = wood;
        g.public.players[actor].supply.food = food;
        g
    }
    fn rejected(g: &mut Game, a: Action) {
        let before = g.clone();
        assert!(g.validate_action(&a).is_err());
        assert!(g.apply(a).is_err());
        assert_eq!(g.public, before.public);
        assert_eq!(g.integrity_hash(), before.integrity_hash());
    }
    #[test]
    fn definition_and_pool() {
        let d = card_definition();
        assert_eq!(d.id, ID);
        assert_eq!(d.kind, CardKind::MinorImprovement);
        assert_eq!(d.cost, vec![(Good::Clay, 1), (Good::Reed, 1)]);
        assert_eq!(d.points, 0);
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
    fn b042_legal_play_and_too_late() {
        let mut g = funded(6);
        g.apply(play()).unwrap();
        assert!(g.public.players[0].played_cards.iter().any(|id| id == ID));
        assert_eq!(
            g.public.card_action_spaces.space_for_card(ID),
            Some(Space::ForestInn)
        );
        rejected(&mut funded(7), play());
    }
    #[test]
    fn entry_and_atomic_rejection() {
        for (actor, wood, food) in [(0, 4, 0), (1, 4, 1), (1, 9, 0)] {
            let mut g = ready(actor, wood, food);
            assert!(!g.available_spaces().contains(&Space::ForestInn));
            assert!(!g.legal_spaces().contains(&Space::ForestInn));
            rejected(&mut g, plain(Space::ForestInn));
            rejected(&mut g, choose(0));
        }
        let mut g = ready(1, 7, 1);
        rejected(&mut g, choose(2));
        rejected(&mut g, choose(3));
        g.public.card_action_spaces.register_a039_chapel(0);
        g.public.players[1].supply.grain = 1;
        for space in [Space::Forest, Space::Chapel] {
            rejected(&mut g, Action { space, ..choose(0) });
        }
    }
    #[test]
    fn b042_tax_and_explicit_tiers() {
        for actor in [0, 1] {
            for (index, (give, reward)) in [(5, 2), (7, 4), (9, 7)].into_iter().enumerate() {
                let mut g = ready(actor, 9, actor as u32);
                let owner_food = g.public.players[0].supply.food;
                assert!(g.legal_spaces().contains(&Space::ForestInn));
                g.apply(choose(index)).unwrap();
                let supply = &g.public.players[actor].supply;
                assert_eq!((supply.wood, supply.food), (9 - give + 8, reward));
                if actor == 1 {
                    assert_eq!(g.public.players[0].supply.food, owner_food + 1);
                }
            }
        }
    }
    #[test]
    fn headless_highest_affordable() {
        for (wood, food) in [(5, 2), (7, 4), (9, 7)] {
            let mut g = ready(0, wood, 0);
            g.apply(plain(Space::ForestInn)).unwrap();
            let supply = &g.public.players[0].supply;
            assert_eq!((supply.wood, supply.food), (8, food));
        }
    }
    #[test]
    fn occupied_until_next_round() {
        let mut g = ready(1, 5, 1);
        g.public.players[0].supply.wood = 5;
        g.apply(choose(0)).unwrap();
        assert!(!g.available_spaces().contains(&Space::ForestInn));
        rejected(&mut g, choose(0));
        for space in [Space::DayLaborer, Space::Fishing] {
            g.apply(plain(space)).unwrap();
        }
        assert_eq!(g.public.round, 2);
        assert!(g.available_spaces().contains(&Space::ForestInn));
        g.apply(choose(0)).unwrap();
    }
    #[test]
    fn live_replay_and_save() {
        let mut g = game_with_b042_in_hand();
        for a in [
            plain(Space::ClayPit),
            plain(Space::Forest),
            plain(Space::ReedBank),
            plain(Space::DayLaborer),
            play(),
            plain(Space::Forest),
            plain(Space::Fishing),
            plain(Space::DayLaborer),
            plain(Space::Fishing),
            plain(Space::Forest),
            plain(Space::DayLaborer),
        ] {
            g.apply(a).unwrap();
        }
        assert_eq!(g.public.players[1].supply.wood, 9);
        g.apply(choose(0)).unwrap();
        assert_eq!(g.public.players[1].supply.wood, 12);
        let replay = Game::replay_with_setup_and_start_player(
            g.config.clone(),
            g.log.card_set.card_set().clone(),
            g.log.initial_hands.clone(),
            Some(0),
            &g.log.events,
        )
        .unwrap();
        let loaded = Game::load_json(&g.save_json().unwrap()).unwrap();
        for other in [replay, loaded] {
            assert_eq!(other.state_hash(), g.state_hash());
            assert_eq!(other.integrity_hash(), g.integrity_hash());
        }
    }
}
