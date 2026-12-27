// A100 後見人 (Curator). Printed effect transcribed in the base ledger,
// row A100. The optional exchange applies once to the whole returning group.
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A100".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::ReturningHomeCurator],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::verified_basic_card_set;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::PendingResolution;
    use crate::returning_home::ReturningHomeResolution;

    fn game_with_a100() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 100,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != "A100");
        }
        game.cards.undealt.retain(|id| id != "A100");
        game.public.players[0].played_cards.push("A100".to_owned());
        game.public.players[0].family = 3;
        game.public.work_quota[0] = 3;
        game.public.active_player = 0;
        game
    }

    fn returning_home(last: Space, food: u32) -> Game {
        let mut game = game_with_a100();
        for space in [
            Space::Forest,
            Space::ClayPit,
            Space::Fishing,
            Space::DayLaborer,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
        game.public.players[0].supply.set(Good::Food, food);
        game.apply_with_decisions(Action {
            space: last,
            detail: Detail::None,
        })
        .unwrap();
        game
    }

    #[test]
    fn a100_owner_can_buy_one_point_or_decline() {
        for (choice, food, points) in [
            (ReturningHomeResolution::Accept, 0, 1),
            (ReturningHomeResolution::Decline, 1, 0),
        ] {
            let mut game = returning_home(Space::ReedBank, 1);
            let pending = game.pending().expect("offer before harvest");
            assert!(crate::returning_home::is_curator_offer(pending));
            assert_eq!(pending.player, 0);
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::to_value(choice).unwrap(),
            })
            .unwrap();
            assert!(game.pending().is_none());
            assert_eq!(game.public.round, 2);
            assert_eq!(game.public.players[0].supply.get(Good::Food), food);
            assert_eq!(game.public.players[0].bonus_points, points);
            assert_eq!(game.public.players[1].bonus_points, 0);
        }
    }

    #[test]
    fn a100_requires_three_own_returns_and_food() {
        // The opponent's Clay Pit cannot supply the third return.
        for (last, food) in [(Space::GrainSeeds, 1), (Space::ReedBank, 0)] {
            let game = returning_home(last, food);
            assert!(game.pending().is_none());
            assert_eq!(game.public.round, 2);
            assert_eq!(game.public.players[0].supply.get(Good::Food), food);
            assert_eq!(game.public.players[0].bonus_points, 0);
        }
    }
}
