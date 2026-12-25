// E119 土地相続人 (Land Heir) - per-card definition (Issue #3511).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E119 `card_text`, the
// authoritative transcription the Issue names): if this card was played in
// round 4 or earlier, place 4 wood and 4 clay on the round-9 space; at the
// start of round 9, gain those resources. Played in round 5 or later, the
// card has no placement (it is still playable for its 0 printed points).
//
// Identity (ledger row + data/bga-card-specs/E119.json): occupation, no
// play cost, no prerequisite, 0 printed points, `post_play = played_area`.
//
// Vocabulary: the E104 スパイス商人 shape. `RoundSpaceTargets::AbsoluteIfPlayedBy`
// resolves to the single future round 9 only when the play round is at most
// 4 (any later play resolves to no target rounds), and
// `StartRoundCollectOwnRoundSpace` collects this card's own round-9
// deliveries at that round's start. The printed bundle (wood 4 AND clay 4
// on the SAME round) is carried by two single-payload placement effects
// rather than one two-payload effect: the shared placement handler maps a
// multi-entry payload list positionally onto the target rounds, so one
// target round with two payloads would drop the clay. Each effect here
// schedules its own delivery entry on round 9, and the round-start
// collector grants every delivery owned by this card, so both resources
// arrive together at the start of round 9 and never earlier. This mirrors
// the bundle reading recorded for this card in
// docs/vocab-design/future-round-deliveries.md (F4) and the schedule
// computed by `future_round_goods_ops::apply_e119_land_heir_on_play`.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains
// (E119 matches no C-deck prefix and none of that chain's documented
// exact-id exclusions), so the definition reaches the default registry and
// every deal pool exactly once. E119 was never listed in a band file, and
// this change adds none (band files are outside this Issue's scope).
//
// Spec: data/bga-card-specs/E119.json is left untouched. Its
// `review.status` stays `needs_resolution` because the recorded unresolved
// fields are gaps in the spec JSON's formal vocabulary (the custom
// `round_is` predicate and the fixed_remaining amounts/bundle shape), not
// in the rule semantics implemented here with existing Rust vocabulary;
// flipping the pair of status records is owned by the ledger batch step
// that edits the base ledger CSV (the E030/E073 precedent), which this
// Issue places out of scope. Contract: data/bga-card-tests/E119.json
// (all three cases are covered below).
//
// Sources: the ledger `card_text` transcription; data/bga-card-specs/
// E119.json `bga.references` - third-party BGA wiki
// (https://agricola.cloudfree.jp/?p=2634, checked 2026-11-24) and its
// English list page; docs/vocab-design/future-round-deliveries.md for the
// bundle reading. No official Lookout erratum specific to this card was
// found, and no conflicting ruling was found in the 2026-12-25 web search
// recorded in the PR description.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// E119: played in round 4 or earlier, place 4 wood and 4 clay on the
/// round-9 space and gain both at the start of round 9. Played later, no
/// placement.
pub fn card_definition() -> CardDefinition {
    // One target for both placement effects: round 9, only when the play
    // round is at most 4 (the E104 shape).
    let targets = || RoundSpaceTargets::AbsoluteIfPlayedBy {
        max_play_round: 4,
        rounds: vec![9],
    };
    CardDefinition {
        use_limit: None,
        id: "E119".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: targets(),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 4,
                }],
                action: None,
                from_supply: false,
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: targets(),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Clay,
                    amount: 4,
                }],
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
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards, CardEffect,
        CardKind, CardSet, CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};
    use crate::registry::build_default_registry;
    use std::collections::{BTreeMap, BTreeSet};

    const ID: &str = "E119";
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E119.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E119.json"
    ));

    fn place(good: Good) -> CardEffect {
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::AbsoluteIfPlayedBy {
                max_play_round: 4,
                rounds: vec![9],
            },
            payloads: vec![RoundSpacePayload::Good { good, amount: 4 }],
            action: None,
            from_supply: false,
        }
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
            &mut BTreeMap::new(),
            &mut None,
            false,
        )
        .expect("E119 play dispatch");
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
            &mut BTreeMap::new(),
            &mut None,
            &[],
        )
        .expect("E119 round-start dispatch");
        *player = players[0].clone();
    }

    /// The round-9 schedule after an early play: exactly the two printed
    /// deliveries, both owned by E119, neither carrying a granted action.
    fn assert_round_9_bundle(player: &Player) {
        let rounds: Vec<u8> = player.round_space_deliveries.keys().copied().collect();
        assert_eq!(rounds, vec![9]);
        let entries = &player.round_space_deliveries[&9];
        assert_eq!(entries.len(), 2);
        for entry in entries {
            assert_eq!(entry.card_id, ID);
            assert_eq!(entry.action, None);
        }
        assert_eq!(
            entries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 4
            }
        );
        assert_eq!(
            entries[1].payload,
            RoundSpacePayload::Good {
                good: Good::Clay,
                amount: 4
            }
        );
    }

    #[test]
    fn e119_definition_matches_the_ledger_spec_and_contract() {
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
                place(Good::Wood),
                place(Good::Clay),
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );

        let row = LEDGER
            .lines()
            .find(|line| line.starts_with("E119,E,"))
            .expect("E119 ledger row");
        let columns: Vec<_> = row.split(',').collect();
        assert_eq!(columns[3], "土地相続人");
        assert_eq!(columns[4], "Land Heir");
        assert_eq!(columns[6], "none");
        assert_eq!(columns[8], "none");
        assert_eq!(columns[9], "0");
        assert!(!columns[32].is_empty());

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E119 spec");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "土地相続人");
        assert_eq!(spec["identity"]["name_en"], "Land Heir");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let on_play = &spec["effects"][0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["conditions"][0]["predicate"], "current_round_lte");
        assert_eq!(on_play["conditions"][0]["params"]["n"], 4);
        assert_eq!(
            on_play["steps"][0]["params"]["amounts"],
            serde_json::json!([
                {"good": "wood", "amount": 4},
                {"good": "clay", "amount": 4}
            ])
        );
        let schedule = &on_play["steps"][0]["params"]["schedule"];
        assert_eq!(schedule["mode"], "fixed_remaining");
        assert_eq!(schedule["rounds"], serde_json::json!([9]));
        assert_eq!(schedule["overflow"], "discard");
        // The spec pair stays fail-closed for now: the unresolved fields
        // record the spec JSON's formal vocabulary gaps (the custom
        // `round_is` predicate and the fixed_remaining bundle shape), not
        // the semantics above, and promoting the records is owned by the
        // ledger batch step (the E030/E073 precedent). Flipping it would
        // also update these assertions.
        assert_eq!(spec["review"]["status"], "needs_resolution");
        let joined = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("E119 unresolved fields")
            .iter()
            .map(|value| value.as_str().expect("unresolved field text"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("round_is"), "{joined}");
        assert!(joined.contains("fixed_remaining"), "{joined}");
        let status = spec["review"]["implementation_status"]
            .as_str()
            .expect("E119 implementation_status");
        assert!(
            ["not_started", "in_progress", "implemented", "tested"].contains(&status),
            "unexpected E119 implementation_status {status}"
        );

        let contract: serde_json::Value = serde_json::from_str(CONTRACT).expect("E119 contract");
        let case_ids: Vec<_> = contract["cases"]
            .as_array()
            .expect("E119 cases")
            .iter()
            .map(|case| case["id"].clone())
            .collect();
        assert_eq!(
            case_ids.as_slice(),
            spec["review"]["test_case_ids"]
                .as_array()
                .expect("E119 spec case IDs")
                .as_slice()
        );
        assert_eq!(case_ids.len(), 3);
    }

    #[test]
    fn e119_is_registered_once_and_playable_in_the_game_set() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "E119 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set.definition(ID).expect("E119 in default game set");
            assert_eq!(card, &card_definition());
            // No cost and no prerequisite: playable in every round,
            // including round 5+ where it simply places nothing.
            for round in [1, 4, 5, 9, 14] {
                assert!(can_play(&set, card, &Player::new(0, 0), round, 0));
            }
        }

        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("E119 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    /// `E119-play-round-4-get-resources` (placement half): played in round
    /// 4 or earlier, 4 wood and 4 clay are scheduled on the round-9 space
    /// and nothing is gained immediately.
    #[test]
    fn e119_play_by_round_4_places_the_bundle_on_round_9() {
        for round in 1..=4 {
            let player = play_in_round(round);
            assert_eq!(player.played_cards, vec![ID]);
            assert_eq!((player.supply.wood, player.supply.clay), (0, 0));
            assert_round_9_bundle(&player);
        }
    }

    /// `E119-play-round-5-no-resources`: played in round 5 or later, the
    /// card is still played (into the played area) but nothing is placed.
    #[test]
    fn e119_play_after_round_4_places_nothing() {
        for round in [5, 9, 14] {
            let player = play_in_round(round);
            assert_eq!(player.played_cards, vec![ID]);
            assert_eq!((player.supply.wood, player.supply.clay), (0, 0));
            assert!(player.round_space_deliveries.is_empty());
        }
    }

    /// `E119-round-9-collection`: at the start of round 9 the owner gains
    /// the placed 4 wood and 4 clay, exactly once; earlier round starts
    /// leave the schedule untouched.
    #[test]
    fn e119_collects_both_goods_once_at_round_9_start() {
        let mut player = play_in_round(4);
        for round in 1..=8 {
            collect_round(&mut player, round);
            assert_eq!((player.supply.wood, player.supply.clay), (0, 0));
            assert_round_9_bundle(&player);
        }
        collect_round(&mut player, 9);
        assert_eq!((player.supply.wood, player.supply.clay), (4, 4));
        assert!(player.round_space_deliveries.is_empty());
        collect_round(&mut player, 9);
        assert_eq!((player.supply.wood, player.supply.clay), (4, 4));
    }

    /// Two-player game with E119 in seat 0's hand, dealt from the default
    /// registry pool. `CardState::from_hands` requires exactly seven
    /// occupations and seven minor improvements per seat, so both hands are
    /// filled from the same deal pool (seat 0 keeps E119).
    fn fixture_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "E119 must be registered in the default deal pool"
        );
        let mut hands: Vec<Vec<String>> = vec![vec![ID.to_owned()], Vec::new()];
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
                seed: 3511,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("E119 scenario game setup")
    }

    /// End to end through the production game: playing E119 in round 1
    /// schedules the bundle only for the owner, and opening round 9 grants
    /// it only to the owner.
    #[test]
    fn e119_production_play_and_round_opening_grant_only_to_the_owner() {
        let mut game = fixture_game();
        assert_eq!(game.public.round, 1);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: ID.to_owned(),
            },
        })
        .expect("play E119 through Lessons");
        assert!(!game.cards.hands[0].iter().any(|card| card == ID));
        assert!(game.public.players[0].played_cards.iter().any(|card| card == ID));
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert_round_9_bundle(&game.public.players[0]);
        assert!(game.public.players[1].round_space_deliveries.is_empty());

        for round in 2..=9 {
            game.start_round().expect("open the next round");
            assert_eq!(game.public.round, round);
            if round < 9 {
                assert_eq!(game.public.players[0].supply.wood, 0);
                assert_eq!(game.public.players[0].supply.clay, 0);
            }
            assert_eq!(game.public.players[1].supply.wood, 0);
            assert_eq!(game.public.players[1].supply.clay, 0);
        }
        assert_eq!(game.public.players[0].supply.wood, 4);
        assert_eq!(game.public.players[0].supply.clay, 4);
        assert!(game.public.players[0].round_space_deliveries.is_empty());
    }
}
