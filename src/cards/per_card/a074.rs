// A074 厩の木 (Stable Tree) - per-card definition (Issue #2850, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「あなたの手番に厩1軒以上建設するたびに、その先3ラウンドのスペースに
//     木材1ずつ置く。各ラウンドのはじめにその木材を得る。」
// Whenever you build 1 or more stables during your turn, place 1 wood on each
// of the next 3 round spaces. At the beginning of each of those rounds, take
// that wood.
//
// Cost: 1 wood (ledger `wood:1`, spec play.cost), no prerequisite
// (ledger prerequisite `none`, spec prerequisites []). Points: 0.
//
// Mechanism: the same stable-build-gated future placement as the merged
// A043 堆肥 (Farmyard Manure), which uses the
// `AfterStableBuildPlaceFoodOnRoundSpaces` + `StartRoundCollectOwnRoundSpace`
// pair. A074 differs only in the good (wood), so it rides the new
// `AfterStableBuildPlaceGoodOnRoundSpaces { good, amount, rounds }` variant
// that generalizes A043's Food arm with a good parameter while keeping the
// existing serde variant untouched. The trigger predicate (EventKind::
// WorkerPlaced and the owner's occupied-stable count grew against the
// pre-action snapshot; several stables built by one action are one trigger)
// and the round-start collection are the shared A043 semantics; rounds past
// the 14-round game are discarded (docs/vocab-design/future-round-deliveries
// .md §4.4, Official Revised Rules p.6 / Appendix p.2). The production engine
// passes the pre-action player snapshot to the after-worker dispatch
// (src/engine/card_hooks.rs, `Some(previous.clone())`), so the trigger fires
// on real stable builds through the 増築 (FarmExpansion) action.
// Spec: data/bga-card-specs/A074.json. Test contract:
// data/bga-card-tests/A074.json (A074-normal / A074-not-triggered /
// A074-boundary).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A074 厩の木 (Stable Tree).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A074".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces {
                good: Good::Wood,
                amount: 1,
                rounds: 3,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{dispatch_after_worker_with_previous, dispatch_start_round};
    use crate::cards::{all_per_card_definitions, can_play, CardEffect, CardKind, CardSet};
    use crate::model::{Good, Player, RoundSpacePayload, Space, Tile};
    use std::collections::{BTreeMap, BTreeSet};

    fn a074_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn a074_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "A074");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::AfterStableBuildPlaceGoodOnRoundSpaces {
                    good: Good::Wood,
                    amount: 1,
                    rounds: 3,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
    }

    #[test]
    fn a074_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the band-A pool through all_per_card_definitions().
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "A074"));
    }

    /// Dispatch state for the after-worker harness (mirrors the merged A043
    /// harness in src/card_events/tests.rs). `stable_cells` are marked on the
    /// owner AFTER the `previous` snapshot is taken, so the dispatch sees the
    /// stable count grow against the pre-action snapshot.
    fn after_worker_dispatch(
        set: &CardSet,
        owner: &Player,
        stable_cells: &[usize],
        round: u8,
    ) -> Player {
        let mut players = vec![owner.clone()];
        let previous = players[0].clone();
        for &cell in stable_cells {
            players[0].farm[cell].stable = true;
        }
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let mut well_food = BTreeMap::new();
        dispatch_after_worker_with_previous(
            set,
            0,
            Space::FarmExpansion,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            0,
            &BTreeSet::new(),
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_food,
            Some(previous),
            None,
            None,
            0,
            Vec::new(),
        )
        .expect("after-worker dispatch");
        players.into_iter().next().unwrap()
    }

    /// Runs the round-start automatic collection for a single player.
    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut market = Vec::new();
        let mut well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            set,
            &mut players,
            &mut cards,
            &mut market,
            &mut well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            &[],
        )
        .unwrap();
        *player = players.into_iter().next().unwrap();
    }

    fn owner_with_card() -> Player {
        let mut p = Player::new(0, 0);
        p.played_cards.push("A074".into());
        p
    }

    fn wood_payload() -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1,
        }
    }

    /// `A074-normal`: a round-4 own-turn stable build marks rounds 5, 6 and 7
    /// with 1 wood each, and each marking is collected at the start of its
    /// own round.
    #[test]
    fn a074_normal_one_stable_build_marks_next_three_rounds_and_collects() {
        let set = a074_set();
        let owner = owner_with_card();
        let owner = after_worker_dispatch(&set, &owner, &[1], 4);

        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![5, 6, 7], "the next three rounds are marked");
        for round in [5_u8, 6, 7] {
            let deliveries = owner.round_space_deliveries.get(&round).unwrap();
            assert_eq!(deliveries.len(), 1);
            assert_eq!(deliveries[0].card_id, "A074");
            assert_eq!(deliveries[0].payload, wood_payload());
        }

        // 「各ラウンドのはじめにその木材を得る」: collect at each round start.
        let mut p = owner;
        let before = p.supply.wood;
        collect_round(&set, &mut p, 5);
        assert_eq!(p.supply.wood, before + 1);
        assert!(!p.round_space_deliveries.contains_key(&5));
        collect_round(&set, &mut p, 6);
        assert_eq!(p.supply.wood, before + 2);
        collect_round(&set, &mut p, 7);
        assert_eq!(p.supply.wood, before + 3);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// `A074-not-triggered`: no wood is placed when the owner builds no
    /// stable during their own worker placement, and a stable built on
    /// another player's turn never marks the owner's round spaces.
    #[test]
    fn a074_not_triggered_without_own_stable_build() {
        let set = a074_set();

        // Owner's own turn, but no stable built (stable count unchanged).
        let owner = owner_with_card();
        let owner = after_worker_dispatch(&set, &owner, &[], 4);
        assert!(
            owner.round_space_deliveries.is_empty(),
            "no stable build, no wood placement"
        );

        // A stable built on another player's own turn: the dispatch resolves
        // player 1's after-worker events, whose snapshot does not own A074,
        // so the owner's round spaces stay empty.
        let owner = owner_with_card();
        let other = Player::new(1, 0);
        let mut players = vec![owner, other.clone()];
        let previous = other.clone();
        players[1].farm[1].stable = true;
        let mut cards = crate::cards::CardState::default();
        let mut market = Vec::new();
        let mut well = BTreeMap::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let mut well_food = BTreeMap::new();
        dispatch_after_worker_with_previous(
            &set,
            1,
            Space::FarmExpansion,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            4,
            0,
            &BTreeSet::new(),
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut uses,
            &mut uses_game,
            &limits,
            &mut pending,
            false,
            &mut well_food,
            Some(previous),
            None,
            None,
            0,
            Vec::new(),
        )
        .expect("other-player after-worker dispatch");
        assert!(
            players[0].round_space_deliveries.is_empty(),
            "another player's stable build does not trigger the owner's card"
        );
        assert!(players[1].round_space_deliveries.is_empty());
    }

    /// `A074-boundary`: three stables built by one action are one trigger —
    /// still exactly 1 wood per future round space (3 woods total).
    #[test]
    fn a074_boundary_three_stables_in_one_action_trigger_once() {
        let set = a074_set();
        let owner = owner_with_card();
        let owner = after_worker_dispatch(&set, &owner, &[1, 2, 3], 4);

        for round in [5_u8, 6, 7] {
            let deliveries = owner.round_space_deliveries.get(&round).unwrap();
            assert_eq!(
                deliveries.len(),
                1,
                "one action with 3 stables is one trigger"
            );
            assert_eq!(deliveries[0].payload, wood_payload());
        }
        assert_eq!(owner.round_space_deliveries.len(), 3);
    }

    /// The game has 14 rounds (Official Revised Rules p.6); a stable built in
    /// round 13 still marks round 14, and a stable built in round 14 marks
    /// nothing (rounds past 14 are discarded, never clamped).
    #[test]
    fn a074_late_stable_build_discards_rounds_past_14() {
        let set = a074_set();

        let owner = owner_with_card();
        let owner = after_worker_dispatch(&set, &owner, &[1], 13);
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![14], "only round 14 remains to mark");

        let owner = owner_with_card();
        let owner = after_worker_dispatch(&set, &owner, &[1], 14);
        assert!(
            owner.round_space_deliveries.is_empty(),
            "round 15 does not exist, so nothing is marked"
        );
    }

    /// The printed cost is 1 wood and the card is playable when it is
    /// affordable (and unplayable otherwise).
    #[test]
    fn a074_play_cost_is_one_wood() {
        let set = a074_set();
        let card = set.definition("A074").unwrap();

        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        assert!(can_play(&set, card, &p, 1, 0), "1 wood pays the cost");
        p.supply.wood = 0;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without wood the play is illegal"
        );
    }

    #[test]
    fn a074_a015_build_is_logged_once_in_both_play_orders() {
        check_a015_build("A074", Good::Wood, 7);
        check_a015_build("A043", Good::Food, 8);
    }

    fn check_a015_build(reward: &str, good: Good, wood_before_build: u32) {
        use crate::cards::card_set_for_game;
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let cards = card_set_for_game(2, true);
        let mut hands = vec![vec![reward.to_owned(), "A015".to_owned()], Vec::new()];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut remaining = cards.definitions.iter().filter(|card| {
                card.kind == kind && card.id != reward && card.id != "A015"
            });
            for (seat, hand) in hands.iter_mut().enumerate() {
                let filled = if seat == 0 && kind == CardKind::MinorImprovement {
                    2
                } else {
                    0
                };
                hand.extend(
                    remaining.by_ref().take(7 - filled).map(|card| card.id.clone()),
                );
            }
        }

        for order in [[reward, "A015"], ["A015", reward]] {
            let mut game = Game::with_cards_and_hands_with_start_player(
                Config {
                    seed: 74015,
                    ..Config::default()
                },
                cards.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let work = |game: &mut Game, actor, space, detail| {
                assert_eq!(game.public.active_player, actor);
                assert_eq!(
                    game.apply_with_decisions(Action { space, detail }).unwrap(),
                    Transition::Completed
                );
            };
            for card_id in order {
                work(&mut game, 0, Space::Forest, Detail::None);
                work(&mut game, 1, Space::DayLaborer, Detail::None);
                work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: card_id.to_owned(),
                    },
                );
                work(&mut game, 1, Space::ClayPit, Detail::None);
            }
            assert_eq!(game.public.round, 3);
            let Transition::Paused(decision) = game
                .apply_with_decisions(Action {
                    space: Space::Forest,
                    detail: Detail::None,
                })
                .unwrap()
            else {
                panic!("A015 must offer to build after 3 normal Forest placements");
            };
            let PendingKind::BuildStable {
                source_card,
                valid_sites,
                ..
            } = &decision.kind
            else {
                panic!("expected A015 stable choice");
            };
            assert_eq!(source_card, "A015");
            assert!(!valid_sites.is_empty());
            assert_eq!(game.public.players[0].supply.wood, wood_before_build);
            assert!(game.public.players[0].round_space_deliveries.is_empty());

            let mut declined = game.clone();
            assert_eq!(
                declined
                    .resolve_pending_and_resume(PendingResolution::BuildStable { site_index: None })
                    .unwrap(),
                Transition::Completed
            );
            assert_eq!(declined.public.players[0].occupied_stables(), 0);
            assert!(declined.public.players[0].round_space_deliveries.is_empty());

            assert_eq!(
                game.resolve_pending_and_resume(PendingResolution::BuildStable {
                    site_index: Some(0),
                })
                .unwrap(),
                Transition::Completed
            );
            let actor = &game.public.players[0];
            assert_eq!(actor.occupied_stables(), 1);
            assert_eq!(actor.supply.wood, wood_before_build - 1);
            let schedule = &actor.round_space_deliveries;
            assert_eq!(schedule.keys().copied().collect::<Vec<_>>(), [4, 5, 6]);
            for entries in schedule.values() {
                assert_eq!(entries.len(), 1, "played order: {order:?}");
                assert_eq!(entries[0].card_id, reward);
                assert_eq!(entries[0].payload, RoundSpacePayload::Good { good, amount: 1 });
            }
            assert!(game.public.players[1].round_space_deliveries.is_empty());

            let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
            let replayed = Game::replay_with_setup_and_start_player(
                game.config.clone(),
                cards.clone(),
                Some(hands.clone()),
                Some(0),
                &game.log.events,
            )
            .unwrap();
            assert_eq!(restored.public, game.public);
            assert_eq!(replayed.public, game.public);
            assert_eq!(replayed.integrity_hash(), game.integrity_hash());
        }
    }

    /// Engine production path (B044's proven fixture shape): fixed 7+7 hands
    /// per seat, A074 played from seat 0's hand through the Meeting Place
    /// action (paying the printed 1 wood), then one stable built through the
    /// 増築 (FarmExpansion) action in round 1 marks rounds 2, 3 and 4 with
    /// 1 wood each on the owner.
    #[test]
    fn a074_production_stable_build_marks_round_spaces() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec!["A074".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "A074" {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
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

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("A074 scenario game setup");
        game.public.players[0].supply.wood = 6;

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A074".to_owned(),
            },
        })
        .expect("playing A074 should succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 5, "the printed 1 wood play cost is paid");
        assert!(
            owner.played_cards.iter().any(|id| id == "A074"),
            "A074 stays in the played area"
        );
        assert!(
            owner.round_space_deliveries.is_empty(),
            "the play itself places nothing"
        );

        // Actions alternate: seat 1 takes a neutral day-laborer placement so
        // the turn comes back to the owner for the stable build.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 day laborer should succeed");

        let site = (0..game.public.players[0].farm.len())
            .find(|&i| {
                game.public.players[0].farm[i].tile == Tile::Empty
                    && !game.public.players[0].farm[i].stable
            })
            .expect("an empty stable site exists on a fresh farm");
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![site],
            },
        })
        .expect("building one stable should succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, 3, "the stable costs 2 wood");
        assert!(
            owner.farm[site].stable,
            "the stable stands on the chosen site"
        );
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![2, 3, 4], "a round-1 build marks rounds 2-4");
        for round in [2_u8, 3, 4] {
            let deliveries = owner.round_space_deliveries.get(&round).unwrap();
            assert_eq!(deliveries.len(), 1);
            assert_eq!(deliveries[0].card_id, "A074");
            assert_eq!(deliveries[0].payload, wood_payload());
        }
    }
}
