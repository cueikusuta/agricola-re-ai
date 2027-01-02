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
// The second action dispatches post-work effects using the original
// accumulations and runs the complete action, not just the space effect.
// A follow-up decision opened by that action (its before-work triggers,
// an on-play choice during execution, or its after-worker chain) is
// presented inside Continuation::Nested, which keeps the paused Traveling
// Players action alive; resolving the nested decision finishes the extra
// action first and then resumes the trigger, so the turn never stalls and
// both persons stay counted once (Issue #4111). The Web client offers the
// target-space picker and resolves the nested decision through the same
// decision payload as the card that opened it.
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
    // ------------------------------------------------------------------
    // Nested decisions opened by the extra placement (Issue #4111)
    // ------------------------------------------------------------------

    /// Four-player draft where seat 0 owns D151 and `also_played` in the
    /// played area, holds `hand` cards, and still has a second person this
    /// round. Real deck, real cards: only the ownership/seat setup is
    /// arranged by hand (the existing D151 fixture pattern).
    fn d151_nested_game(also_played: &[&str], hand: &[&str]) -> Game {
        let mut game = crate::engine::action_grant_tests::draft(CARD, 4);
        for card in std::iter::once(CARD)
            .chain(also_played.iter().copied())
            .chain(hand.iter().copied())
        {
            for cards in &mut game.cards.hands {
                cards.retain(|id| id != card);
            }
            game.cards.undealt.retain(|id| id != card);
            game.public.players[0].played_cards.retain(|id| id != card);
        }
        game.public.players[0].played_cards.push(CARD.to_owned());
        for card in also_played {
            game.public.players[0].played_cards.push((*card).to_owned());
        }
        for card in hand {
            game.cards.hands[0].push((*card).to_owned());
        }
        game.public.players[0].family = 2;
        game.public.work_quota[0] = 2;
        game.public.active_player = 0;
        game
    }

    /// Reveal `card` while keeping the revealed/hidden partition valid, so
    /// the extra placement may legally target it.
    fn reveal_round_card(game: &mut Game, card: RoundCard) {
        if game.public.revealed.contains(&card) {
            return;
        }
        game.public.revealed.push(card);
        game.public.round = game.public.revealed.len() as u8;
        let revealed = game.public.revealed.clone();
        game.hidden_round_deck
            .retain(|hidden| !revealed.contains(hidden));
    }

    /// Unwrap a paused transition in the nested scenarios below.
    fn expect_paused(
        transition: Transition,
        what: &str,
    ) -> Box<crate::pending::PendingDecision> {
        match transition {
            Transition::Paused(offer) => offer,
            other => panic!("{what}: {other:?}"),
        }
    }

    /// P1 regression (Issue #4111): the extra person joins an occupied Day
    /// Laborer, whose C138 家畜餌やり choice becomes a nested decision. The
    /// engine must present that choice, then finish both actions and consume
    /// both persons instead of failing closed.
    #[test]
    fn d151_nested_after_worker_choice_finishes_both_actions() {
        let mut game = d151_nested_game(&["C138"], &[]);
        game.commit_worker_placement(1, Space::DayLaborer);
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Paused(_)
        ));
        assert!(offer_candidates(&game).contains(&Space::DayLaborer));

        let transition =
            confirm(&mut game, Space::DayLaborer, Detail::None).expect("occupied Day Laborer");
        let offer = expect_paused(
            transition,
            "C138 must open its choice instead of failing closed",
        );
        assert!(offer.is_c138_day_laborer_offer());
        assert!(
            matches!(
                &offer.continuation,
                crate::pending::Continuation::Nested {
                    allow_occupied: true,
                    ..
                }
            ),
            "the nested choice must keep the paused triggering action: {offer:?}"
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "none"}),
            })
            .expect("declining C138 resumes the extra action and the trigger");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.workers_placed[0], 2,
            "both persons are consumed by the one turn"
        );
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "the extra person joins the occupied space"
        );
        assert!(game.public.used.contains(&Space::TravelingPlayers));
    }

    /// A forged answer to the nested choice must change nothing and leave the
    /// decision resolvable.
    #[test]
    fn d151_nested_choice_rejects_a_forged_answer() {
        let mut game = d151_nested_game(&["C138"], &[]);
        game.commit_worker_placement(1, Space::DayLaborer);
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Paused(_)
        ));
        confirm(&mut game, Space::DayLaborer, Detail::None).expect("occupied Day Laborer");
        let saved = game.save_json().expect("save with the nested C138 offer");

        let error = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "cattle_from_nowhere"}),
            })
            .expect_err("an unoffered C138 answer must be rejected");
        assert!(error.contains("C138"), "unexpected error: {error}");
        assert_eq!(
            game.save_json().expect("save after the rejected answer"),
            saved,
            "a rejected answer must roll the whole resume back"
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "none"}),
            })
            .expect("the surviving decision still resolves");
        assert!(matches!(transition, Transition::Completed));
    }

    /// The nested decision survives save/load and resolves to the same state.
    #[test]
    fn d151_nested_choice_survives_save_and_load() {
        let mut game = d151_nested_game(&["C138"], &[]);
        game.commit_worker_placement(1, Space::DayLaborer);
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Paused(_)
        ));
        confirm(&mut game, Space::DayLaborer, Detail::None).expect("occupied Day Laborer");

        let saved = game.save_json().expect("save the nested offer");
        let mut restored: Game = serde_json::from_str(&saved).expect("restore the nested offer");
        assert_eq!(restored.state_hash(), game.state_hash());
        assert_eq!(restored.pending(), game.pending());

        let answer = PendingResolution::Custom {
            payload: serde_json::json!({"choice": "none"}),
        };
        let live = game
            .resolve_pending_and_resume(answer.clone())
            .expect("live resume");
        let replayed = restored
            .resolve_pending_and_resume(answer)
            .expect("resumed after restore");
        assert!(matches!(live, Transition::Completed));
        assert!(matches!(replayed, Transition::Completed));
        assert_eq!(
            restored.state_hash(),
            game.state_hash(),
            "the restored nested frame must resolve to the same state"
        );
    }

    /// A nested choice inside the *extra* action still lets the turn reach the
    /// harvest when the extra person is the last one to place.
    #[test]
    fn d151_nested_choice_on_the_last_person_reaches_the_harvest() {
        let mut game = d151_nested_game(&["C138"], &[]);
        game.public.round = 4;
        let revealed = vec![
            RoundCard::MajorImprovement,
            RoundCard::Fencing,
            RoundCard::GrainUtilization,
            RoundCard::SheepMarket,
        ];
        game.hidden_round_deck = RoundCard::ALL
            .into_iter()
            .filter(|card| !revealed.contains(card))
            .collect();
        game.public.revealed = revealed;
        game.commit_worker_placement(1, Space::DayLaborer);
        // Every other seat has finished its round: the extra person is the
        // round's final placement, so the turn must feed the harvest.
        game.public.workers_placed = vec![0, 2, 2, 2];
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Paused(_)
        ));
        confirm(&mut game, Space::DayLaborer, Detail::None).expect("occupied Day Laborer");
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "none"}),
            })
            .expect("the last-person resume feeds the harvest");
        // The harvest consumes every worker; the round advances (or a harvest
        // window is still open), never a stranded mid-turn state.
        assert!(
            matches!(transition, Transition::Completed) || game.has_pending(),
            "the final person must reach the harvest"
        );
        assert!(
            game.public.round > 4 || game.has_pending(),
            "round 4 harvest must resolve before the turn ends"
        );
    }

    /// E130 やり手: the discounted improvement offer fires BEFORE the family
    /// growth of the extra placement. That pre-work choice is a nested frame
    /// too, and the growth must still happen afterwards.
    #[test]
    fn d151_nested_before_work_family_growth_offer_completes_the_turn() {
        use crate::model::Tile;
        let mut game = d151_nested_game(&["E130"], &[]);
        game.public.players[0].farm[1].tile = Tile::Room;
        game.public.players[0].farm[2].tile = Tile::Room;
        game.public.players[0].supply.clay = 2;
        reveal_round_card(&mut game, RoundCard::FamilyGrowthWithRoom);
        let family_before = game.public.players[0].family;
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Paused(_)
        ));

        let transition = confirm(&mut game, Space::FamilyGrowthWithRoom, Detail::None)
            .expect("the extra placement opens the E130 offer before the growth");
        let offer = expect_paused(
            transition,
            "E130 must open its discounted improvement offer",
        );
        assert!(matches!(
            &offer.kind,
            PendingKind::DiscountedImprovementAction { source_card, .. } if source_card == "E130"
        ));
        assert!(
            matches!(
                &offer.continuation,
                crate::pending::Continuation::Nested { .. }
            ),
            "the pre-work choice must keep the paused triggering action"
        );
        assert_eq!(
            game.public.players[0].family, family_before,
            "the growth has not resolved yet"
        );

        let transition = game
            .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                option: None,
            })
            .expect("declining the discounted improvement resumes the growth");
        assert!(matches!(transition, Transition::Completed));
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].family,
            family_before + 1,
            "the extra Wish for Children placement still grows the family"
        );
        assert_eq!(game.public.workers_placed[0], 2);
        assert!(game.public.used.contains(&Space::FamilyGrowthWithRoom));
    }

    /// E167 酪農家 played by the extra person on Lessons: the on-play choice
    /// of every seat pauses during the action execution itself.
    #[test]
    fn d151_nested_occupation_play_choice_finishes_the_turn() {
        let mut game = d151_nested_game(&[], &["E167"]);
        assert!(matches!(
            use_traveling_players(&mut game),
            Transition::Paused(_)
        ));
        let transition = confirm(
            &mut game,
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "E167".into(),
            },
        )
        .expect("the extra person plays E167 at Lessons");
        let offer = expect_paused(transition, "E167 must open its per-seat choice");
        assert!(offer.is_e167_dairy_offer());
        assert!(matches!(
            &offer.continuation,
            crate::pending::Continuation::Nested { .. }
        ));

        let mut step = Transition::Paused(offer);
        let mut answered = 0;
        while matches!(step, Transition::Paused(_)) {
            answered += 1;
            assert!(answered <= 4, "at most one choice per seat");
            let payload = match &game.pending().expect("offer").kind {
                PendingKind::Custom { payload, .. } => {
                    let good = payload["good_options"][0].clone();
                    assert!(!good.is_null(), "E167 offers a good option");
                    serde_json::json!({"good": good["good"], "amount": good["amount"]})
                }
                other => panic!("unexpected nested decision: {other:?}"),
            };
            step = game
                .resolve_pending_and_resume(PendingResolution::Custom { payload })
                .expect("each seat answers E167 once");
        }
        assert_eq!(answered, 4, "every seat chooses once");
        assert!(matches!(step, Transition::Completed));
        assert!(!game.has_pending());
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E167"),
            "the extra person's occupation stays played"
        );
        assert_eq!(game.public.workers_placed[0], 2);
    }
}
