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
pub(crate) mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardDefinition,
        CardEffect, CardKind, CardSet, PassiveRule, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, House, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::policy::{DetailPolicy, SimpleDetails};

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
        // B145 is only in the 3+ player pool; its fixture needs 3 players.
        let player_count = if extra.contains(&"B145") { 3 } else { 2 };
        let mut definitions = vec![card_definition()];
        for id in extra {
            if *id == "D081" {
                definitions.push(d081_definition());
            } else {
                definitions.push(
                    crate::cards::default_registry()
                        .get_by_external(id)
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
            players: player_count,
            seed: 87,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(cfg, CardSet { definitions }).expect("B087 fixture game");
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
        // Keep the cached score consistent with the directly moved fixture
        // cards. This fixture is for state transitions, not canonical log
        // replay; real logged games use real_3p_ready below.
        let card_set = game.card_set.clone();
        for player in &mut game.public.players {
            player.card_points = player
                .played_cards
                .iter()
                .filter_map(|id| card_set.definition(id))
                .map(|card| card.points)
                .sum();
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

    /// A setup action that cannot play a card or open another detail choice.
    /// Setup drivers use it so the only interactive decision in the fixture is
    /// the B087 choice under test.
    fn simple_none_action(game: &Game, space: Space) -> Option<Action> {
        let obs = game.observation(game.public.active_player).ok()?;
        let action = SimpleDetails.produce(&obs, space)?;
        if matches!(action.detail, Detail::None) {
            Some(action)
        } else {
            None
        }
    }

    fn setup_simple_action(game: &Game) -> Option<Action> {
        game.legal_spaces()
            .into_iter()
            .filter(|space| *space != Space::DayLaborer && !space.is_card_action_space())
            .find_map(|space| simple_none_action(game, space))
    }

    /// Build a real three-player game from the normal card pools. B087 and the
    /// requested minor improvements are played through the ordinary Lessons /
    /// MeetingPlace actions, and all resources are gathered through logged work
    /// actions. The returned game is ready for player 0 to use Day Laborer with
    /// enough goods for either a normal room or a normal renovation.
    pub(crate) fn real_3p_ready(extras: &[&str]) -> Game {
        let set = card_set_for_game(3, true);
        let mut named = vec!["B087", "D081"];
        named.extend_from_slice(extras);
        assert!(
            named.iter().all(|id| set.definition(id).is_some()),
            "fixture cards must be in the real pools: {named:?}"
        );
        let minors: Vec<String> = named
            .iter()
            .filter(|id| {
                set.definition(id)
                    .is_some_and(|card| card.kind == CardKind::MinorImprovement)
            })
            .map(|id| (*id).to_owned())
            .collect();
        let mut hands = vec![Vec::new(); 3];
        for id in &named {
            hands[0].push((*id).to_owned());
        }
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
            for hand in &mut hands {
                let already = hand
                    .iter()
                    .filter(|id| {
                        set.definition(id)
                            .is_some_and(|card| card.kind == kind)
                    })
                    .count();
                hand.extend(
                    pool.by_ref()
                        .take(7 - already)
                        .map(|card| card.id.clone()),
                );
            }
            assert!(hands.iter().all(|hand| {
                hand.iter()
                    .filter(|id| {
                        set.definition(id)
                            .is_some_and(|card| card.kind == kind)
                    })
                    .count()
                    == 7
            }));
        }
        (1..=64)
            .find_map(|seed| {
                let config = Config {
                    players: 3,
                    seed,
                    additional_action_space_enabled: false,
                };
                let mut game = Game::with_cards_and_hands_with_start_player(
                    config,
                    set.clone(),
                    hands.clone(),
                    0,
                )
                .ok()?;
                for _ in 0..90 {
                    let ready = {
                        let player = &game.public.players[0];
                        player.played_cards.iter().any(|id| id == "B087")
                            && minors.iter().all(|id| {
                                player.played_cards.iter().any(|played| played == id)
                            })
                            && player.supply.wood >= 5
                            && player.supply.clay >= 2
                            && player.supply.reed >= 2
                            && game.public.active_player == 0
                            // Assert placement counters before round cleanup resets them.
                            && game.public.workers_placed[0] + 1 < game.public.work_quota[0]
                            && game.legal_spaces().contains(&Space::DayLaborer)
                    };
                    if ready {
                        return Some(game);
                    }
                    let seat = game.public.active_player;
                    let legal = game.legal_spaces();
                    let action = if seat == 0 {
                        let player = &game.public.players[0];
                        let b087_played = player.played_cards.iter().any(|id| id == "B087");
                        let next_minor = minors.iter().find(|id| {
                            !player.played_cards.iter().any(|played| played == *id)
                        });
                        let b145_played = player.played_cards.iter().any(|id| id == "B145");
                        let needs_b145 = minors.iter().any(|id| id == "B145");
                        let play = if !b087_played && legal.contains(&Space::Lessons) {
                            Some(Action {
                                space: Space::Lessons,
                                detail: Detail::PlayOccupation {
                                    card_id: "B087".to_owned(),
                                },
                            })
                        } else if !b145_played && needs_b145 && legal.contains(&Space::Lessons) {
                            Some(Action {
                                space: Space::Lessons,
                                detail: Detail::PlayOccupation {
                                    card_id: "B145".to_owned(),
                                },
                            })
                        } else if let Some(card_id) = next_minor {
                            if legal.contains(&Space::MeetingPlace)
                                && player.supply.wood >= 1
                            {
                                Some(Action {
                                    space: Space::MeetingPlace,
                                    detail: Detail::PlayMinor {
                                        card_id: card_id.clone(),
                                    },
                                })
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        play.or_else(|| {
                            let player = &game.public.players[0];
                            let space = if player.supply.wood < 5 {
                                [Space::Copse, Space::Grove, Space::Forest]
                                    .into_iter()
                                    .find(|space| legal.contains(space))
                            } else if player.supply.clay < 2
                                && legal.contains(&Space::ClayPit)
                            {
                                Some(Space::ClayPit)
                            } else if player.supply.reed < 2
                                && legal.contains(&Space::ReedBank)
                            {
                                Some(Space::ReedBank)
                            } else {
                                None
                            };
                            space.and_then(|space| simple_none_action(&game, space))
                        })
                    } else {
                        None
                    };
                    let action = match action {
                        Some(action) => action,
                        None => setup_simple_action(&game)?,
                    };
                    game.apply(action).ok()?;
                    if game.pending().is_some() {
                        return None;
                    }
                }
                None
            })
            .expect("a real three-player B087 fixture")
    }

    /// Save/load and recorded-log replay must both preserve the complete public
    /// state for a real B087 action, including its pending resolutions.
    fn assert_real_replay(game: &Game) {
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            game.log.initial_hands.clone(),
            game.log.initial_start_player_override,
            &game.log.events,
        )
        .expect("recorded B087 game replays");
        assert_eq!(replay.state_hash(), game.state_hash());
        assert_eq!(replay.public, game.public);
        let saved = game.save_json().expect("save");
        let loaded = Game::load_json(&saved).expect("load");
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.public, game.public);
    }

    /// B145 wood-for-reed: wood house, 2 rooms, wood 6, reed 0. Ordinary
    /// payment is unaffordable, but B145 lets the owner choose wood payment
    /// for the one room instead of being forced to ordinary-only.
    #[test]
    fn b087_build_room_b145_wood_substitution_is_owner_choice() {
        let mut game = setup_with(&["B145"]);
        game.public.players[0].supply.set(Good::Wood, 6);
        game.public.players[0].supply.set(Good::Reed, 0);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(true));
        let pays: Vec<&str> = payload["build_payments"].as_array().expect("build_payments").iter().filter_map(|v| v.as_str()).collect();
        assert!(pays.contains(&"wood"), "B145 wood payment must be offered: {pays:?}");
        assert!(!pays.contains(&"ordinary"), "ordinary unaffordable here: {pays:?}");
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site, "payment": "wood"}),
        }).expect("B145 wood build resolves");
        let player = &game.public.players[0];
        assert_eq!(room_count(&game, 0), 3, "exactly one room");
        assert_eq!(player.supply.get(Good::Wood), 0, "5 room wood + 1 substitute wood paid");
        assert_eq!(player.supply.get(Good::Reed), 0);
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Both payments affordable: owner may choose ordinary (keeps wood).
    #[test]
    fn b087_build_room_both_payments_choosable() {
        let mut game = setup_with(&["B145"]);
        game.public.players[0].supply.set(Good::Wood, 10);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let pays: Vec<&str> = payload["build_payments"].as_array().expect("build_payments").iter().filter_map(|v| v.as_str()).collect();
        assert!(pays.contains(&"ordinary") && pays.contains(&"wood"), "{pays:?}");
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site, "payment": "ordinary"}),
        }).expect("ordinary build resolves");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 5);
        assert_eq!(game.public.players[0].supply.get(Good::Reed), 0);
        assert_eq!(room_count(&game, 0), 3);
    }

    /// B145 renovation substitute: wood house 2 rooms, brick 2, reed 0.
    /// Ordinary renovation needs 1 reed; B145 wood-for-reed is choosable.
    #[test]
    fn b087_renovate_b145_wood_substitution_is_owner_choice() {
        let mut game = setup_with(&["B145"]);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Reed, 0);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_renovate"], serde_json::json!(true));
        let pays: Vec<&str> = payload["renovate_payments"].as_array().expect("renovate_payments").iter().filter_map(|v| v.as_str()).collect();
        assert!(pays.contains(&"wood"), "{pays:?}");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "renovate", "payment": "wood"}),
        }).expect("B145 wood renovation resolves");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.get(Good::Wood), 0, "1 substitute wood paid");
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(game.public.workers_placed[0], 1);
    }

    /// Unoffered payment is rejected atomically.
    #[test]
    fn b087_unoffered_payment_rejected_atomically() {
        let mut game = setup_with(&["B145"]);
        game.public.players[0].supply.set(Good::Wood, 6);
        game.public.players[0].supply.set(Good::Reed, 0);
        let tr = use_day_laborer(&mut game);
        assert_offer_payload(&tr);
        let before = game.save_json().expect("save");
        let site = build_sites(&assert_offer_payload(&tr).clone())[0];
        let err = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site, "payment": "ordinary"}),
        }).expect_err("unoffered ordinary payment must be rejected");
        assert!(err.contains("not offered"), "{err}");
        assert_eq!(game.save_json().expect("save"), before);
        assert_eq!(room_count(&game, 0), 2);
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
        let pays: Vec<&str> = payload["build_payments"]
            .as_array()
            .expect("build_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(pays, ["ordinary"], "E123 ordinary payment is not B145 wood: {pays:?}");
        assert!(payload["build_options"]
            .as_array()
            .expect("build_options")
            .iter()
            .all(|option| option["payment"] != "wood"));
        let site = build_sites(&payload)[0];
        let before_refusal = game.save_json().expect("save before refusal");
        let error = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "build_room", "site": site, "payment": "wood"}),
            })
            .expect_err("wood must be refused without B145");
        assert!(error.contains("not offered"), "{error}");
        assert_eq!(game.save_json().expect("save after refusal"), before_refusal);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site}),
        })
        .expect("E123-funded build resolves");
        assert_eq!(room_count(&game, 0), 3);
        assert!(game.public.card_stacks.get(&key).is_none());
    }

    /// B145+E123: the wood choice must pay the substituted cost, not the
    /// ordinary cost from the pile. Five stack wood pay the room material and
    /// one personal wood pays the reed replacement; the stack's reed remains.
    #[test]
    fn b087_build_room_e123_b145_wood_pays_substituted_cost() {
        let mut game = setup_with(&["B145", "E123"]);
        let key = crate::card_stack::CardStackKey {
            player: 0,
            card_id: "E123".into(),
        };
        use crate::card_stack::CardStackToken::Good as StackGood;
        game.public.players[0].supply.set(Good::Wood, 6);
        game.public.players[0].supply.set(Good::Reed, 0);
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
        let pays: Vec<&str> = payload["build_payments"]
            .as_array()
            .expect("build_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(pays.contains(&"ordinary") && pays.contains(&"wood"), "{pays:?}");
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "build_room", "site": site, "payment": "wood"}),
        })
        .expect("substituted E123/B145 build resolves");
        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Wood), 5, "only the replacement wood comes from supply");
        assert_eq!(player.supply.get(Good::Reed), 0);
        assert_eq!(room_count(&game, 0), 3);
        let stack = game.public.card_stacks.get(&key).expect("unspent stack reed");
        assert_eq!(stack.items, vec![StackGood(Good::Reed), StackGood(Good::Reed)]);
    }

    /// Renovation has the same contract: with both ordinary and substituted
    /// payments affordable, choosing wood leaves personal reed untouched and
    /// consumes the pile's wood instead of silently paying ordinary reed.
    #[test]
    fn b087_renovate_e123_b145_wood_pays_substituted_cost() {
        let mut game = setup_with(&["B145", "E123"]);
        let key = crate::card_stack::CardStackKey {
            player: 0,
            card_id: "E123".into(),
        };
        use crate::card_stack::CardStackToken::Good as StackGood;
        game.public.players[0].supply.set(Good::Reed, 1);
        game.public.card_stacks.insert(
            key.clone(),
            crate::card_stack::CardStack::new_stack(vec![
                StackGood(Good::Reed),
                StackGood(Good::Wood),
                StackGood(Good::Clay),
                StackGood(Good::Clay),
            ]),
        );
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_renovate"], serde_json::json!(true));
        let pays: Vec<&str> = payload["renovate_payments"]
            .as_array()
            .expect("renovate_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(pays.contains(&"ordinary") && pays.contains(&"wood"), "{pays:?}");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "renovate", "payment": "wood"}),
        })
        .expect("substituted E123/B145 renovation resolves");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.get(Good::Reed), 1, "the ordinary reed payment was not made");
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(player.supply.get(Good::Wood), 0);
        let stack = game.public.card_stacks.get(&key).expect("unspent stack reed");
        assert_eq!(stack.items, vec![StackGood(Good::Reed)]);
        assert!(game.pending().is_none());
    }

    /// A123's optional substitution must not be silently relabeled as the
    /// ordinary payment when the ordinary clay cost is unaffordable.
    #[test]
    fn b087_a123_room_payment_is_explicit_not_ordinary() {
        let mut game = setup_with(&["A123"]);
        game.public.players[0].house = House::Clay;
        game.public.players[0].frame_builder_substitution = true;
        game.public.players[0].supply.set(Good::Clay, 3);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let pays: Vec<&str> = payload["build_payments"]
            .as_array()
            .expect("build_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(pays, ["frame_builder"], "{pays:?}");
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"frame_builder"}),
        })
        .expect("explicit A123 room payment resolves");
        let player = &game.public.players[0];
        assert_eq!(room_count(&game, 0), 3);
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(player.supply.get(Good::Wood), 0);
        assert_eq!(player.supply.get(Good::Reed), 0);
    }

    /// A123 renovation uses its own explicit choice too; ordinary payment must
    /// not silently fall back to 1 wood in place of 2 clay.
    #[test]
    fn b087_a123_renovation_payment_is_explicit_not_ordinary() {
        let mut game = setup_with(&["A123"]);
        game.public.players[0].frame_builder_substitution = true;
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Reed, 1);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let pays: Vec<&str> = payload["renovate_payments"]
            .as_array()
            .expect("renovate_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(pays, ["frame_builder"], "{pays:?}");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"renovate","payment":"frame_builder"}),
        })
        .expect("explicit A123 renovation resolves");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.get(Good::Wood), 0);
        assert_eq!(player.supply.get(Good::Reed), 0);
    }

    /// Ordinary, B145 and A123 renovation payments have different observable
    /// costs and must remain separately choosable.
    #[test]
    fn b087_a123_and_b145_renovation_payments_stay_distinct() {
        let mut game = setup_with(&["A123", "B145"]);
        game.public.players[0].frame_builder_substitution = true;
        game.public.players[0].supply.set(Good::Wood, 2);
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Reed, 1);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let pays: Vec<&str> = payload["renovate_payments"]
            .as_array()
            .expect("renovate_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(pays, ["ordinary", "wood", "frame_builder"], "{pays:?}");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"renovate","payment":"frame_builder"}),
        })
        .expect("A123 choice resolves without consuming the B145/ordinary payment");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.get(Good::Clay), 2, "A123 replaces the 2 clay");
        assert_eq!(player.supply.get(Good::Wood), 1);
        assert_eq!(player.supply.get(Good::Reed), 0);
    }

    /// D015 has a separate printed room-payment bundle. It must not disappear
    /// into the ordinary choice or be hidden by an automatic fallback.
    #[test]
    fn b087_d015_room_payment_is_explicit_not_ordinary() {
        let mut game = setup_with(&["D015"]);
        game.public.players[0].house = House::Clay;
        game.public.players[0].supply.set(Good::Clay, 2);
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Reed, 1);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let pays: Vec<&str> = payload["build_payments"]
            .as_array()
            .expect("build_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert_eq!(pays, ["clay_supports"], "{pays:?}");
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"clay_supports"}),
        })
        .expect("explicit D015 room payment resolves");
        let player = &game.public.players[0];
        assert_eq!(room_count(&game, 0), 3);
        assert_eq!(player.supply.get(Good::Clay), 0);
        assert_eq!(player.supply.get(Good::Wood), 0);
        assert_eq!(player.supply.get(Good::Reed), 0);
    }

    /// A123 and E123 are independent optional choices: the pile can pay the
    /// substituted cost without making the ordinary payment affordable.
    #[test]
    fn b087_a123_room_payment_can_use_e123_stack() {
        let mut game = setup_with(&["A123", "E123"]);
        let key = crate::card_stack::CardStackKey {
            player: 0,
            card_id: "E123".into(),
        };
        use crate::card_stack::CardStackToken::Good as StackGood;
        game.public.players[0].house = House::Clay;
        game.public.players[0].frame_builder_substitution = true;
        game.public.card_stacks.insert(
            key.clone(),
            crate::card_stack::CardStack::new_stack(vec![
                StackGood(Good::Reed),
                StackGood(Good::Reed),
                StackGood(Good::Wood),
                StackGood(Good::Clay),
                StackGood(Good::Clay),
                StackGood(Good::Clay),
            ]),
        );
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["build_payments"], serde_json::json!(["frame_builder"]));
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"frame_builder"}),
        })
        .expect("A123 payment funded by E123 resolves");
        assert_eq!(room_count(&game, 0), 3);
        assert!(game.public.card_stacks.get(&key).is_none());
    }

    /// The renovation path uses the same explicit A123 cost, including when
    /// E123 supplies both the replacement wood and the reed.
    #[test]
    fn b087_a123_renovation_payment_can_use_e123_stack() {
        let mut game = setup_with(&["A123", "E123"]);
        let key = crate::card_stack::CardStackKey {
            player: 0,
            card_id: "E123".into(),
        };
        use crate::card_stack::CardStackToken::Good as StackGood;
        game.public.players[0].frame_builder_substitution = true;
        game.public.card_stacks.insert(
            key.clone(),
            crate::card_stack::CardStack::new_stack(vec![
                StackGood(Good::Reed),
                StackGood(Good::Wood),
            ]),
        );
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["renovate_payments"], serde_json::json!(["frame_builder"]));
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"renovate","payment":"frame_builder"}),
        })
        .expect("A123 renovation funded by E123 resolves");
        assert_eq!(game.public.players[0].house, House::Clay);
        assert!(game.public.card_stacks.get(&key).is_none());
    }

    /// D015's printed bundle is also a payment choice, not a reason to disable
    /// E123's consecutive top-down resources.
    #[test]
    fn b087_d015_room_payment_can_use_e123_stack() {
        let mut game = setup_with(&["D015", "E123"]);
        let key = crate::card_stack::CardStackKey {
            player: 0,
            card_id: "E123".into(),
        };
        use crate::card_stack::CardStackToken::Good as StackGood;
        game.public.players[0].house = House::Clay;
        game.public.card_stacks.insert(
            key.clone(),
            crate::card_stack::CardStack::new_stack(vec![
                StackGood(Good::Reed),
                StackGood(Good::Wood),
                StackGood(Good::Clay),
                StackGood(Good::Clay),
            ]),
        );
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["build_payments"], serde_json::json!(["clay_supports"]));
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"clay_supports"}),
        })
        .expect("D015 payment funded by E123 resolves");
        assert_eq!(room_count(&game, 0), 3);
        assert!(game.public.card_stacks.get(&key).is_none());
    }

    /// B087's build is resolved in the after-worker phase. B111's room reward
    /// belongs to the common post-resolution dispatcher and must fire once.
    #[test]
    fn b087_build_room_awards_b111_exactly_once() {
        let mut game = setup_with(&["B111"]);
        game.public.players[0].house = House::Clay;
        game.public.players[0].supply.set(Good::Clay, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        // Day Laborer's own 2-food income is not part of B111's reward.
        let before_food = game.public.players[0].supply.food;
        let before_points = game.public.players[0].bonus_points;
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"ordinary"}),
        })
        .expect("B087 clay-room build resolves");
        assert_eq!(game.public.players[0].supply.food, before_food + 2);
        assert_eq!(game.public.players[0].bonus_points, before_points + 1);
    }

    /// E049 likewise observes the wooden room built by B087 exactly once.
    #[test]
    fn b087_build_room_awards_e049_exactly_once() {
        let mut game = setup_with(&["E049"]);
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        // Exclude Day Laborer's own 2-food income from the exactly-once check.
        let before_food = game.public.players[0].supply.food;
        let site = build_sites(&payload)[0];
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"ordinary"}),
        })
        .expect("B087 wooden-room build resolves");
        assert_eq!(game.public.players[0].supply.food, before_food + 1);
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

    /// A missing choice is not an implicit decline: malformed answers fail
    /// closed and leave the pending decision and every resource untouched.
    #[test]
    fn b087_missing_choice_is_rejected_atomically() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        let tr = use_day_laborer(&mut game);
        assert_offer_payload(&tr);
        let before = game.save_json().expect("save before missing choice");
        let error = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({}),
            })
            .expect_err("a missing choice must not decline implicitly");
        assert!(error.contains("choice is required"), "{error}");
        assert_eq!(game.save_json().expect("save after missing choice"), before);
        assert!(game.pending().is_some());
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

    /// Every offered room site must pass the same paid-room probe used at
    /// resolution, and every legal site that can actually be paid for must be
    /// offered. This guards against offering a legal but unaffordable cell (or
    /// dropping an affordable later cell because the first one failed).
    #[test]
    fn b087_offers_exactly_the_legal_affordable_room_sites() {
        let mut game = setup();
        game.public.players[0].supply.set(Good::Wood, 5);
        game.public.players[0].supply.set(Good::Reed, 2);
        game.public.players[0].supply.set(Good::Clay, 4);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let offered = build_sites(&payload);
        let mut expected = Vec::new();
        for site in crate::engine::room_build_candidates(&game.public.players[0]) {
            if !crate::engine::room_build_site_available(&game.public.players[0], site) {
                continue;
            }
            let mut projected = game.public.players[0].clone();
            let mut stacks = game.public.card_stacks.clone();
            if crate::engine::build_room_paid_at_round_preference_with_e123_stack(
                &mut projected,
                site,
                None,
                Some(game.public.round),
                false,
                &mut stacks,
            )
            .is_ok()
            {
                expected.push(site);
            }
        }
        assert_eq!(offered, expected);
        assert!(!offered.is_empty());
    }

    /// Real three-player pools, real card plays and logged resource gathering:
    /// build, renovate and decline all commit the Day Laborer worker exactly
    /// once, and both save/load and recorded-log replay preserve the result.
    #[test]
    fn b087_real_three_player_choices_commit_once_and_replay() {
        let mut game = real_3p_ready(&[]);
        assert_eq!(game.public.players[0].house, House::Wood);
        assert!(
            game.public.players[0].renovation_reed_discount >= 1,
            "D081 was played through the engine and installed its discount"
        );
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        assert_eq!(payload["can_build_room"], serde_json::json!(true));
        assert_eq!(payload["can_renovate"], serde_json::json!(true));
        let sites = build_sites(&payload);
        assert!(!sites.is_empty());
        let paused = game.clone();

        let mut build = paused.clone();
        let rooms = room_count(&build, 0);
        let workers = build.public.workers_placed[0];
        let site = sites[0];
        let transition = build
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice":"build_room","site":site}),
            })
            .expect("real three-player room build resolves");
        assert!(matches!(transition, Transition::Completed), "{transition:?}");
        assert_eq!(room_count(&build, 0), rooms + 1);
        assert!(matches!(build.public.players[0].farm[site].tile, Tile::Room));
        assert_eq!(build.public.workers_placed[0], workers + 1);
        assert!(build.public.used.contains(&Space::DayLaborer));
        assert!(build.pending().is_none());
        assert_real_replay(&build);

        let mut renovate = paused.clone();
        let stone = renovate.public.players[0].supply.stone;
        let workers = renovate.public.workers_placed[0];
        let transition = renovate
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice":"renovate"}),
            })
            .expect("real three-player renovation resolves");
        assert!(matches!(transition, Transition::Completed), "{transition:?}");
        assert_eq!(renovate.public.players[0].house, House::Clay);
        assert_eq!(
            renovate.public.players[0].supply.stone,
            stone + 1,
            "D081 fires exactly once"
        );
        assert_eq!(renovate.public.workers_placed[0], workers + 1);
        assert!(renovate.public.used.contains(&Space::DayLaborer));
        assert!(renovate.pending().is_none());
        assert_real_replay(&renovate);

        let mut decline = paused.clone();
        let rooms = room_count(&decline, 0);
        let workers = decline.public.workers_placed[0];
        let transition = decline
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice":"none"}),
            })
            .expect("real three-player decline resolves");
        assert!(matches!(transition, Transition::Completed), "{transition:?}");
        assert_eq!(decline.public.players[0].house, House::Wood);
        assert_eq!(room_count(&decline, 0), rooms);
        assert_eq!(decline.public.workers_placed[0], workers + 1);
        assert!(decline.pending().is_none());
        assert_real_replay(&decline);

        let mut invalid = paused.clone();
        let unoffered = (0..crate::model::FARM_CELLS)
            .find(|site| !sites.contains(site))
            .expect("an unoffered cell");
        let before = invalid.save_json().expect("save before invalid answer");
        let error = invalid
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice":"build_room","site":unoffered}),
            })
            .expect_err("an unoffered real-game site is rejected");
        assert!(error.contains("was not offered"), "{error}");
        assert_eq!(invalid.save_json().expect("save"), before);
    }

    /// A real renovation with D081, A037 and B016 pauses for trigger ordering,
    /// the optional exchange and the optional stable. Every nested answer must
    /// resume the Day Laborer parent exactly once, without repeating D081.
    #[test]
    fn b087_real_renovation_nested_pauses_resume_parent_once_and_replay() {
        let mut game = real_3p_ready(&["A037", "B016"]);
        let tr = use_day_laborer(&mut game);
        assert_offer_payload(&tr);
        let before = game.public.players[0].clone();
        let workers = game.public.workers_placed[0];
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice":"renovate"}),
            })
            .expect("renovation starts the canonical phases");
        assert!(
            matches!(transition, Transition::Paused(_)),
            "D081/A037/B016 must pause the renovation chain, got {transition:?}"
        );
        let mut orders = 0;
        let mut exchanges = 0;
        let mut stables = 0;
        while let Some(pending) = game.pending().cloned() {
            // Each nested decision must survive the canonical save format.
            let saved = game.save_json().expect("nested save");
            game = Game::load_json(&saved).expect("nested load");
            let answer = match pending.kind {
                PendingKind::ChooseTriggerOrder { triggers, .. } => {
                    orders += 1;
                    PendingResolution::ChooseTriggerOrder {
                        chosen_order: (0..triggers.len()).collect(),
                    }
                }
                PendingKind::RenovationExchange { .. } => {
                    exchanges += 1;
                    PendingResolution::RenovationExchange { confirmed: true }
                }
                PendingKind::AfterRenovationBuildStable { .. } => {
                    stables += 1;
                    PendingResolution::AfterRenovationBuildStable { cell: Some(2) }
                }
                other => panic!("unexpected nested B087 decision: {other:?}"),
            };
            game.resolve_pending_and_resume(answer)
                .expect("nested renovation resolution");
        }
        assert_eq!(orders, 1, "one renovation trigger-order choice");
        assert_eq!(exchanges, 1, "A037 fires exactly once");
        assert_eq!(stables, 1, "B016 fires exactly once");
        let player = &game.public.players[0];
        assert_eq!(player.house, House::Clay);
        assert_eq!(player.supply.stone, before.supply.stone + 1);
        assert_eq!(player.supply.grain, before.supply.grain + 1);
        assert_eq!(player.bonus_points, before.bonus_points + 1);
        assert_eq!(player.supply.wood, before.supply.wood - 1);
        assert!(player.farm[2].stable);
        assert_eq!(game.public.workers_placed[0], workers + 1);
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert!(game.pending().is_none());
        assert_real_replay(&game);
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

    /// The real 3P pool excludes B145 for this fixture, so verify ordinary
    /// payment only and that an unowned wood payment is rejected atomically.
    /// B145 ownership and owner-chosen wood payment are covered by the
    /// substituted 3P fixture tests above (`setup_with(&["B145"])`).
    #[test]
    fn b087_real_3p_without_b145_rejects_wood_payment_atomically() {
        let mut game = real_3p_ready(&[]);
        let tr = use_day_laborer(&mut game);
        let payload = assert_offer_payload(&tr).clone();
        let pays: Vec<&str> = payload["build_payments"]
            .as_array()
            .expect("build_payments")
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(pays.contains(&"ordinary"), "{pays:?}");
        assert!(!pays.contains(&"wood"), "{pays:?}");
        let before = game.save_json().expect("save");
        let site = build_sites(&payload)[0];
        let err = game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice":"build_room","site":site,"payment":"wood"}),
        }).expect_err("unoffered wood payment must be rejected");
        assert!(err.contains("not offered"), "{err}");
        assert_eq!(game.save_json().expect("save"), before);
    }
}
