// B014 鷹の塔 (Hawktower) - per-card definition.
// Implemented as part of the per-card wave 1a (Issue #2793).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundFilter,
    RoundSpaceTargets,
};
use crate::model::{Good, House, RoundSpaceAction, RoundSpacePayload};

/// Returns the CardDefinition for B014 鷹の塔 (Hawktower).
///
/// Printed contract, in own words: a minor improvement costing 2 clay that
/// must be played by round 7 and prints no points. On play it reserves one
/// stone-room marker on round space 12; at the start of round 12 the owner may
/// build that room without paying any material while living in a stone house,
/// and the marker is discarded otherwise. Authority for the wording is the
/// ledger row's original-text field (data/bga-card-base-ledger.csv B014,
/// Consul Dirigens rules sheet); the spec JSON
/// (data/bga-card-specs/B014.json) records the same contract.
///
/// Both halves are existing vocabulary, no new effect variants:
/// - the play window is `CardRequirement::RoundIn` over rounds 1..=7 (the
///   play-time gate `prerequisites_met_in_context` in src/cards/play_cost.rs);
/// - the marker is `RoundSpacePayload::Room` plus `RoundSpaceAction::BuildRoom`
///   with `required_house: Some(House::Stone)`, scheduled by the existing
///   `OnPlayPlaceOnRoundSpaces` handler through
///   `Player::schedule_round_space_grant_action`. The round-start queue
///   (`Game::queue_due_round_space` -> `execute_round_space_delivery`) offers
///   the free build only while the owner's house matches and otherwise
///   consumes the marker silently, which is the printed "discard otherwise"
///   branch. The engine-side contracts for that pair are pinned by
///   `src/engine/future_round_reservation_tests.rs::fixture_b014_stone_room_builds_without_materials_when_condition_holds`
///   and by the per-card tests below. The spec's two `review.unresolved_fields`
///   entries predate this vocabulary pairing; the Rust definition is the
///   execution authority (docs/agents/card-worker.md §1).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B014".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(RoundFilter::range(1, 7)),
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Absolute(vec![12]),
                payloads: vec![RoundSpacePayload::Room],
                action: Some(RoundSpaceAction::BuildRoom {
                    required_house: Some(House::Stone),
                }),
                from_supply: false,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_definition as registered_definition, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution};

    const ID: &str = "B014";

    fn game_with_b014_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "B014 must be registered in the default deal pool"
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

    fn play_b014(game: &mut Game) {
        // The printed 2-clay cost is paid from the owner's supply; the fixture
        // funds it directly because the play path itself is under test.
        game.public.players[0].supply.clay = 2;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing B014 by round 7 with 2 clay must succeed");
    }

    #[test]
    fn b014_definition_matches_the_printed_contract_and_auto_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Clay, 2)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.use_limit, None);
        assert_eq!(
            def.effects,
            vec![
                // Playable in round 7 or before.
                CardEffect::Prerequisite {
                    rule: CardRequirement::RoundIn(RoundFilter::range(1, 7)),
                },
                // Stone-room marker on round space 12; free build while living
                // in a stone house, discarded otherwise.
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Absolute(vec![12]),
                    payloads: vec![RoundSpacePayload::Room],
                    action: Some(RoundSpaceAction::BuildRoom {
                        required_house: Some(House::Stone),
                    }),
                    from_supply: false,
                },
            ]
        );
        // build.rs auto-collection wires the file into verified_band_a_cards
        // and therefore into the default registry and every deal pool.
        assert!(crate::cards::verified_band_a_cards()
            .iter()
            .any(|card| card.id == ID));
        assert_eq!(registered_definition(ID).as_ref(), Some(&def));
    }

    #[test]
    fn b014_play_pays_two_clay_and_reserves_a_stone_room_on_round_space_12() {
        let mut game = game_with_b014_in_hand();
        play_b014(&mut game);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
        assert_eq!(game.public.players[0].supply.clay, 0);
        let entries = game.public.players[0]
            .round_space_deliveries
            .get(&12)
            .expect("playing B014 must reserve the marker on round space 12");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].card_id, ID);
        assert_eq!(entries[0].payload, RoundSpacePayload::Room);
        assert_eq!(
            entries[0].action,
            Some(RoundSpaceAction::BuildRoom {
                required_house: Some(House::Stone),
            })
        );
        // No earlier round consumes the reservation.
        for round in 2..12 {
            assert!(
                game.public.players[0]
                    .round_space_deliveries
                    .get(&round)
                    .is_none(),
                "round {round} must not hold B014's marker"
            );
            game.start_round().unwrap();
        }
        assert!(game.public.players[0]
            .round_space_deliveries
            .contains_key(&12));
    }

    #[test]
    fn b014_marker_is_discarded_at_round_12_without_a_stone_house() {
        let mut game = game_with_b014_in_hand();
        play_b014(&mut game);
        while game.public.round < 12 {
            game.start_round().unwrap();
        }
        // Round 12 start queues the due reservation as the owner's decision.
        let pending = game
            .pending()
            .expect("the round-12 marker must queue a round-space decision");
        assert_eq!(pending.player, 0);
        assert!(
            matches!(&pending.kind, PendingKind::RoundSpace { entries, .. }
                if entries.len() == 1 && entries[0].card_id == ID),
            "unexpected pending kind {:?}",
            pending.kind
        );
        let rooms_before = game.public.players[0].rooms();
        // Living in a wooden house: declining consumes the marker, nothing is
        // built (the printed "otherwise discard" branch).
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: None,
        })
        .unwrap();
        assert_eq!(game.public.players[0].rooms(), rooms_before);
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&12)
            .is_none());
        assert!(game.pending().is_none());
    }

    #[test]
    fn b014_stone_house_builds_the_room_for_free_at_round_12() {
        let mut game = game_with_b014_in_hand();
        play_b014(&mut game);
        // Fixture surgery: the owner lives in a stone house by round 12 (the
        // renovation ladder itself is outside this card's scope).
        game.public.players[0].house = House::Stone;
        while game.public.round < 12 {
            game.start_round().unwrap();
        }
        let pending = game
            .pending()
            .expect("the round-12 marker must queue a round-space decision");
        assert_eq!(pending.player, 0);
        // detail_hints reads the active seat's farm; pin the marker owner.
        game.public.active_player = 0;
        let sites = game.detail_hints(Space::FarmExpansion).room_cells;
        assert!(!sites.is_empty(), "a legal room site must exist");
        let stock = game.public.players[0].supply.clone();
        let rooms_before = game.public.players[0].rooms();
        game.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Build {
                rooms: vec![sites[0]],
                stables: vec![],
            }),
        })
        .unwrap();
        assert_eq!(game.public.players[0].rooms(), rooms_before + 1);
        // The reserved room is free: no material left the owner's supply.
        assert_eq!(game.public.players[0].supply, stock);
        assert!(game.public.players[0]
            .round_space_deliveries
            .get(&12)
            .is_none());
    }
}
