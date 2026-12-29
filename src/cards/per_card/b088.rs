use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RenovateCost};
use crate::model::Player;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B088".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayRenovate {
            cost: RenovateCost::FreeBuildingResources,
            optional: false,
            target_house: None,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

// The two-room condition gates the effect, never the occupation itself.
// The post-play scan compares houses before offering the optional second step.
pub(crate) fn renovate(player: &mut Player) -> Result<(), String> {
    let cost = RenovateCost::FreeBuildingResources;
    if player.rooms() == 2 && crate::engine::can_renovate_with_cost(player, cost, None) {
        crate::engine::renovate_with_cost(player, cost, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{verified_band_a_cards, verified_basic_card_set};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, House, Space, Tile};
    use crate::pending::{PendingResolution, Transition};

    const ID: &str = "B088";

    fn game() -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        let defn = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == ID)
            .unwrap_or_else(|| panic!("{ID} must be registered through the per-card chain"));
        set.definitions.push(defn);

        let mut hand0: Vec<String> = vec![ID.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != ID {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("B088 scenario game setup")
    }

    fn play(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: ID.into() },
        })
        .unwrap()
    }

    #[test]
    fn b088_free_renovation_survives_unavailable_fencing() {
        for (house, expected) in [(House::Wood, House::Clay), (House::Clay, House::Stone)] {
            let mut game = game();
            game.public.players[0].house = house;
            assert_eq!(play(&mut game), Transition::Completed);
            assert_eq!(game.public.players[0].house, expected);
            assert!(!game.has_pending());
        }
    }

    #[test]
    fn b088_no_fences_without_renovation() {
        for case in 0..3 {
            let mut game = game();
            let owner = &mut game.public.players[0];
            owner.supply.wood = 6;
            match case {
                0 => owner.house = House::Stone,
                1 => owner.farm[14].tile = Tile::Room,
                _ => owner.renovation_forbidden = true,
            }
            let house = owner.house;
            assert_eq!(play(&mut game), Transition::Completed);
            assert_eq!(game.public.players[0].house, house);
            assert_eq!(game.public.players[0].supply.wood, 6);
            assert!(!game.has_pending());
        }
    }

    #[test]
    fn b088_resume_paid_multi_cell_or_decline_once() {
        let mut game = game();
        let config = game.config.clone();
        let cards = game.card_set.as_ref().clone();
        let hands = game.cards.hands.clone();
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::GrainSeeds,
            Space::Fishing,
            Space::Forest,
            Space::ReedBank,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert!(matches!(play(&mut game), Transition::Paused(_)));
        let saved = serde_json::to_string(&game).unwrap();
        for build in [false, true] {
            let mut resumed: Game = serde_json::from_str(&saved).unwrap();
            let detail = build.then(|| Detail::Fence {
                pastures: vec![vec![13, 14]],
            });
            assert_eq!(
                resumed
                    .resolve_pending_and_resume(PendingResolution::GrantedAction { detail })
                    .unwrap(),
                Transition::Completed
            );
            let owner = &resumed.public.players[0];
            assert_eq!(owner.house, House::Clay);
            assert_eq!(owner.supply.wood, if build { 0 } else { 6 });
            assert_eq!(owner.fences.len(), if build { 6 } else { 0 });
            assert!(!resumed.has_pending());
            assert_eq!(resumed.public.active_player, 1);
            let replay = Game::replay_with_setup_and_start_player(
                config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &resumed.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, resumed.public);
        }
    }
}
