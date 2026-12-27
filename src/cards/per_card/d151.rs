// D151 Spin Doctor - per-card definition (Issue #3456).
// Plain line comments only: this file is pulled in via include! inside a
// generated mod block, where inner doc comments fail with E0753.
//
// Printed text (source of truth: data/bga-card-base-ledger.csv row D151
// card_text): each time you use the accumulation space "small theater",
// immediately after you may place another person on any action space you
// like (it may be occupied).
//
// Identity (ledger row + data/bga-card-specs/D151.json): occupation, no
// play cost, no printed prerequisite, 0 printed points, post_play
// played_area. Printed for 4 players only (ledger eligible_2/3 = no,
// eligible_4 = yes), declared as the leading MinimumPlayers(4)
// prerequisite exactly like B152/D150: the deal pool takes player-count
// eligibility from the ledger columns, and the prerequisite records the
// same rule on the definition itself. The Traveling Players space itself
// only exists on the 4-player board, so the card is inert below 4 players.
//
// Effect: immediately after the owner uses Traveling Players, they may
// place another unplaced person on ANY action space (even occupied) and
// execute it. Rides the new tail variant
// AfterWorkerSpaceExtraPlacementAnySpace (C042 direct-placement shape):
// the after-worker handler offers the placement as an after_worker_optional
// pending decision naming available spaces except the trigger space
// itself (no recursion onto the taken accumulation) and occupied Meeting Place
// (one person per round; the Unofficial Compendium v4.1 errata reading
// recorded in the spec). Confirming places the second person and executes
// the chosen space in Game::apply_d151_spin_doctor_placement; the placement
// counts against the normal worker quota. The one-shot headless path
// declines (B094/B017 precedent). The spec helper
// (src/worker_placement_t3_ops.rs::d151_*) already carries the same two
// caller-supplied decisions; no official Lookout ruling was available at
// implementation time, so nothing beyond the printed text is asserted.
//
// Sources checked (AGENTS.md #3; see data/bga-card-specs/D151.json):
// - Primary (official printed text): ledger row D151 and the official
//   Lookout 2016 Revised Appendix (Traveling Players is the 4P
//   accumulation space).
// - Secondary / unofficial: Agricola (Revised Edition) Unofficial
//   Compendium v4.1 (en, unofficial) and the third-party BGA wiki card
//   page (ja, unofficial). BGA bug #119051 (auto-closed without developer
//   reply) is weak circumstantial evidence only and is not relied on.
// Occupied Meeting Place is excluded and the trigger space itself is
// excluded (no recursion) as the resolved fail-closed rule.
//
// The second action runs the before-work chain, executes the chosen space
// using the second action's pre-action accumulations, dispatches post-work
// effects, and commits before the triggering Traveling Players action resumes.
// Any nested interactive decision opened in any of those phases is wrapped in
// `Continuation::Nested` (Issue #4111) so the outer continuation survives
// pause, save/reload, rollback on invalid input, and completion.
// The Web client offers the target-space picker.
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(); verified_band_a_cards chains every per-card
// definition, so the card joins the band-A pool exactly once (the
// MinimumPlayers(4) prerequisite keeps it out of the 2-/3-player pools).
// Test contract: data/bga-card-tests/D151.json
// (D151-small-theater-place-on-occupied,
// D151-small-theater-place-on-free, D151-small-theater-decline,
// D151-other-action-no-effect).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for D151 Spin Doctor.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D151".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::AfterWorkerSpaceExtraPlacementAnySpace {
                card_id: "D151".to_owned(),
                spaces: vec![Space::TravelingPlayers],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Recompute the same menu when confirming, so an out-of-date or
/// externally supplied target cannot bypass the live board restrictions.
pub(crate) fn targets(game: &crate::model::Game) -> Vec<Space> {
    let mut spaces = game.available_spaces_with_sharing(|space| {
        !space.is_virtual_action_space()
            && !matches!(space, Space::MeetingPlace | Space::ForestClayGap)
    });
    spaces.retain(|&space| {
        space != Space::TravelingPlayers
            && !(space == Space::MeetingPlace && game.public.used.contains(&space))
    });
    spaces
}

