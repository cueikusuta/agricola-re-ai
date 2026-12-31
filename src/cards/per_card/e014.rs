// E014 - data/bga-card-specs/E014.json
use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CommitBoundary,
    GrantBuildRoomCondition,
};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        id: "E014".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
            frequency: AnytimeFrequency::Unlimited,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::GrantBuildRoomWithoutPerson {
                condition: GrantBuildRoomCondition::AllOtherPlayersMoreFamily,
            },
        })],
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::cards::card_set_for_game;
    use crate::engine::{
        action_grant_tests::{draft, replay, roundtrip, take},
        Action, AnytimePayload, Detail, FreeAction,
    };
    use crate::model::{Game, Space, Tile};

    fn build() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "E014".into(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    fn build_at(cell: usize) -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "E014".into(),
            effect_index: 0,
            payload: AnytimePayload::FarmCells(vec![cell]),
        }
    }

    fn choices(game: &Game) -> Vec<FreeAction> {
        game.legal_anytime_actions(0)
            .into_iter()
            .filter(|action| {
                matches!(action, FreeAction::CardAnytime { card_id, .. } if card_id == "E014")
            })
            .collect()
    }

    #[test]
    fn definition_and_pool() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition("E014").unwrap();
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    fn play(game: &mut Game) {
        let wood = game.public.players[0].supply.wood;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E014".into(),
            },
        })
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, wood - 1);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "E014"));
    }

    fn setup(players: usize, wood: u32, tied: bool) -> Game {
        let mut game = draft("E014", players);
        game.public.players[0].supply.wood = wood + 1;
        game.public.players[0].supply.reed = 2;
        for opponent in &mut game.public.players[1..] {
            opponent.family = 3;
        }
        if tied {
            game.public.players[1].family = 2;
        }
        game
    }

    fn return_to_owner(game: &mut Game) {
        take(game, Space::Fishing);
        if game.config.players == 3 {
            take(game, Space::DayLaborer);
        }
        assert_eq!(game.public.active_player, 0);
    }

    #[test]
    fn pays_normal_cost_without_using_a_worker() {
        for players in [2, 3] {
            let mut game = setup(players, 5, false);
            let initial = game.clone();
            play(&mut game);
            return_to_owner(&mut game);
            let choices = choices(&game);
            assert!(choices.len() >= 2);
            let workers = game.public.workers_placed[0];
            let rooms = |g: &Game| {
                g.public.players[0]
                    .farm
                    .iter()
                    .filter(|c| matches!(c.tile, Tile::Room))
                    .count()
            };
            let before = rooms(&game);
            game.apply_free(0, build()).unwrap();
            assert_eq!(rooms(&game), before + 1);
            let supply = &game.public.players[0].supply;
            assert_eq!((supply.wood, supply.reed), (0, 0));
            assert_eq!(game.public.workers_placed[0], workers);
            assert_eq!(game.public.active_player, 0);
            take(&mut game, Space::Forest);
            assert_eq!(game.public.workers_placed[0], workers + 1);
            replay(initial, &game);
        }
    }

    #[test]
    fn tie_or_short_payment_blocks_build() {
        for (wood, tied) in [(5, true), (4, false)] {
            let mut game = setup(3, wood, tied);
            play(&mut game);
            return_to_owner(&mut game);
            assert!(choices(&game).is_empty());
            assert!(game.apply_free(0, build()).is_err());
            assert!(game.apply_free(0, build_at(1)).is_err());
        }
    }

    pub(crate) fn room_build_ready_from_draft() -> (Game, Game) {
        let mut game = draft("E014", 2);
        let initial = game.clone();
        take(&mut game, Space::Forest);
        take(&mut game, Space::Fishing);
        play(&mut game);
        // Leave Forest untouched in round two so seat one can collect six wood.
        for space in [
            Space::DayLaborer,
            // Round two
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Fishing,
            Space::ReedBank,
            // Round three
            Space::DayLaborer,
            Space::Forest,
            Space::Fishing,
            Space::GrainSeeds,
            // Round four
            Space::Forest,
        ] {
            take(&mut game, space);
        }
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        })
        .unwrap();
        take(&mut game, Space::ReedBank);
        take(&mut game, Space::Fishing);
        // Family growth appears in rounds 5-7.
        while game.public.round < 7
            && !game
                .public
                .revealed
                .contains(&crate::model::RoundCard::FamilyGrowthWithRoom)
        {
            for space in [
                Space::DayLaborer,
                Space::Fishing,
                Space::Forest,
                Space::GrainSeeds,
            ] {
                take(&mut game, space);
            }
        }
        take(&mut game, Space::DayLaborer);
        take(&mut game, Space::FamilyGrowthWithRoom);
        (initial, game)
    }

    #[test]
    fn room_build_roundtrips_from_draft() {
        let (initial, mut game) = room_build_ready_from_draft();
        let choices = choices(&game);
        assert!(choices.len() >= 2);
        game.apply_free(0, choices.last().unwrap().clone()).unwrap();
        roundtrip(initial, &game);
    }
}
