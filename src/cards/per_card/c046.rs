use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for C046 マンドリン (Mandoline).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C046".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![
                    AnytimeWindowKind::OwnTurnBeforeWork,
                    AnytimeWindowKind::OwnTurnAfterWork,
                ],
                frequency: AnytimeFrequency::OncePerRound,
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::PlaceOnFutureRoundSpaces {
                    cost: vec![(Good::Vegetable, 1)],
                    payload: RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                    allow_batch_quantity: false,
                },
            }),
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{can_play, card_set_for_game, verified_basic_card_set};
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::model::{Config, Game, Player};

    const CARD: &str = "C046";

    fn activate() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    fn fixture() -> Game {
        let mut set = verified_basic_card_set(2).unwrap();
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 46,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).unwrap();
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].supply.food = 0;
        game
    }

    #[test]
    fn c046_play_requires_one_wood() {
        for count in 2..=4 {
            let set = card_set_for_game(count, true);
            let card = set.definition(CARD).unwrap();
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            let mut player = Player::new(0, 0);
            assert!(!can_play(&set, card, &player, 5, 0));
            player.supply.wood = 1;
            assert!(can_play(&set, card, &player, 5, 0));
        }
    }

    #[test]
    fn c046_once_per_round_with_overlapping_deliveries() {
        let mut game = fixture();
        assert!(!game.legal_anytime_actions(0).contains(&activate()));
        assert!(game.apply_free(0, activate()).is_err());
        game.public.players[0].supply.vegetable = 2;
        assert!(game.legal_anytime_actions(0).contains(&activate()));
        game.apply_free(0, activate()).unwrap();
        assert!(!game.legal_anytime_actions(0).contains(&activate()));
        assert!(game.apply_free(0, activate()).is_err());
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.vegetable, 1);
        assert_eq!(owner.bonus_points, 1);
        assert_eq!(owner.supply.food, 0);
        game.start_round().unwrap();
        assert_eq!(game.public.players[0].supply.food, 1);
        game.apply_free(0, activate()).unwrap();
        assert_eq!(game.public.players[0].bonus_points, 2);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        for expected in [3, 4, 4] {
            game.start_round().unwrap();
            assert_eq!(game.public.players[0].supply.food, expected);
        }
    }

    #[test]
    fn c046_last_round_still_scores_without_future_food() {
        let mut game = fixture();
        while game.public.round < 13 {
            game.start_round().unwrap();
        }
        game.public.players[0].supply.vegetable = 2;
        game.apply_free(0, activate()).unwrap();
        game.start_round().unwrap();
        assert!(game.legal_anytime_actions(0).contains(&activate()));
        game.apply_free(0, activate()).unwrap();
        let owner = &game.public.players[0];
        assert_eq!(owner.bonus_points, 2);
        assert_eq!(owner.supply.vegetable, 0);
        assert_eq!(owner.supply.food, 1);
        assert!(owner.round_space_deliveries.is_empty());
    }
}