/// Both first and resumed post-work pauses have access to the complete
/// board here, including optional spaces and the revealed round cards.
pub(crate) fn populate_targets(
    game: &crate::model::Game,
    offer: &mut crate::pending::PendingDecision,
) {
    if let crate::pending::PendingKind::Custom {
        source_card,
        payload,
    } = &mut offer.kind
    {
        if source_card == "D151" && payload["action"] == "d151_extra_placement_any_space" {
            payload["candidate_spaces"] = serde_json::json!(targets(game));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardDefinition, CardEffect, CardKind,
        CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const CARD: &str = "D151";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D151.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D151.json"
    ));

    fn plain_card(id: String, kind: CardKind) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id,
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Four-player game where seat 0 owns D151 and still has a second
    /// person to place this round (work quota 2 by hand, like d150.rs).
    fn d151_game(seed: u64) -> Game {
        let corf = crate::cards::verified_band_b_cards()
            .into_iter()
            .find(|card| card.id == "B079")
            .expect("B079 Corf definition");
        let mut definitions = vec![card_definition(), corf];
        for index in 0..27 {
            definitions.push(plain_card(
                format!("D151_SCEN_OCC_{index}"),
                CardKind::Occupation,
            ));
        }
        for index in 0..27 {
            definitions.push(plain_card(
                format!("D151_SCEN_MINOR_{index}"),
                CardKind::MinorImprovement,
            ));
        }
        let set = CardSet { definitions };
        set.validate(4)
            .expect("the D151 scenario set must validate at 4 players");
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("D151 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD && id != "B079");
        }
        game.cards.undealt.retain(|id| id != CARD && id != "B079");
        game.public.players[1].played_cards.push("B079".to_owned());
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].family = 2;
        game.public.work_quota[0] = 2;
        game.public.active_player = 0;
        game
    }

    fn use_traveling_players(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::TravelingPlayers,
            detail: Detail::None,
        })
        .expect("Traveling Players use resolves or pauses on the D151 offer")
    }

    fn offer_candidates(game: &Game) -> Vec<Space> {
        match &game.pending.as_ref().expect("D151 offer pending").kind {
            PendingKind::Custom {
                source_card,
                payload,
            } => {
                assert_eq!(source_card, CARD);
                assert_eq!(
                    payload.get("action").and_then(|v| v.as_str()),
                    Some("d151_extra_placement_any_space")
                );
                serde_json::from_value(
                    payload
                        .get("candidate_spaces")
                        .expect("offer names candidate spaces")
                        .clone(),
                )
                .expect("candidate spaces decode")
            }
            other => panic!("unexpected pending kind: {other:?}"),
        }
    }

    #[test]
    fn d151_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, Vec::<(crate::model::Good, u32)>::new());
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::AfterWorkerSpaceExtraPlacementAnySpace {
                    card_id: CARD.to_owned(),
                    spaces: vec![Space::TravelingPlayers],
                },
            ]
        );
    }

    #[test]
    fn d151_is_collected_by_the_generated_per_card_registration() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D151 in the per-card collector"),
            card_definition()
        );
        // 4-player-only pool membership (ledger eligible_2/3 = no).
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    #[test]
    fn d151_spec_and_contract_stay_named() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D151 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D151 contract JSON");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        for required in [
            "D151-small-theater-place-on-occupied",
            "D151-small-theater-place-on-free",
            "D151-small-theater-decline",
            "D151-other-action-no-effect",
        ] {
            assert!(ids.contains(&required), "{required} must stay");
        }
    }

    /// Contract D151-small-theater-place-on-occupied: using Traveling
    /// Players pauses on the D151 offer naming every board space except
    /// the trigger space itself and an occupied Meeting Place (other spaces
    /// stay candidates); confirming an occupied space (Day Laborer,
    /// occupied by seat 1) places the second person there.
    #[test]
    fn d151_offers_any_space_and_places_on_an_occupied_space() {
        let mut game = d151_game(3456);
        // Seat 1 occupies Day Laborer this round (the D151 follow-up may
        // still place a second person there: occupancy never gates it).
        game.commit_worker_placement(1, Space::DayLaborer);
        let transition = use_traveling_players(&mut game);
        assert!(matches!(transition, Transition::Paused(_)));
        let candidates = offer_candidates(&game);
        assert!(
            candidates.contains(&Space::DayLaborer),
            "occupied spaces must stay candidates"
        );
        assert!(
            candidates.contains(&Space::Forest),
            "free spaces must be candidates"
        );
        assert!(
            !candidates.contains(&Space::TravelingPlayers),
            "the trigger space itself is excluded (no recursion)"
        );
        assert!(candidates.contains(&Space::MeetingPlace));

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "space": Space::DayLaborer}),
            })
            .expect("confirming D151 on occupied Day Laborer resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "the second person joins the occupied space"
        );
        assert_eq!(
            game.public.workers_placed[0], 2,
            "both persons are consumed (working quota 2)"
        );
    }

    fn confirm(game: &mut Game, space: Space, detail: Detail) -> Result<Transition, String> {
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "space": space, "detail": detail}),
        })
    }

    #[test]
    fn d151_last_worker_cannot_offer_another_placement() {
        let mut game = d151_game(3465);
        game.commit_worker_placement(0, Space::DayLaborer);
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Completed
        ));
        assert_eq!(game.public.workers_placed[0], 2);
    }

    #[test]
    fn d151_unused_meeting_place_transfers_start_player() {
        let mut game = d151_game(3461);
        game.public.start_player = 1;
        use_traveling_players(&mut game);
        assert!(offer_candidates(&game).contains(&Space::MeetingPlace));
        confirm(&mut game, Space::MeetingPlace, Detail::None).unwrap();
        assert_eq!(game.public.start_player, 0);
        assert_eq!(game.public.workers_placed[0], 2);
    }

    #[test]
    fn d151_occupied_meeting_place_stays_excluded() {
        let mut game = d151_game(3462);
        game.commit_worker_placement(1, Space::MeetingPlace);
        use_traveling_players(&mut game);
        assert!(!offer_candidates(&game).contains(&Space::MeetingPlace));
        let before = game.state_hash();
        assert!(confirm(&mut game, Space::MeetingPlace, Detail::None).is_err());
        assert_eq!(game.state_hash(), before);
        assert!(game.has_pending());
    }

    #[test]
    fn d151_both_lessons_spaces_accept_an_occupation() {
        for space in [Space::Lessons, Space::ExtraLessons] {
            let mut game = d151_game(3463);
            let id = game.cards.hands[0]
                .iter()
                .find(|id| id.starts_with("D151_SCEN_OCC_"))
                .unwrap()
                .clone();
            game.public.players[0].supply.food = 3;
            use_traveling_players(&mut game);
            assert!(offer_candidates(&game).contains(&space));
            let detail = Detail::PlayOccupation { card_id: id.clone() };
            confirm(&mut game, space, detail).unwrap();
            assert!(game.public.players[0].played_cards.contains(&id));
            assert!(game.public.used.contains(&space));
        }
    }

    #[test]
    fn d151_revealed_quarry_pays_corf_from_the_original_pile() {
        let mut game = d151_game(3464);
        game.public.revealed = RoundCard::ALL[..7].to_vec();
        game.hidden_round_deck = RoundCard::ALL[7..].to_vec();
        game.public.round = 7;
        game.public.accumulations.insert(Space::WesternQuarry, 3);
        use_traveling_players(&mut game);
        let candidates = offer_candidates(&game);
        assert!(candidates.contains(&Space::WesternQuarry));
        assert!(!candidates.contains(&Space::EasternQuarry));
        assert!(confirm(&mut game, Space::EasternQuarry, Detail::None).is_err());
        confirm(&mut game, Space::WesternQuarry, Detail::None).unwrap();
        assert_eq!(game.public.players[0].supply.stone, 3);
        assert_eq!(game.public.players[1].supply.stone, 1);
        assert_eq!(game.public.workers_placed[0], 2);
    }

    /// Contract D151-small-theater-place-on-free: confirming a free
    /// space (Forest) places the second person there and pays its
    /// accumulation.
    #[test]
    fn d151_confirming_a_free_space_places_and_pays() {
        let mut game = d151_game(3457);
        let forest_before = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": true, "space": Space::Forest}),
            })
            .expect("confirming D151 on Forest resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.get(crate::model::Good::Wood),
            forest_before,
            "the whole Forest accumulation is taken"
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::Forest));
    }

    /// Contract D151-small-theater-decline: declining the printed "may"
    /// changes nothing beyond the Traveling Players take itself; the
    /// second person stays unplaced.
    #[test]
    fn d151_declining_places_no_person() {
        let mut game = d151_game(3458);
        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": false}),
            })
            .expect("declining D151 resolves");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.workers_placed[0], 1,
            "only the triggering placement committed"
        );
        assert_eq!(
            game.public.space_occupants.get(&Space::Forest).copied(),
            None,
            "no follow-up placement happened"
        );
    }

    /// Contract D151-other-action-no-effect: using a space other than
    /// Traveling Players never opens the D151 offer.
    #[test]
    fn d151_does_not_trigger_on_other_spaces() {
        let mut game = d151_game(3459);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("Forest use resolves without an offer");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Naming the trigger space itself is rejected (no recursion onto the
    /// taken accumulation) and leaves the paused state untouched.
    #[test]
    fn d151_confirming_the_trigger_space_is_rejected() {
        let mut game = d151_game(3460);
        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let result = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "confirmed": true,
                "space": Space::TravelingPlayers,
            }),
        });
        assert!(result.is_err(), "the trigger space is not a legal follow-up");
        assert!(game.has_pending(), "the offer survives a rejected answer");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("declining after a rejected confirmation resolves");
        assert!(!game.has_pending());
    }

    /// Four-player D151 game carrying extra real per-card definitions.
    fn d151_game_with_cards(seed: u64, extra_ids: &[&str]) -> Game {
        let corf = crate::cards::verified_band_b_cards()
            .into_iter()
            .find(|card| card.id == "B079")
            .expect("B079 Corf definition");
        let collected = all_per_card_definitions();
        let mut definitions = vec![card_definition(), corf];
        for extra_id in extra_ids {
            let def = collected
                .iter()
                .find(|card| card.id == *extra_id)
                .unwrap_or_else(|| panic!("missing per-card definition {extra_id}"))
                .clone();
            definitions.push(def);
        }
        for index in 0..27 {
            definitions.push(plain_card(
                format!("D151_SCEN_OCC_{index}"),
                CardKind::Occupation,
            ));
        }
        for index in 0..27 {
            definitions.push(plain_card(
                format!("D151_SCEN_MINOR_{index}"),
                CardKind::MinorImprovement,
            ));
        }
        let set = CardSet { definitions };
        set.validate(4)
            .expect("the D151 nested scenario set must validate at 4 players");
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("D151 nested scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD && id != "B079" && !extra_ids.contains(&id.as_str()));
        }
        game.cards
            .undealt
            .retain(|id| id != CARD && id != "B079" && !extra_ids.contains(&id.as_str()));
        game.public.players[1].played_cards.push("B079".to_owned());
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].family = 2;
        game.public.work_quota[0] = 2;
        game.public.active_player = 0;
        game
    }

    /// Issue #4111: the second placement enters an OCCUPIED Day Laborer space
    /// whose post-work trigger (C138 Animal Feeder) opens a nested decision.
    /// Rejecting an invalid answer leaves state and pending intact; a
    /// save/reload roundtrip preserves the nested frame; answering completes
    /// both the second action and the outer Traveling Players action.
    #[test]
    fn d151_nested_after_worker_choice_on_occupied_day_laborer() {
        use crate::pending::Continuation;
        let mut game = d151_game_with_cards(4111, &["C138"]);
        game.public.players[0].played_cards.push("C138".to_owned());
        game.commit_worker_placement(1, Space::DayLaborer);
        let turn_start = game.clone();
        let tp_food = game
            .public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied()
            .unwrap_or(0);
        let starting_food = game.public.players[0].supply.food;

        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = confirm(&mut game, Space::DayLaborer, Detail::None)
            .expect("confirming D151 on occupied Day Laborer opens C138");
        assert!(matches!(transition, Transition::Paused(_)));
        let pending = game.pending().expect("nested C138 decision pending");
        assert!(matches!(
            &pending.continuation,
            Continuation::Nested {
                inner,
                outer,
                allow_occupied: true,
            } if matches!(inner.as_ref(), Continuation::PostWork { .. })
                && matches!(outer.as_ref(), Continuation::PostWork { .. })
        ));

        // Invalid answer rolls back atomically.
        let paused_hash = game.state_hash();
        let paused_id = pending.id;
        assert!(game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "bogus"}),
            })
            .is_err());
        assert_eq!(game.state_hash(), paused_hash);
        assert_eq!(game.pending().map(|p| p.id), Some(paused_id));

        // Save/reload keeps the nested continuation intact.
        let saved = serde_json::to_string(&game).expect("serialize nested D151 game");
        let mut game: Game = serde_json::from_str(&saved).expect("deserialize nested D151 game");

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "grain"}),
            })
            .expect("resolving nested C138 resumes both actions");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.grain, 1);
        assert_eq!(
            game.public.players[0].supply.food,
            starting_food + tp_food + 2
        );
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2)
        );
        assert!(game.public.used.contains(&Space::TravelingPlayers));
        assert_eq!(game.public.workers_placed[0], 2);
        crate::validation::check_incremental_extra_placement_or_full(&game, &turn_start)
            .expect("turn delta including D151 extra placement validates");
    }

    /// Issue #4111: the second placement plays E167 Dairy Crier at Lessons,
    /// pausing inside `execute_growth_checked_worker` and chaining all four
    /// seats before committing Lessons and resuming Traveling Players.
    #[test]
    fn d151_nested_during_action_e167_chains_all_seats() {
        use crate::model::Good;
        use crate::pending::Continuation;
        let mut game = d151_game_with_cards(4112, &["E167"]);
        game.cards.hands[0].push("E167".to_owned());
        game.public.players[0].supply.food = 0;
        let tp_food = game
            .public
            .accumulations
            .get(&Space::TravelingPlayers)
            .copied()
            .unwrap_or(0);
        // Ensure Lessons food cost (1, since D151 is already played) is met
        // regardless of the seed's initial Traveling Players pile.
        if tp_food < 1 {
            game.public.players[0].supply.food = 1;
        }
        let starting_food: Vec<u32> = game.public.players.iter().map(|p| p.supply.food).collect();

        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = confirm(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E167".to_owned(),
            },
        )
        .expect("confirming D151 on Lessons with E167 opens the nested chain");
        assert!(matches!(transition, Transition::Paused(_)));
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "E167"));
        assert!(matches!(
            &game.pending().expect("E167 pending").continuation,
            Continuation::Nested {
                inner,
                outer,
                allow_occupied: true,
            } if matches!(inner.as_ref(), Continuation::AfterActionExecution { .. })
                && matches!(outer.as_ref(), Continuation::PostWork { .. })
        ));

        // Invalid answer rolls back atomically.
        let paused_hash = game.state_hash();
        let paused_id = game.pending().unwrap().id;
        assert!(game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"good": Good::Stone, "amount": 99}),
            })
            .is_err());
        assert_eq!(game.state_hash(), paused_hash);
        assert_eq!(game.pending().map(|p| p.id), Some(paused_id));

        for step in 0..4 {
            let seat = game.pending().expect("next seat E167 choice").player;
            assert_eq!(seat, step, "4-player turn order starting from owner");
            let transition = game
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"good": Good::Food, "amount": 2}),
                })
                .expect("E167 seat choice resolves");
            if step < 3 {
                assert!(matches!(transition, Transition::Paused(_)));
            } else {
                assert!(matches!(transition, Transition::Completed));
            }
        }
        assert!(!game.has_pending());
        assert!(game.public.used.contains(&Space::Lessons));
        assert!(game.public.used.contains(&Space::TravelingPlayers));
        assert_eq!(game.public.workers_placed[0], 2);
        assert_eq!(
            game.public.players[0].supply.food,
            starting_food[0] + tp_food - 1 + 2
        );
        for seat in 1..4 {
            assert_eq!(game.public.players[seat].supply.food, starting_food[seat] + 2);
        }
    }

    /// Issue #4111: the second placement enters Basic Wish for Children with
    /// E130 Overachiever played, opening a nested `BeforeWork` offer before
    /// the family grows; invalid input rolls back, and resolving completes
    /// the discounted improvement, family growth, and Traveling Players.
    #[test]
    fn d151_nested_before_work_e130_resumes_both_actions() {
        use crate::model::{Good, Improvement, Tile};
        use crate::pending::{Continuation, MajorOrMinorOption};
        let mut game = d151_game_with_cards(4113, &["E130"]);
        game.public.players[0].played_cards.push("E130".to_owned());
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].farm[2].tile = Tile::Room;
        game.public.players[0].supply.clay = 2;
        if !game.public.revealed.contains(&RoundCard::FamilyGrowthWithRoom) {
            game.public.revealed.push(RoundCard::FamilyGrowthWithRoom);
            game.public.round = game.public.revealed.len() as u8;
            let revealed = game.public.revealed.clone();
            game.hidden_round_deck
                .retain(|card| !revealed.contains(card));
        }
        let turn_start = game.clone();

        assert!(matches!(use_traveling_players(&mut game), Transition::Paused(_)));
        let transition = confirm(&mut game, Space::FamilyGrowthWithRoom, Detail::None)
            .expect("confirming D151 on FamilyGrowthWithRoom opens E130");
        assert!(matches!(transition, Transition::Paused(_)));
        let pending = game.pending().expect("nested E130 decision pending");
        assert!(matches!(
            &pending.continuation,
            Continuation::Nested {
                inner,
                outer,
                allow_occupied: true,
            } if matches!(inner.as_ref(), Continuation::BeforeWork { .. })
                && matches!(outer.as_ref(), Continuation::PostWork { .. })
        ));
        let PendingKind::DiscountedImprovementAction {
            source_card,
            options,
            ..
        } = &pending.kind
        else {
            panic!("expected E130 discounted improvement offer, got {:?}", pending.kind);
        };
        assert_eq!(source_card, "E130");
        assert_eq!(game.public.players[0].family, 2, "growth has not run yet");
        let fp_option = options
            .iter()
            .position(|option| {
                matches!(
                    option,
                    MajorOrMinorOption::Major { improvement_id, .. }
                        if improvement_id == Improvement::Fireplace2.id()
                )
            })
            .expect("Fireplace2 offered with E130 discount");

        // Invalid answer rolls back atomically.
        let paused_hash = game.state_hash();
        let paused_id = pending.id;
        assert!(game
            .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                option: Some(999),
            })
            .is_err());
        assert_eq!(game.state_hash(), paused_hash);
        assert_eq!(game.pending().map(|p| p.id), Some(paused_id));

        let transition = game
            .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                option: Some(fp_option),
            })
            .expect("resolving nested E130 completes growth and Traveling Players");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert!(game.public.players[0]
            .improvements
            .contains(&Improvement::Fireplace2));
        assert_eq!(game.public.players[0].supply.get(Good::Clay), 1);
        assert_eq!(game.public.players[0].family, 3);
        assert!(game.public.used.contains(&Space::FamilyGrowthWithRoom));
        assert!(game.public.used.contains(&Space::TravelingPlayers));
        assert_eq!(game.public.workers_placed[0], 2);
        crate::validation::check_incremental_extra_placement_or_full(&game, &turn_start)
            .expect("turn delta including D151 extra placement validates");
    }
}
