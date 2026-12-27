// B087 日雇い農夫 (Cottager) - per-card definition (Issue #3449).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect, in own words (the verbatim transcription lives only in
// the ledger `card_text` column, AGENTS.md #6): each time the owner uses
// the Day Laborer action space, the owner may build 1 room (paying the
// normal cost) or renovate once at the normal cost. The choice is
// optional: declining costs nothing and builds/renovates nothing.
//
// Cost: none on the card itself, 0 printed points, no prerequisite,
// post_play: played_area. Eligibility per ledger/spec: 2, 3 and 4 players.
//
// Sources checked (2026-12-27; AGENTS.md #3). My own words only; no
// rulebook PDF, card image or card text is added to the repository.
// - In-repo authority: ledger row B087 and data/bga-card-specs/B087.json
//   (review.status `bga_checked`, unresolved_fields [], trigger
//   `on_use_day_laborer`, `optional: true`, `max_rooms: 1`,
//   `must_pay_cost: true`); contract data/bga-card-tests/B087.json
//   (cases B087-build-room, B087-renovate).
// - Unofficial Compendium v4.1 (checked 2026-12-04 per spec): the use is
//   optional and builds exactly 1 room or renovates. This optional
//   reading is also recorded in docs/rule-decisions.md (B087 decision).
//   No conflicting official ruling was found; the printed ledger text is
//   the authority for the room-or-renovate choice and normal costs.
//
// Mechanism: the dedicated `CardEffect::AfterWorkerDayLaborerBuildOrRenovate`
// row gates on the owner using Day Laborer; the handler stamps
// `can_build_room` / `can_renovate` flags (each re-checked against the
// normal payment rules) and pauses on `PendingKind::Custom`
// (payload type `b087_build_or_renovate`). `model::pending_resume`
// applies the chosen build (normal room payment on the chosen site) or
// the chosen renovation (normal renovation payment), mirroring the C138
// day-laborer choice pattern. `none` is the printed decline.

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
        CardEffect, CardKind, CardSet, PostPlayDestination,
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
    }

    /// Per-card wiring: collected exactly once into all_per_card_definitions,
    /// chained into the verified band-A pool (which verified_band_b_cards
    /// consumers also read), and present at every player count.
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

    /// Two-player game with B087 in seat 0's played area. Empty pad cards
    /// keep the hand deal valid without adding another trigger; supplies
    /// start at zero so each test controls affordability. The initial farm
    /// (Player::new) has wood rooms on cells 0 and 5, so cells adjacent to
    /// them are legal room sites.
    fn setup() -> Game {
        let mut definitions = vec![card_definition()];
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
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(ID.into());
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
        let sites: Vec<i64> = payload["build_sites"]
            .as_array()
            .expect("build_sites")
            .iter()
            .map(|v| v.as_i64().expect("site"))
            .collect();
        assert!(!sites.is_empty(), "a legal room site must be offered");
        let site = sites[0] as usize;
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
    }

    /// Contract B087-renovate: with 3 wood and 4 clay the owner renovates
    /// the wood house to clay at the normal renovation cost.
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
    }

    /// Declining (`none`) changes nothing beyond Day Laborer's printed
    /// 2 food: no room, no renovation, no payment.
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

    /// A non-owner using Day Laborer never triggers B087 (the card only
    /// fires for its owner).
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

    /// The headless default takes the first available option in printed
    /// order (build a room before renovate).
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
}