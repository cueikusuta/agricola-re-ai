// A039 礼拝所 (Chapel) - representative card-hosted action space (Issue #3085).
// Plain line comments only: build.rs includes this file inside a generated
// module, where inner doc comments (`//!`) are rejected.

use crate::card_action_space_ops::{
    CardSpaceEffect, NonOwnerToll, SpaceAccess, SpaceAvailability,
};
use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for A039 Chapel.
///
/// Chapel remains in the owner's played area and is an action space available
/// to every player. The acting player gains three bonus points. A non-owner
/// must pay one grain to the owner before using it; the owner pays no toll.
/// Issue #3085 ruling: the acting player receives the three bonus points. A
/// non-owner actor still pays one grain to the owner before using the space.
/// The older structured effect JSON's owner-targeted reward steps conflict with
/// that ruling and are not used as the engine's source of truth.
///
/// Scope decision for Issue #3085: this mechanism covers card-space identity,
/// all-player/owner access, ordinary round occupancy, and atomic payment to the
/// owner. B042's three-way exchange choice is a separate follow-up mechanism.
/// D051's relocation window is explicitly deferred by the Issue #3085 ruling;
/// it is not hidden behavior of this declaration or implemented here.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A039".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 3), (Good::Clay, 2)],
        points: 3,
        effects: vec![CardEffect::CardActionSpace {
            space: Space::Chapel,
            access: SpaceAccess::AllPlayers,
            availability: SpaceAvailability::Always,
            non_owner_toll: Some(NonOwnerToll {
                good: Good::Grain,
                amount: 1,
            }),
            effect: CardSpaceEffect::BonusPoints(3),
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_action_space_ops::{
        CardSpaceEffect, NonOwnerToll, SpaceAccess, SpaceAvailability,
    };
    use crate::cards::{
        all_per_card_definitions, verified_band_a_cards, verified_basic_card_set, CardEffect,
        CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};

    const CARD: &str = "A039";

    fn game_with_a039_in_hand() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        assert!(set.definition(CARD).is_none());
        set.definitions.push(card_definition());
        // A016 supplies clay and A112 supplies grain through their printed
        // on-play effects in the replay scenario below. Keep both in the
        // initial hands without granting those effects during construction.
        for id in ["A016", "A112"] {
            if set.definition(id).is_none() {
                let card = verified_band_a_cards()
                    .into_iter()
                    .find(|card| card.id == id)
                    .unwrap_or_else(|| panic!("{id} definition"));
                set.definitions.push(card);
            }
        }
        let mut hands = vec![
            vec![CARD.to_owned(), "A016".to_owned()],
            vec!["A112".to_owned()],
        ];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let assigned = hands.clone();
            let mut remaining = set
                .definitions
                .iter()
                .filter(|card| {
                    card.kind == kind
                        && !assigned
                            .iter()
                            .flatten()
                            .any(|id| id == &card.id)
                });
            for hand in &mut hands {
                let filled = hand
                    .iter()
                    .filter(|id| {
                        set.definition(id)
                            .is_some_and(|card| card.kind == kind)
                    })
                    .count();
                hand.extend(
                    remaining
                        .by_ref()
                        .take(7 - filled)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3039,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("A039 game setup")
    }

    fn chapel() -> Action {
        Action {
            space: Space::Chapel,
            detail: Detail::None,
        }
    }

    fn played(game: &Game, player: usize, id: &str) -> bool {
        game.public.players[player]
            .played_cards
            .iter()
            .any(|card| card == id)
    }

    fn play_a039(game: &mut Game) {
        // The behavioral fixture funds A039 directly. The separate replay
        // scenario acquires these resources through recorded actions instead.
        game.public.players[0].supply.wood = 3;
        game.public.players[0].supply.clay = 2;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("play A039");
        assert!(game.public.players[0].played_cards.iter().any(|id| id == CARD));
        assert_eq!(
            game.public.card_action_spaces.space_for_card(CARD),
            Some(Space::Chapel)
        );
    }

    #[test]
    fn a039_definition_declares_the_shared_chapel_space() {
        let card = card_definition();
        assert_eq!(card.id, "A039");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 3), (Good::Clay, 2)]);
        assert_eq!(card.points, 3);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::CardActionSpace {
                space: Space::Chapel,
                access: SpaceAccess::AllPlayers,
                availability: SpaceAvailability::Always,
                non_owner_toll: Some(NonOwnerToll {
                    good: Good::Grain,
                    amount: 1,
                }),
                effect: CardSpaceEffect::BonusPoints(3),
            }]
        );
        assert_eq!(all_per_card_definitions().iter().filter(|c| c.id == "A039").count(), 1);
    }

    #[test]
    fn a039_engine_checks_toll_occupancy_and_round_reset() {
        let mut game = game_with_a039_in_hand();
        play_a039(&mut game);
        assert_eq!(game.public.active_player, 1);

        // An actor without the required grain cannot even enumerate Chapel,
        // and a rejected action leaves the complete public state untouched.
        game.public.players[1].supply.grain = 0;
        assert!(!game.available_spaces().contains(&Space::Chapel));
        let before = game.clone();
        assert!(game.apply(chapel()).is_err());
        assert_eq!(game.public, before.public);
        assert_eq!(game.state_hash(), before.state_hash());

        game.public.players[1].supply.grain = 2;
        assert!(game.available_spaces().contains(&Space::Chapel));
        assert!(game.legal_spaces().contains(&Space::Chapel));
        assert!(game.validate_action(&chapel()).is_ok());
        let owner_grain = game.public.players[0].supply.grain;
        let actor_points = game.public.players[1].bonus_points;
        game.apply(chapel()).expect("non-owner Chapel use");
        assert_eq!(game.public.players[1].supply.grain, 1);
        assert_eq!(game.public.players[0].supply.grain, owner_grain + 1);
        assert_eq!(game.public.players[1].bonus_points, actor_points + 3);
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            Some(1)
        );
        assert!(game.public.used.contains(&Space::Chapel));
        assert_eq!(game.public.space_occupants.get(&Space::Chapel), Some(&1));
        game.validate().expect("valid non-owner Chapel placement");

        // The next actor cannot occupy the same card space this round.
        let before = game.clone();
        assert!(game.apply(chapel()).is_err());
        assert_eq!(game.public, before.public);

        game.start_round().expect("next round");
        assert!(!game.public.used.contains(&Space::Chapel));
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            None
        );

        // The owner uses the reset space without paying themselves a toll.
        game.public.players[0].supply.grain = 0;
        let owner_points = game.public.players[0].bonus_points;
        game.apply(chapel()).expect("owner Chapel use");
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].bonus_points, owner_points + 3);
        game.validate().expect("valid owner Chapel placement");
    }

    #[test]
    fn a039_replay_preserves_recorded_toll_and_round_transition() {
        let mut game = game_with_a039_in_hand();
        let mut completed = false;
        for _ in 0..40 {
            let player = game.public.active_player;
            let legal = game.legal_spaces();
            let action = if player == 0 && !played(&game, 0, "A016") {
                // A016 is free and grants one clay on play.
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: "A016".to_owned(),
                    },
                }
            } else if player == 0
                && game.public.players[0].supply.wood < 3
                && legal.contains(&Space::Forest)
            {
                // Forest supplies the three wood required by A039.
                Action {
                    space: Space::Forest,
                    detail: Detail::None,
                }
            } else if player == 0
                && game.public.players[0].supply.clay < 2
                && legal.contains(&Space::ClayPit)
            {
                Action {
                    space: Space::ClayPit,
                    detail: Detail::None,
                }
            } else if player == 0
                && !played(&game, 0, CARD)
                && game.public.players[0].supply.wood >= 3
                && game.public.players[0].supply.clay >= 2
            {
                Action {
                    space: Space::MeetingPlace,
                    detail: Detail::PlayMinor {
                        card_id: CARD.to_owned(),
                    },
                }
            } else if player == 1 && !played(&game, 1, "A112") {
                // A112 legally supplies the first grain for the non-owner toll.
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "A112".to_owned(),
                    },
                }
            } else if player == 1
                && game.public.card_action_spaces.space_for_card(CARD) == Some(Space::Chapel)
                && game.public.players[1].supply.grain > 0
                && legal.contains(&Space::Chapel)
            {
                chapel()
            } else if player == 1
                && game.public.players[1].supply.grain < 2
                && legal.contains(&Space::GrainSeeds)
            {
                Action {
                    space: Space::GrainSeeds,
                    detail: Detail::None,
                }
            } else {
                [Space::DayLaborer, Space::Fishing, Space::ReedBank, Space::VegetableSeeds]
                    .into_iter()
                    .find(|space| legal.contains(space))
                    .map(|space| Action {
                        space,
                        detail: Detail::None,
                    })
                    .expect("a legal detail-free action in the recorded scenario")
            };
            let non_owner_chapel = player == 1 && action.space == Space::Chapel;
            let owner_grain = game.public.players[0].supply.grain;
            let actor_grain = game.public.players[1].supply.grain;
            let actor_points = game.public.players[1].bonus_points;
            game.apply(action).expect("recorded Chapel scenario action");
            assert!(!game.has_pending(), "the scripted scenario has no choices");
            if non_owner_chapel {
                assert_eq!(game.public.players[1].supply.grain, actor_grain - 1);
                assert_eq!(game.public.players[0].supply.grain, owner_grain + 1);
                assert_eq!(game.public.players[1].bonus_points, actor_points + 3);
                completed = true;
                break;
            }
        }
        assert!(completed, "the recorded scenario must use Chapel as a non-owner");
        assert!(played(&game, 0, CARD));
        assert!(played(&game, 1, "A112"));
        assert!(game.public.round >= 2, "the scenario crossed a round boundary");

        let saved = game.save_json().expect("save Chapel game");
        let restored = Game::load_json(&saved).expect("reload Chapel game");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.public, game.public);
        assert_eq!(restored.log.events.len(), game.log.events.len());
    }

    #[test]
    fn a039_owner_can_use_chapel_after_another_players_turn() {
        let mut game = game_with_a039_in_hand();
        play_a039(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 takes an ordinary turn");
        assert_eq!(game.public.active_player, 0);

        game.public.players[0].supply.grain = 0;
        let owner_points = game.public.players[0].bonus_points;
        game.apply(chapel()).expect("owner Chapel use");
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(game.public.players[0].bonus_points, owner_points + 3);
        assert_eq!(
            game.public.card_action_spaces.get(CARD).unwrap().occupied_by,
            Some(0)
        );
        game.validate().expect("valid owner Chapel placement");
    }
}
