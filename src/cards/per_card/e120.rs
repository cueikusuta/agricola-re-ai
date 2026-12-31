// E120 くず回収者 (Scrap Collector) - per-card definition (Issue #3371).
// The card places general-supply goods on future round spaces, never on the
// play round; the official appendix also discards offsets beyond round 14.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// E120: place wood and clay alternately on the next six round spaces, then
/// collect each card-owned delivery at the start of its round.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E120".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::NextN(6),
                // The existing positional mapping keeps overflow slots in place:
                // a late play drops only the missing rounds, never shifts goods.
                payloads: vec![
                    RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    },
                ],
                action: None,
                from_supply: false,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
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

    const ID: &str = "E120";
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E120.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E120.json"
    ));

    fn payload(good: Good) -> RoundSpacePayload {
        RoundSpacePayload::Good { good, amount: 1 }
    }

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
            &BTreeMap::new(),
            &mut None,
            false,
        )
        .expect("E120 play dispatch");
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
            &mut BTreeMap::new(),
            round,
            &BTreeSet::new(),
            &mut BTreeMap::new(),
            &mut 64,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut None,
            &[],
        )
        .expect("E120 round-start dispatch");
        *player = players[0].clone();
    }

    fn assert_markers(player: &Player, expected: &[(u8, Good)]) {
        let actual: Vec<_> = player
            .round_space_deliveries
            .iter()
            .map(|(&round, entries)| {
                assert_eq!(entries.len(), 1);
                assert_eq!(entries[0].card_id, ID);
                assert_eq!(entries[0].action, None);
                (round, entries[0].payload)
            })
            .collect();
        let expected: Vec<_> = expected
            .iter()
            .map(|&(round, good)| (round, payload(good)))
            .collect();
        assert_eq!(actual, expected);
    }

    fn fixture_game() -> Game {
        fixture_game_with_required(&[ID])
    }

    fn fixture_game_with_required(required: &[&str]) -> Game {
        let set = card_set_for_game(2, true);
        assert!(required.iter().all(|id| set.definition(*id).is_some()));
        let mut hands = vec![
            required.iter().map(|id| (*id).to_owned()).collect(),
            Vec::new(),
        ];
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
        .expect("E120 scenario game setup")
    }

    #[test]
    fn e120_definition_matches_the_ledger_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::NextN(6),
                    payloads: vec![
                        payload(Good::Wood),
                        payload(Good::Clay),
                        payload(Good::Wood),
                        payload(Good::Clay),
                        payload(Good::Wood),
                        payload(Good::Clay),
                    ],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
        let row = LEDGER
            .lines()
            .find(|line| line.starts_with("E120,E,"))
            .expect("E120 ledger row");
        let columns: Vec<_> = row.split(',').collect();
        assert_eq!(columns[6], "none");
        assert_eq!(columns[8], "none");
        assert_eq!(columns[9], "0");
        assert_eq!(columns[26], "bga_checked");
        assert_eq!(columns[27], "tested");
        assert!(!columns[32].is_empty());

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E120 spec");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let schedule = &spec["effects"][0]["steps"][0]["params"]["schedule"];
        assert_eq!(schedule["n"], 6);
        assert_eq!(schedule["overflow"], "discard");
        assert_eq!(
            schedule["sequence"],
            serde_json::json!([
                {"good": "wood", "amount": 1},
                {"good": "clay", "amount": 1}
            ])
        );
        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E120 contract");
        let case_ids: Vec<_> = contract["cases"]
            .as_array()
            .expect("E120 cases")
            .iter()
            .map(|case| case["id"].clone())
            .collect();
        assert_eq!(
            case_ids.as_slice(),
            spec["review"]["test_case_ids"]
                .as_array()
                .expect("E120 spec case IDs")
                .as_slice()
        );
        assert_eq!(case_ids.len(), 5);
    }

    #[test]
    fn e120_is_registered_once_and_playable_in_the_game_set() {
        assert_eq!(
            all_per_card_definitions().iter().filter(|card| card.id == ID).count(),
            1
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(ID).expect("E120 in default game set");
            assert_eq!(card, &card_definition());
            for round in [1, 8, 13, 14] {
                assert!(can_play(&set, card, &Player::new(0, 0), round, 0));
            }
        }
    }

    #[test]
    fn e120_play_schedules_six_future_rounds_without_immediate_goods() {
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
                (10, Good::Clay),
            ],
        );
    }

    #[test]
    fn e120_collects_only_the_due_resource_once_at_each_round_start() {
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
    fn e120_late_play_discards_overflow_without_shifting_or_clamping() {
        for (round, expected) in [
            (
                8,
                vec![
                    (9, Good::Wood),
                    (10, Good::Clay),
                    (11, Good::Wood),
                    (12, Good::Clay),
                    (13, Good::Wood),
                    (14, Good::Clay),
                ],
            ),
            (
                9,
                vec![
                    (10, Good::Wood),
                    (11, Good::Clay),
                    (12, Good::Wood),
                    (13, Good::Clay),
                    (14, Good::Wood),
                ],
            ),
            (11, vec![(12, Good::Wood), (13, Good::Clay), (14, Good::Wood)]),
            (12, vec![(13, Good::Wood), (14, Good::Clay)]),
            (13, vec![(14, Good::Wood)]),
            (14, vec![]),
        ] {
            let mut player = play_in_round(round);
            assert_markers(&player, &expected);
            assert_eq!((player.supply.wood, player.supply.clay), (0, 0));
            let mut wood = 0;
            let mut clay = 0;
            for &(target, good) in &expected {
                collect_round(&mut player, target);
                if good == Good::Wood {
                    wood += 1;
                } else {
                    clay += 1;
                }
            }
            assert_eq!(player.supply.wood, wood);
            assert_eq!(player.supply.clay, clay);
            assert!(player.round_space_deliveries.is_empty());
        }
    }

    #[test]
    fn e120_production_play_and_round_opening_grant_only_to_the_owner() {
        let mut game = fixture_game();
        assert_eq!(game.public.round, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: ID.to_owned() },
        })
        .expect("play E120 through Lessons");
        assert!(!game.cards.hands[0].iter().any(|card| card == ID));
        assert!(game.public.players[0].played_cards.iter().any(|card| card == ID));
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_eq!(game.public.players[0].round_space_deliveries.len(), 6);
        assert!(game.public.players[1].round_space_deliveries.is_empty());
        for (index, round) in (2..=8).enumerate() {
            game.start_round().expect("open E120 delivery round");
            assert_eq!(game.public.round, round);
            assert_eq!(game.public.players[0].supply.wood, (index as u32 / 2 + 1).min(3));
            assert_eq!(game.public.players[0].supply.clay, (index as u32).div_ceil(2).min(3));
            assert_eq!(game.public.players[1].supply.wood, 0);
            assert_eq!(game.public.players[1].supply.clay, 0);
        }
        assert!(game.public.players[0].round_space_deliveries.is_empty());
    }

    #[test]
    fn e120_and_e119_overlapping_round_nine_collect_each_own_delivery_once() {
        let mut game = fixture_game_with_required(&[ID, "E119"]);

        // E119 is played in round 1 and reserves 4 wood + 4 clay on round 9.
        // Both cards then use the ordinary Lessons action; no fixture supply
        // or delivery is injected into the game.
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E119".to_owned(),
            },
        })
        .expect("play E119 through Lessons");
        let e119_entries = game.public.players[0].round_space_deliveries[&9].clone();
        assert_eq!(e119_entries.len(), 2);
        assert!(e119_entries.iter().all(|entry| entry.card_id == "E119"));
        assert!(e119_entries.iter().any(|entry| {
            entry.payload == RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 4,
            }
        }));
        assert!(e119_entries.iter().any(|entry| {
            entry.payload == RoundSpacePayload::Good {
                good: Good::Clay,
                amount: 4,
            }
        }));

        game.start_round().expect("open round 2");
        game.start_round().expect("open round 3");
        assert_eq!(game.public.round, 3);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: ID.to_owned() },
        })
        .expect("play E120 as the second occupation in round 3");

        // E120 played in round 3 reserves wood/clay on rounds 4..9.  Rounds
        // 4..8 collect only E120's own markers (3 wood and 2 clay in total).
        for (index, round) in (4..=8).enumerate() {
            game.start_round().expect("open E120 delivery round");
            assert_eq!(game.public.round, round);
            assert_eq!(game.public.players[0].supply.wood, [1, 1, 2, 2, 3][index]);
            assert_eq!(game.public.players[0].supply.clay, [0, 1, 1, 2, 2][index]);
        }
        assert_eq!(
            (game.public.players[0].supply.wood, game.public.players[0].supply.clay),
            (3, 2)
        );

        // Round 9 has E119's 4 wood + 4 clay and E120's final 1 clay on the
        // same round space.  Each card's own collector must take only its
        // entries; the fallback must not collect either bundle a second time.
        game.start_round().expect("open overlapping round 9");
        assert_eq!(game.public.round, 9);
        assert_eq!(
            (game.public.players[0].supply.wood, game.public.players[0].supply.clay),
            (7, 7),
            "round 9 gains E119 4 wood + 4 clay and E120 1 clay exactly once"
        );
        assert!(!game.public.players[0].round_space_deliveries.contains_key(&9));
        assert!(game.public.players[1].round_space_deliveries.is_empty());
        assert_eq!(
            (game.public.players[1].supply.wood, game.public.players[1].supply.clay),
            (0, 0)
        );
    }
}
