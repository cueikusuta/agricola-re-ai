use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};
use crate::cards::{
    all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
    CardState, PostPlayDestination, RoundSpaceTargets,
};
use std::collections::{BTreeMap, BTreeSet};

const ID: &str = "E126";

fn set() -> CardSet {
    CardSet {
        definitions: vec![card_definition()],
    }
}

fn play_in_round(round: u8) -> Player {
    let set = set();
    let mut player = Player::new(0, 0);
    player.played_cards.push(ID.to_owned());
    let mut players = [player.clone()];
    dispatch_play(
        &set,
        0,
        ID,
        0,
        &mut CardState::default(),
        &mut players,
        &mut Vec::new(),
        &mut BTreeMap::new(),
        round,
        &BTreeSet::new(),
        &mut 64,
        &mut BTreeMap::new(),
        &mut BTreeMap::new(),
        &mut None,
        false,
    )
    .expect("E126 play dispatch");
    player = players[0].clone();
    player
}

fn collect_round(player: &mut Player, round: u8) {
    let set = set();
    let mut players = [player.clone()];
    dispatch_start_round(
        &set,
        &mut players,
        &mut CardState::default(),
        &mut Vec::new(),
        round,
        &BTreeSet::new(),
        &mut BTreeMap::new(),
        &mut 64,
        &mut BTreeMap::new(),
        &mut BTreeMap::new(),
        &mut BTreeMap::new(),
        &mut None,
        &[],
    )
    .expect("E126 round-start dispatch");
    *player = players[0].clone();
}

fn payload(good: Good) -> RoundSpacePayload {
    RoundSpacePayload::Good {
        good,
        amount: 1,
    }
}

fn set() -> CardSet {
    CardSet {
        definitions: vec![card_definition()],
    }
}

fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E126".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundCollectOwnRoundSpace],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{dispatch_play, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
        CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn e126_definition_matches_the_ledger_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(card.effects, vec![CardEffect::StartRoundCollectOwnRoundSpace]);
        let spec: serde_json::Value = serde_json::from_str(
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/data/bga-card-specs/E126.json"
            ))
        )
        .expect("E126 spec");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["post_play"]["destination"],
            "played_area"
        );
        assert_eq!(
            spec["review"]["test_case_ids"],
            vec![
                "E126-normal",
                "E126-not-stone-house"
            ]
        );
    }

    #[test]
    fn e126_is_registered_once_and_playable_in_the_game_set() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(ID).expect("E126 in default game set");
            assert_eq!(card, &card_definition());
            for round in [1, 8, 13, 14] {
                assert!(can_play(&set, card, &Player::new(0, 0), round, 0));
            }
        }
    }

    #[test]
    fn e126_play_schedules_six_future_rounds_without_immediate_goods() {
        let player = play_in_round(1);
        assert_eq!((player.supply.wood, player.supply.clay), (0, 0));
        assert_eq!(player.played_cards, vec![ID]);
        assert_markers(
            &player,
            &[
                (2, Good::Wood),
                (3, Good::Clay),
                (4, Good::Wood),
                (5, Good::Clay),
                (6, Good::Wood),
                (7, Good::Clay),
            ],
        );
        let offset = play_in_round(4);
        assert_markers(
            &offset,
            &[
                (5, Good::Wood),
                (6, Good::Clay),
                (7, Good::Wood),
                (8, Good::Clay),
                (9, Good::Wood),
                (9, Good::Clay),
            ],
        );
    }

    #[test]
    fn e126_collects_only_the_due_resource_once_at_each_round_start() {
        let mut player = play_in_round(1);
        collect_round(&mut player, 1);
        assert_eq!((player.supply.wood, player.supply.clay), (0, 0));
        for (index, round) in (2..=7).enumerate() {
            collect_round(&mut player, round);
            assert!(!player.round_space_deliveries.contains_key(&round));
            assert_eq!(player.supply.wood, index as u32 / 2 + 1);
            assert_eq!(player.supply.clay, (index as u32).div_ceil(2));
            collect_round(&mut player, round);
            assert_eq!(player.supply.wood, index as u32 / 2 + 1);
            assert_eq!(player.supply.clay, (index as u32).div_ceil(2));
        }
        collect_round(&mut player, 8);
        assert_eq!((player.supply.wood, player.supply.clay), (3, 3));
        assert!(player.round_space_deliveries.is_empty());
    }

    #[test]
    fn e126_production_play_and_round_opening_grant_only_to_the_owner() {
        let mut game = fixture_game();
        assert_eq!(game.public.round, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ID.to_owned(),
            },
        })
        .expect("play E126 through Lessons");
        assert!(!game.cards.hands[0].iter().any(|card| card == ID));
        assert!(game.public.players[0].played_cards.iter().any(|card| card == ID));
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].round_space_deliveries.len(), 6);
        assert!(game.public.players[1].round_space_deliveries.is_empty());
        for (index, round) in (2..=8).enumerate() {
            game.start_round().expect("open E126 delivery round");
            assert_eq!(game.public.round, round);
            assert_eq!(
                game.public.players[0].supply.wood,
                (index as u32 / 2 + 1).min(3)
            );
            assert_eq!(
                game.public.players[0].supply.clay,
                (index as u32).div_ceil(2).min(3)
            );
            assert_eq!(game.public.players[1].supply.wood, 0);
            assert_eq!(game.public.players[1].supply.clay, 0);
        }
        assert!(game.public.players[0].round_space_deliveries.is_empty());
    }

    fn fixture_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(ID).is_some());
        let mut hands = vec![vec![ID.to_owned()], Vec::new()];
        for seat in 0..2 {
            for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
                for card in &set.definitions {
                    let already = hands[seat]
                        .iter()
                        .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                        .count();
                    if already == 7 {
                        break;
                    }
                    if card.kind == kind
                        && card.id != ID
                        && !hands.iter().flatten().any(|id| id == &card.id)
                    {
                        hands[seat].push(card.id.clone());
                    }
                }
            }
            assert_eq!(hands[seat].len(), 14, "seat {seat} must have seven of each kind");
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E126 scenario game setup")
    }
}