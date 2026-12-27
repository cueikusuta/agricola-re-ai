// D048 市民のはりぼて (Civic Facade), Issue #3070.
// Included by build.rs; use ordinary comments rather than inner doc comments.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// A clay-cost minor, worth no printed points, requiring at least three rooms.
/// Before each round, the owner gains one food only when their unplayed
/// occupations strictly outnumber their unplayed minor improvements.
///
/// Authority for this task: data/bga-card-base-ledger.csv, row D048, columns
/// card_text, cost, prerequisite. The interpretation of the two HAND counts
/// is also recorded in docs/rule-decisions.md and data/bga-card-specs/D048.json.
/// The spec's vocabulary blockers are historical; it is not edited here.
///
/// Like B029/D056, this definition uses native card-specific operations, not
/// an unconditional gain or an incorrect ExactRoomCount(3) approximation:
/// - d_round_and_cooking_ops::civic_facade_can_play is called from the shared
///   prerequisite gate (including actual payment, hints and legal actions).
/// - d_round_and_cooking_ops::resolve_civic_facade_round_start is called once
///   by the common round-start dispatcher, before other round-start effects
///   can change hands. Only food is exposed publicly, never private kind counts.
///
/// Source limitations: the ledger cites the third-party BGA wiki
/// https://agricola.cloudfree.jp/?p=2873; the spec records a comparison with
/// Unofficial Compendium v4.1. Neither is an independently checked official
/// printing. Secondary cross-check for the minimum-room reading:
/// https://github.com/titanxxh/open-agricola/blob/e0e69a318928c86728cabd58f22f9863de4d523d/shared/cards/D/D048_CivicFacade.ts
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D048".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        // Both the prerequisite and the conditional gain use the native hooks
        // documented above. No unconditional vocabulary effect is substituted.
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, CardDefinition, CardEffect,
        CardKind, CardSet, CardState, PostPlayDestination,
    };
    use crate::d_round_and_cooking_ops::resolve_civic_facade_round_start;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Player, Space, Tile};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "D048";

    fn filler(id: &str, kind: CardKind) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn set() -> CardSet {
        CardSet {
            definitions: vec![
                card_definition(),
                filler("O1", CardKind::Occupation),
                filler("O2", CardKind::Occupation),
                filler("O3", CardKind::Occupation),
                filler("M1", CardKind::MinorImprovement),
                filler("M2", CardKind::MinorImprovement),
                filler("PLAYED_OCC", CardKind::Occupation),
                filler("PLAYED_MINOR", CardKind::MinorImprovement),
            ],
        }
    }

    fn hand(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    fn owner(rooms: usize) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        let mut empty = player
            .farm
            .iter_mut()
            .filter(|cell| matches!(cell.tile, Tile::Empty));
        for _ in 2..rooms {
            empty.next().unwrap().tile = Tile::Room;
        }
        player
    }

    #[test]
    fn d048_definition_and_registration_match_the_ledger() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(definition.use_limit.is_none());
        assert!(definition.effects.is_empty(), "native hooks own both rules");
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        for players in 2..=4 {
            assert_eq!(
                card_set_for_game(players, true).definition(CARD),
                Some(&definition),
                "D048 must reach the ordinary {players}-player pool"
            );
        }
        let spec: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/data/bga-card-specs/D048.json"
        )))
        .unwrap();
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["cost"][0]["good"], "clay");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["post_play"]["destination"], "played_area");
    }

    #[test]
    fn d048_requires_three_or_more_rooms_and_pays_one_clay() {
        let set = set();
        for house in [House::Wood, House::Clay, House::Stone] {
            for rooms in 2..=5 {
                for clay in 0..=1 {
                    let mut player = owner(rooms);
                    player.played_cards.clear();
                    player.house = house;
                    player.supply.clay = clay;
                    let expected = rooms >= 3 && clay == 1;
                    assert_eq!(can_play(&set, &card_definition(), &player, 3, 0), expected);
                    let before = player.clone();
                    let mut cards = hand(&[CARD]);
                    let result = play(
                        &set,
                        &mut cards,
                        &mut player,
                        CARD,
                        CardKind::MinorImprovement,
                        3,
                        0,
                    );
                    assert_eq!(result.is_ok(), expected);
                    if expected {
                        assert!(cards.is_empty());
                        assert_eq!(player.played_cards, hand(&[CARD]));
                        assert_eq!(player.supply.clay, 0);
                        assert_eq!(player.supply.food, 0, "no on-play income");
                        assert_eq!(player.card_points, 0);
                    } else {
                        assert_eq!(cards, hand(&[CARD]));
                        assert_eq!(player, before, "failed plays are atomic");
                    }
                }
            }
        }
    }

    #[test]
    fn d048_compares_only_unplayed_cards_strictly_and_rechecks_each_round() {
        let set = set();
        let cases: &[(&[&str], u32)] = &[
            (&[], 0),
            (&["O1"], 1),
            (&["M1"], 0),
            (&["O1", "M1"], 0),
            (&["O1", "M1", "M2"], 0),
            (&["O1", "O2", "M1"], 1),
            (&["O1", "O2", "O3", "M1", "M2"], 1),
        ];
        for &(ids, expected) in cases {
            let mut player = owner(3);
            // Played cards do not belong to either hand count.
            player
                .played_cards
                .extend(hand(&["PLAYED_OCC", "PLAYED_MINOR"]));
            let cards = hand(ids);
            let before = player.clone();
            assert_eq!(
                resolve_civic_facade_round_start(&set, &mut player, &cards).unwrap(),
                expected
            );
            let mut expected_player = before;
            expected_player.supply.food += expected;
            assert_eq!(player, expected_player);
            assert_eq!(cards, hand(ids), "the hand is read-only");
        }
        let mut player = owner(3);
        let mut cards = hand(&["O1", "O2", "M1"]);
        resolve_civic_facade_round_start(&set, &mut player, &cards).unwrap();
        cards.remove(0); // playing an occupation makes the counts equal
        resolve_civic_facade_round_start(&set, &mut player, &cards).unwrap();
        assert_eq!(player.supply.food, 1);
        cards.pop(); // playing the minor makes occupations more numerous again
        resolve_civic_facade_round_start(&set, &mut player, &cards).unwrap();
        assert_eq!(player.supply.food, 2);
    }

    #[test]
    fn d048_requires_played_ownership_and_a_definition_and_checks_overflow() {
        let mut player = owner(3);
        player.played_cards.clear();
        assert_eq!(
            resolve_civic_facade_round_start(&set(), &mut player, &hand(&["O1"])).unwrap(),
            0
        );
        player.played_cards.push(CARD.to_owned());
        let mut absent = set();
        absent.definitions.retain(|card| card.id != CARD);
        assert_eq!(
            resolve_civic_facade_round_start(&absent, &mut player, &hand(&["O1"])).unwrap(),
            0
        );
        player.supply.food = u32::MAX;
        let before = player.clone();
        assert!(resolve_civic_facade_round_start(&set(), &mut player, &hand(&["O1"])).is_err());
        assert_eq!(player, before);
        // A false condition does not attempt to increment a full counter.
        assert_eq!(
            resolve_civic_facade_round_start(&set(), &mut player, &hand(&["O1", "M1"])).unwrap(),
            0
        );
    }

    #[test]
    fn d048_dispatch_is_owner_local_at_two_three_and_four_players() {
        for count in 2..=4 {
            for owner_seat in 0..count {
                let mut players: Vec<_> = (0..count).map(|seat| Player::new(seat, 0)).collect();
                players[owner_seat].played_cards.push(CARD.to_owned());
                let mut cards = CardState {
                    hands: vec![hand(&["O1", "O2", "M1"]); count],
                    ..CardState::default()
                };
                // A different seat has no occupations: it must not affect the owner.
                cards.hands[(owner_seat + 1) % count] = hand(&["M2"]);
                let hands_before = cards.hands.clone();
                let mut budget = 64;
                let mut pending = None;
                crate::card_events::dispatch_start_round(
                    &set(),
                    &mut players,
                    &mut cards,
                    &mut vec![],
                    &mut BTreeMap::new(),
                    2,
                    &BTreeSet::new(),
                    &mut BTreeMap::new(),
                    &mut budget,
                    &mut BTreeMap::new(),
                    &mut BTreeMap::new(),
                    &BTreeMap::new(),
                    &mut pending,
                    &[],
                )
                .unwrap();
                for (seat, player) in players.iter().enumerate() {
                    assert_eq!(player.supply.food, u32::from(seat == owner_seat));
                }
                assert_eq!(cards.hands, hands_before);
                assert!(pending.is_none());
            }
        }
    }

    fn deal(set: &CardSet) -> Vec<Vec<String>> {
        let mut hands = vec![hand(&[CARD]), vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.id != CARD && card.kind == kind);
            for (seat, cards) in hands.iter_mut().enumerate() {
                let count = if seat == 0 && kind == CardKind::MinorImprovement {
                    6
                } else {
                    7
                };
                cards.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        hands
    }

    fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    }

    #[test]
    fn d048_legal_build_play_round_income_save_and_replay() {
        for additional_action_space_enabled in [false, true] {
            let set = card_set_for_game(2, true);
            let hands = deal(&set);
            let config = Config {
                players: 2,
                seed: 3070,
                additional_action_space_enabled,
            };
            let mut game = Game::with_cards_and_hands_with_start_player(
                config.clone(),
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            // Rounds 1-2: acquire wood 6 and reed 2 by legal placements.
            for round in 1..=2 {
                work(&mut game, 0, Space::Forest, Detail::None);
                work(&mut game, 1, Space::DayLaborer, Detail::None);
                work(&mut game, 0, Space::ReedBank, Detail::None);
                let space = if round == 1 {
                    Space::ClayPit
                } else {
                    Space::Fishing
                };
                work(&mut game, 1, space, Detail::None);
                assert_eq!(game.public.players[0].supply.food, 2, "unplayed: no income");
            }
            // R3: build the third room, then acquire the printed clay cost.
            work(
                &mut game,
                0,
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            );
            work(&mut game, 1, Space::DayLaborer, Detail::None);
            work(&mut game, 0, Space::ClayPit, Detail::None);
            work(&mut game, 1, Space::GrainSeeds, Detail::None);
            assert_eq!(game.public.round, 4);
            assert_eq!(game.public.players[0].rooms(), 3);
            let clay_before = game.public.players[0].supply.clay;
            work(
                &mut game,
                0,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: CARD.to_owned(),
                },
            );
            assert_eq!(game.public.players[0].supply.clay, clay_before - 1);
            assert_eq!(game.public.players[0].supply.food, 2, "no immediate gain");
            assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
            assert!(game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD));
            work(&mut game, 1, Space::DayLaborer, Detail::None);
            work(&mut game, 0, Space::Fishing, Detail::None);
            assert_eq!(game.public.players[0].supply.food, 4);
            work(&mut game, 1, Space::Forest, Detail::None);
            assert_eq!(game.public.round, 5);
            assert_eq!(
                game.public.players[0].supply.food, 1,
                "4 - feeding 4 + D048 1"
            );
            // Repeat at the next boundary: one food, not an on-play latch.
            for (seat, space) in [
                (0, Space::DayLaborer),
                (1, Space::Forest),
                (0, Space::ReedBank),
                (1, Space::ClayPit),
            ] {
                work(&mut game, seat, space, Detail::None);
            }
            assert_eq!(game.public.round, 6);
            assert_eq!(game.public.players[0].supply.food, 4);

            let observation = game.observation(1).unwrap();
            assert_eq!(observation.hand, game.cards.hands[1]);
            assert_eq!(observation.hand_counts, vec![13, 14]);
            // Reassign only hidden identities, preserving public totals: the
            // opponent's entire observation must remain identical.
            let mut hidden_swap = game.clone();
            let replacement = hidden_swap
                .cards
                .undealt
                .iter()
                .position(|id| set.definition(id).unwrap().kind == CardKind::Occupation)
                .unwrap();
            let cards = &mut hidden_swap.cards;
            std::mem::swap(&mut cards.hands[0][0], &mut cards.undealt[replacement]);
            assert_ne!(hidden_swap.cards.hands[0], game.cards.hands[0]);
            assert_eq!(hidden_swap.observation(1).unwrap(), observation);

            let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
            assert_eq!(loaded.public, game.public);
            assert_eq!(loaded.cards, game.cards);
            assert_eq!(loaded.state_hash(), game.state_hash());
            let replay = Game::replay_with_setup_and_start_player(
                config,
                set,
                Some(hands),
                Some(0),
                &game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, game.public);
            assert_eq!(replay.cards, game.cards);
            assert_eq!(replay.state_hash(), game.state_hash());
        }
    }

    #[test]
    fn d048_does_not_change_another_cards_prerequisite() {
        let mut other = filler("OTHER", CardKind::MinorImprovement);
        other.effects.push(CardEffect::StartRoundGain {
            good: Good::Food,
            amount: 1,
            house: None,
            rooms: None,
        });
        assert!(can_play(&set(), &other, &Player::new(0, 0), 1, 0));
    }
}
