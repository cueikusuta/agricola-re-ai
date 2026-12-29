// B087 日雇い農夫 (Cottager) - per-card definition (Issue #3449).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect, in my own words (the verbatim card text lives only in the
// ledger `card_text` column, AGENTS.md #6): each time the owner uses the Day
// Laborer action space, the owner may build 1 room or renovate once, in either
// case paying the printed cost. The choice is optional and exclusive: declining
// costs nothing and builds/renovates nothing.
//
// Cost: none on the card itself, 0 printed points, no prerequisite,
// post_play: played_area. Eligibility per ledger/spec: 2, 3 and 4 players.
//
// Sources (AGENTS.md #3). My own words only; no rulebook PDF, card image or card
// text is added to the repository.
// - In-repo authority: ledger row B087 (`data/bga-card-base-ledger.csv`,
//   card_text) and `data/bga-card-specs/B087.json` (`review.status`
//   `bga_checked`, `unresolved_fields` [], trigger `on_use_day_laborer`,
//   `optional: true`, `decision_owner: "owner"`, `max_rooms: 1`,
//   `must_pay_cost: true`); contract `data/bga-card-tests/B087.json`
//   (cases B087-build-room, B087-renovate).
// - `docs/rule-decisions.md` (B087): the use is optional and builds exactly 1
//   room or renovates; recorded from the Unofficial Compendium v4.1 and the
//   third-party BGA wiki page `?p=3170` (both UNOFFICIAL; see the spec's
//   `bga.references`). No conflicting official ruling was found. The printed
//   ledger text remains the operating authority for the room-or-renovate
//   choice and the normal costs.
//
// Mechanism: the dedicated `CardEffect::AfterWorkerDayLaborerBuildOrRenovate`
// row gates on the owner using Day Laborer; the handler
// (`card_events::worker::handle_after_worker_day_laborer_build_or_renovate`)
// stamps the currently legal `can_build_room` / `can_renovate` flags and pauses
// on `PendingKind::Custom` (payload type `b087_build_or_renovate`).
// `model::pending_resume::apply_b087_build_or_renovate` applies the chosen
// build (normal room payment on the chosen site, plus the room-build gains) or
// the chosen renovation (normal renovation payment). A confirmed renovation
// then re-runs the canonical renovation After/Interrupt phases through
// `Continuation::FreeRenovation` with the Day Laborer work step stashed as the
// parent, so `AfterRenovationGain` effects (e.g. D081) fire exactly once and
// the work action still commits its worker afterwards. `none` is the printed
// decline.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for B087 日雇い農夫 (Cottager).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B087".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerDayLaborerBuildOrRenovate {
            max_rooms: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardDefinition,
        CardEffect, CardKind, CardSet, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "B087";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B087.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B087.json"
    ));

    /// D081 屋根梯子 (Roof Ladder): the canonical "gain at the end of each
    /// renovation" card. Its definition lives in `cards/presets.rs`; the test
    /// rebuilds the same row so the scenario set stays self-contained.
    fn d081_definition() -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: "D081".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![
                CardEffect::Passive {
                    rule: PassiveRule::RenovationReedDiscount(1),
                },
                CardEffect::AfterRenovationGain {
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Definition parity with the printed card, the spec and the contract:
    /// occupation, no cost, 0 points, played_area, the single build-or-
    /// renovate row with `max_rooms: 1`.
    #[test]
    fn b087_definition_matches_the_printed_card_and_contract() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B087 contract JSON");
        assert_eq!(contract["card_id"], ID);
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(ids, vec!["B087-build-room", "B087-renovate"]);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B087 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "日雇い農夫");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "yes", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_use_day_laborer");
        assert_eq!(effect["optional"], serde_json::json!(true));
        assert_eq!(effect["decision_owner"], "owner");
        let params = &effect["steps"][0]["params"];
        assert_eq!(
            params["actions"],
            serde_json::json!(["build_room", "renovate"])
        );
        assert_eq!(params["must_pay_cost"], serde_json::json!(true));
        assert_eq!(params["max_rooms"], serde_json::json!(1));

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::AfterWorkerDayLaborerBuildOrRenovate {
                max_rooms: 1,
            }]
        );
        assert_eq!(
            card.effects[0].public_tag(),
            "after_worker_day_laborer_build_or_renovate"
        );
    }

    /// Per-card wiring: collected exactly once into all_per_card_definitions,
    /// chained into the verified band-A pool, and present at every player count.
    #[test]
    fn b087_is_collected_once_and_pooled_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1, "collected exactly once");
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B087 must be chained into verified_band_a_cards"
        );
        for players in [2, 3, 4] {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "eligibility yes at {players} players"
            );
        }
        let registry = crate::cards::default_registry();
        let entry = registry
            .get_by_external(ID)
            .expect("B087 must be catalogued in the default registry");
        assert_eq!(entry.to_card_definition(), card_definition());
    }

    /// Two-player game with B087 (and optionally D081) in seat 0's played area.
    /// Empty pad cards keep the hand deal valid without adding another trigger;
    /// supplies start at zero so each test controls affordability. The initial
    /// farm (`Player::new`) has wood rooms on cells 0 and 5, so the cells
    /// adjacent to them are legal room sites.
    fn setup() -> Game {
        setup_with(&[])
    }

    fn setup_with(extra: &[&str]) -> Game {
        let mut definitions = vec![card_definition()];
        for id in extra {
            if *id == "D081" {
                definitions.push(d081_definition());
            } else {
                definitions.push(
                    crate::cards::default_registry()
                        .get_by_external(*id)
                        .unwrap_or_else(|| panic!("missing test card {id}"))
                        .to_card_definition(),
                );
            }
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for i in 0..28 {
                definitions.push(CardDefinition {
                    id: format!("PAD_{kind:?}_{i}"),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
        let cfg = Config {
            players: 2,
            seed: 87,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(cfg, CardSet { definitions }).expect("2p B087 game");
        for hand in &mut game.cards.hands {
            hand.retain(|card| card != ID && !extra.contains(&card.as_str()));
        }
        game.cards
            .undealt
            .retain(|card| card != ID && !extra.contains(&card.as_str()));
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(ID.into());
        for id in extra {
            game.public.players[0].played_cards.push((*id).into());
        }
        for player in &mut game.public.players {
            player.supply = crate::model::Supply::default();
        }
        game
    }

    fn room_count(game: &Game, seat: usize) -> usize {
        game.public.players[seat]
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Room))
            .count()
    }

    fn use_day_laborer(game: &mut Game) -> Transition {
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        game.apply_with_decisions(action)
            .unwrap_or_else(|e| panic!("Day Laborer must be legal: {e}"))
    }

    fn assert_offer_payload(tr: &Transition) -> &serde_json::Value {
        let Transition::Paused(decision) = tr else {
            panic!("expected the B087 choice decision, got {tr:?}");
        };
        assert_eq!(decision.player, 0);
        let PendingKind::Custom {
            source_card,
            payload,
        } = &decision.kind
        else {
            panic!("expected Custom pending kind, got {:?}", decision.kind);
        };
        assert_eq!(source_card.as_str(), ID);
        assert_eq!(payload["type"], serde_json::json!("b087_build_or_renovate"));
        payload
    }

    fn build_sites(payload: &serde_json::Value) -> Vec<usize> {
        payload["build_sites"]
            .as_array()
            .expect("build_sites")
            .iter()
            .map(|v| v.as_u64().expect("site") as usize)
            .collect()
    }

    /// Contract B087-build-room: with 5 wood and 2 reed the owner builds
    /// exactly 1 room at the normal cost, leaving the supplies spent.
    #[test]
    fn b087_build_room_pays_normal_cost_and_builds_one_room() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        assert_eq!(room_count(&game, 0), 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(true));
        assert_eq!(payload["can_renovate"], serde_json::json!(false));
        let sites = build_sites(&payload);
        assert!(!sites.is_empty(), "a legal room site must be offered");
        let site = sites[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site}),
        })
        .expect("build_room choice resolves");
        let player = &game.public.players[0];
        assert_eq!(room_count(&game, 0), 3, "exactly one room built");
        assert!(matches!(player.farm[site].tile, Tile::Room));
        assert_eq!(player.supply.get(Good::Wood), 0, "5 wood paid");
        assert_eq!(player.supply.get(Good::Reed), 0, "2 reed paid");
        assert_eq!(player.house, House::Wood);
        // The Day Laborer work step commits exactly once after the build.
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Only currently legal sites are offered: a cell that is reachable only
    /// through further builds cannot be taken by this one-room grant.
    #[test]
    fn b087_offers_only_currently_legal_room_sites() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        for site in build_sites(&payload) {
            assert!(
                crate::engine::room_build_site_available(&game.public.players[0], site),
                "site {site} must be legal right now"
            );
        }
    }

    /// E123's ordered pile can fund the whole normal room payment. The offer
    /// probe and the actual resolution must agree, and an emptied stack entry
    /// must be pruned just as it is for ordinary Farm Expansion.
    #[test]
    fn b087_build_room_can_pay_from_e123_stack() {
        let mut game = setup_with(&["E123"]);
        let key = crate::card_stack::CardStackKey {
            player: 0,
            card_id: "E123".into(),
        };
        use crate::card_stack::CardStackToken::Good as StackGood;
        game.public.card_stacks.insert(
            key.clone(),
            crate::card_stack::CardStack::new_stack(vec![
                StackGood(Good::Reed),
                StackGood(Good::Reed),
                StackGood(Good::Wood),
                StackGood(Good::Wood),
                StackGood(Good::Wood),
                StackGood(Good::Wood),
                StackGood(Good::Wood),
            ]),
        );
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(true));
        assert_eq!(payload["can_renovate"], serde_json::json!(false));
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site}),
        })
        .expect("E123-funded build resolves");
        assert_eq!(room_count(&game, 0), 3);
        assert!(game.public.card_stacks.get(&key).is_none());
    }

    /// A granted room outside Farm Expansion still pays E052 exactly once,
    /// and the recorded room event replays to the same public state.
    #[test]
    fn b087_build_pays_e052_once_and_replays() {
        let mut game = setup_with(&["E052"]);
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let counter = |g: &Game| {
            g.public
                .card_accumulations
                .get(&0)
                .and_then(|cards| cards.get("E052"))
                .and_then(|goods| goods.get(&Good::Food))
                .copied()
                .unwrap_or(0)
        };
        assert_eq!(counter(&game), 0);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let site = build_sites(&payload)[0];
        let resolution = PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site}),
        };
        let paused = game.clone();
        assert!(matches!(
            game.resolve_pending_and_resume(resolution.clone()),
            Ok(Transition::Completed)
        ));
        assert_eq!(counter(&game), 1, "one room must produce one food counter");
        let recorded = game
            .log
            .events
            .iter()
            .rev()
            .find(|event| event.kind == "pending_resolution")
            .and_then(|event| event.payload.get("PendingResolution"))
            .and_then(|payload| payload.get("room_construction"))
            .cloned()
            .expect("B087 build records its room event");
        let recorded: crate::room_renovation_events::RoomConstructionEvent =
            serde_json::from_value(recorded).expect("recorded room event");
        let mut replay = paused;
        replay
            .replay_pending_room_event(resolution, Some(&recorded), &game.state_hash())
            .expect("B087 room event replays");
        assert_eq!(replay.public, game.public);
    }

    /// Contract B087-renovate: with 3 wood and 4 clay the owner renovates the
    /// wood house to clay at the normal renovation cost.
    #[test]
    fn b087_renovate_pays_normal_cost_and_advances_the_house() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 3);
        game.public.players[0].supply.set(Good::Clay, 4);
        game.public.players[0].supply.set(Good::Reed, 1);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(false));
        assert_eq!(payload["can_renovate"], serde_json::json!(true));
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "renovate"}),
        })
        .expect("renovate choice resolves");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.get(Good::Wood), 3, "renovation to clay pays no wood");
        assert_eq!(player.supply.get(Good::Clay), 2, "clay equal to the room count (2) paid");
        assert_eq!(player.supply.get(Good::Reed), 0, "1 reed paid");
        assert_eq!(room_count(&game, 0), 2, "no room built");
        // The renovation does not swallow the Day Laborer work step: its worker
        // still commits exactly once and the action completes.
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// P1 regression (independent review): a confirmed renovation must re-run
    /// the canonical renovation After/Interrupt phases even though the Day
    /// Laborer step already passed the post-work AfterClayConstruction scan.
    /// D081 屋根梯子 gains 1 stone at the end of each renovation.
    #[test]
    fn b087_renovate_fires_the_after_renovation_gain_chain() {
        let mut game = setup_with(&["D081"]);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Reed, 1);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_renovate"], serde_json::json!(true));
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            0,
            "no stone before the renovation"
        );
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "renovate"}),
        })
        .expect("renovate choice resolves");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(
            player.supply.get(Good::Stone),
            1,
            "D081's after-renovation gain must fire exactly once"
        );
        assert_eq!(player.supply.get(Good::Clay), 0, "2 clay paid");
        assert_eq!(player.supply.get(Good::Reed), 0, "1 reed paid");
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Declining (`none`) changes nothing beyond Day Laborer's printed 2 food:
    /// no room, no renovation, no payment.
    #[test]
    fn b087_decline_builds_and_renovates_nothing() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        game.public.players[0].supply.set(Good::Clay, 4);
        let tr = use_day_laborer(&mut game);
        assert_offer_payload(&tr);
        let food_after_space = game.public.players[0].supply.get(Good::Food);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "none"}),
        })
        .expect("decline resolves");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Wood);
        assert_eq!(room_count(&game, 0), 2);
        assert_eq!(player.supply.get(Good::Wood), 5);
        assert_eq!(player.supply.get(Good::Reed), 2);
        assert_eq!(player.supply.get(Good::Clay), 4);
        assert_eq!(player.supply.get(Good::Food), food_after_space);
    }

    /// When neither a room nor a renovation is affordable, no decision is
    /// offered at all and Day Laborer simply resolves.
    #[test]
    fn b087_not_offered_when_nothing_is_affordable() {
        let mut game = setup();
        let tr = use_day_laborer(&mut game);
        assert!(
            matches!(tr, Transition::Completed),
            "no affordable option must not pause, got {tr:?}"
        );
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert_eq!(room_count(&game, 0), 2);
        assert_eq!(game.public.players[0].house, House::Wood);
    }

    /// Using a different space never triggers B087.
    #[test]
    fn b087_not_triggered_on_other_space() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let action = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        let tr = game
            .apply_with_decisions(action)
            .expect("Forest must be legal");
        assert!(matches!(tr, Transition::Completed), "got {tr:?}");
        assert_eq!(room_count(&game, 0), 2);
        assert_eq!(game.public.players[0].house, House::Wood);
    }

    /// A non-owner using Day Laborer never triggers B087 (the card only fires
    /// for its owner).
    #[test]
    fn b087_not_triggered_for_non_owner() {
        let mut game = setup();
        game.public.players[1].supply.set(Good::Wood, 5);
        game.public.players[1].supply.set(Good::Reed, 2);
        game.public.active_player = 1;
        let tr = use_day_laborer(&mut game);
        assert!(
            matches!(tr, Transition::Completed),
            "non-owner use must not pause, got {tr:?}"
        );
        assert_eq!(room_count(&game, 1), 2);
        assert_eq!(game.public.players[1].supply.get(Good::Wood), 5);
        assert_eq!(game.public.players[1].supply.get(Good::Reed), 2);
    }

    /// A choice that was not offered is rejected without changes.
    #[test]
    fn b087_unavailable_choice_is_rejected_without_changes() {
        let mut game = setup();
        // Affordable renovation only: build_room must be rejected.
        game.public.players[0].supply.set(Good::Wood, 3);
        game.public.players[0].supply.set(Good::Clay, 4);
        game.public.players[0].supply.set(Good::Reed, 1);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(false));
        let err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "build_room", "site": 1}),
            })
            .expect_err("unaffordable build must be rejected");
        assert!(err.contains("not available"), "{err}");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Wood);
        assert_eq!(player.supply.get(Good::Wood), 3);
        assert_eq!(player.supply.get(Good::Clay), 4);
    }

    /// A room site that was not offered is rejected without changes.
    #[test]
    fn b087_unoffered_site_is_rejected_without_changes() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let offered = build_sites(&payload);
        let unoffered = (0..crate::model::FARM_CELLS)
            .find(|site| !offered.contains(site))
            .expect("an unoffered cell");
        let err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "build_room", "site": unoffered}),
            })
            .expect_err("an unoffered site must be rejected");
        assert!(err.contains("was not offered"), "{err}");
        assert_eq!(room_count(&game, 0), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 5);
    }

    /// An unknown choice string is rejected without changes.
    #[test]
    fn b087_unknown_choice_is_rejected() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        assert_offer_payload(&tr);
        let err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "build_two_rooms"}),
            })
            .expect_err("an unknown choice must be rejected");
        assert!(err.contains("unsupported B087 choice"), "{err}");
        assert_eq!(room_count(&game, 0), 2);
    }

    /// The headless default takes the first available option in printed order
    /// (build a room before renovate).
    #[test]
    fn b087_headless_default_picks_first_available_option() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 10);
        game.public.players[0].supply.set(Good::Reed, 3);
        game.public.players[0].supply.set(Good::Clay, 4);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(true));
        assert_eq!(payload["can_renovate"], serde_json::json!(true));
        let default = match &tr {
            Transition::Paused(decision) => decision
                .kind
                .default_resolution()
                .expect("B087 has a headless default"),
            _ => unreachable!(),
        };
        match default {
            PendingResolution::Custom { payload } => {
                assert_eq!(payload["choice"], serde_json::json!("build_room"));
                let site = payload["site"].as_u64().expect("default site") as usize;
                game.resolve_pending_and_resume(PendingResolution::Custom { payload })
                    .expect("headless default resolves");
                assert!(matches!(game.public.players[0].farm[site].tile, Tile::Room));
                assert_eq!(room_count(&game, 0), 3);
            }
            other => panic!("expected Custom default, got {other:?}"),
        }
    }

    /// The one-shot headless path resolves the whole Day Laborer action with
    /// no leftover pending decision.
    #[test]
    fn b087_headless_one_shot_apply_builds_a_room_and_completes() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("headless Day Laborer apply");
        assert!(game.pending().is_none(), "no leftover decision");
        assert_eq!(room_count(&game, 0), 3);
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// B087's Web decision type is emitted by the Web layer and answered there,
    /// so a real Web match never stops on 「現在のWeb操作ではこの選択を扱えま
    /// せん」. The engine-side parity check lives in `src/web/tests.rs`.
    #[test]
    fn b087_web_decision_type_is_wired() {
        let wired = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/web/decisions.rs"
        ));
        assert!(
            wired.contains("b087_build_or_renovate"),
            "src/web/decisions.rs must offer and answer the B087 choice"
        );
        assert!(wired.contains("b087_offer") && wired.contains("b087_answer"));
        let html = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/index.html"));
        assert!(
            html.contains("b087_build_or_renovate"),
            "web/index.html must render the B087 choice"
        );
    }
}
