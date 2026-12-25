// E075 石斧 (Stone Axe) - per-card definition (Issue #3326).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use crate::model::{Good, Space};

/// Returns the CardDefinition for E075 石斧 (Stone Axe).
///
/// This is a minor improvement costing one wood and one clay, requiring two
/// occupations, and printing one point. After the owner uses each wood
/// accumulation space (Forest, Copse, or Grove), the owner may return one
/// stone to the general supply and gain three wood. The payment goes to the
/// general supply, not back onto the accumulation space.
///
/// The effect uses the existing `AfterWorkerSpaceReturnOrPlaceExchange`
/// vocabulary with all three spaces in one row. `place_on_space` is false,
/// so the shared optional-decision handler pays the stone to the general
/// supply and gains the listed wood without returning anything to the used
/// space. Spec: data/bga-card-specs/E075.json. Test contract:
/// data/bga-card-tests/E075.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E075".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
        points: 1,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2),
            },
            CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
                card_id: "E075".to_owned(),
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                give_good: Good::Stone,
                give_amount: 1,
                place_on_space: false,
                place_only_if_min_players: None,
                is_extra_good: false,
                gain_goods: vec![(Good::Wood, 3)],
                gain_animal: None,
                gain_bonus_points: 0,
                plow_fields: 0,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_band_a_cards,
        CardEffect, CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};
    use crate::registry::{build_default_registry, EventKind};

    const ID: &str = "E075";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E075.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E075.json"
    ));

    fn config(players: usize, seed: u64, additional: bool) -> Config {
        Config {
            players,
            seed,
            additional_action_space_enabled: additional,
        }
    }

    /// Put E075 in exactly one zone and make its owner the active player.
    /// The card is already in the played area, so this fixture isolates the
    /// after-worker effect from the separate minor-improvement play action.
    fn game_with_e075(cfg: Config, stone: u32) -> Game {
        let players = cfg.players;
        let mut game = Game::with_cards(cfg, card_set_for_game(players, true))
            .expect("valid card game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        let owner = &mut game.public.players[seat];
        owner.played_cards.retain(|id| id != ID);
        owner.played_cards.push(ID.to_owned());
        owner.supply.stone = stone;
        game
    }

    fn apply_space(game: &mut Game, space: Space) -> Transition {
        game.apply_with_decisions(Action {
            space,
            detail: Detail::None,
        })
        .expect("the wood accumulation space use must be legal")
    }

    /// Check the decision payload and accept E075's optional exchange.
    fn confirm_exchange(game: &mut Game, space: Space) {
        let pending = game.pending().expect("E075 must offer its exchange");
        let PendingKind::Custom {
            source_card,
            payload,
            ..
        } = &pending.kind
        else {
            panic!("E075 offers a Custom optional decision, got {:?}", pending.kind);
        };
        assert_eq!(source_card, ID);
        assert_eq!(payload.get("card").and_then(|v| v.as_str()), Some(ID));
        assert_eq!(
            payload.get("action").and_then(|v| v.as_str()),
            Some("space_return_or_place_exchange")
        );
        assert_eq!(
            payload
                .get("space")
                .and_then(|v| serde_json::from_value::<Space>(v.clone()).ok()),
            Some(space)
        );
        assert_eq!(
            payload
                .get("cost_good")
                .and_then(|v| serde_json::from_value::<Good>(v.clone()).ok()),
            Some(Good::Stone)
        );
        assert_eq!(
            payload.get("cost_amount").and_then(|v| v.as_u64()),
            Some(1)
        );
        assert_eq!(
            payload.get("place_on_space").and_then(|v| v.as_bool()),
            Some(false)
        );
        let gain_goods: Vec<(Good, u32)> = payload
            .get("gain_goods")
            .and_then(|v| serde_json::from_value::<Vec<(Good, u32)>>(v.clone()).ok())
            .expect("E075 decision must list its wood gain");
        assert_eq!(gain_goods, vec![(Good::Wood, 3)]);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("the confirmed E075 exchange must resume");
    }

    #[test]
    fn e075_definition_matches_the_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1), (Good::Clay, 1)]);
        assert_eq!(definition.points, 1);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::AfterWorkerSpaceReturnOrPlaceExchange {
                    card_id: "E075".to_owned(),
                    spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                    give_good: Good::Stone,
                    give_amount: 1,
                    place_on_space: false,
                    place_only_if_min_players: None,
                    is_extra_good: false,
                    gain_goods: vec![(Good::Wood, 3)],
                    gain_animal: None,
                    gain_bonus_points: 0,
                    plow_fields: 0,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E075 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "石斧");
        assert_eq!(spec["identity"]["name_en"], "Stone Axe");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([
                { "good": "wood", "amount": 1 },
                { "good": "clay", "amount": 1 }
            ])
        );
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "n": 2 } }])
        );
        assert_eq!(spec["play"]["printed_points"], 1);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["snapshot"], "after_event");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["forest", "copse", "grove"])
        );
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "exchange");
        assert_eq!(step["params"]["give"][0]["good"], "stone");
        assert_eq!(step["params"]["give"][0]["amount"], 1);
        assert_eq!(step["params"]["receive"][0]["good"], "wood");
        assert_eq!(step["params"]["receive"][0]["amount"], 3);

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E075 contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids);
        assert_eq!(
            case_ids,
            vec![
                "E075-use-space-pay-stone",
                "E075-use-space-no-stone",
                "E075-declined"
            ]
        );
        assert_eq!(contract["cases"][0]["expected"]["additional_wood"], 3);
        assert_eq!(contract["cases"][0]["expected"]["stone_delta"], -1);
        assert_eq!(contract["cases"][1]["expected"]["additional_wood"], 0);
        assert_eq!(contract["cases"][2]["expected"]["additional_wood"], 0);
    }

    #[test]
    fn e075_is_collected_and_registered_by_the_per_card_chain() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == ID)
                .count(),
            1
        );

        let registry = build_default_registry().expect("default registry builds");
        let card_id = registry.card_id(ID).expect("E075 has a CardId");
        let card = registry.get_by_external(ID).expect("E075 is registered");
        assert_eq!(card.to_card_definition(), card_definition());
        assert!(registry
            .event_candidates(EventKind::WorkerPlaced)
            .contains(&card_id));
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E075 must join the {players}-player deal pool"
            );
        }
    }

    #[test]
    fn e075_play_requires_two_occupations_and_pays_wood_and_clay() {
        let set = card_set_for_game(2, true);
        let card = set.definition(ID).expect("E075 is in the test set").clone();
        let occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|definition| definition.kind == CardKind::Occupation)
            .take(2)
            .map(|definition| definition.id.clone())
            .collect();
        assert_eq!(occupations.len(), 2);

        let mut player = Player::new(0, 0);
        player.played_cards = occupations[..1].to_vec();
        player.supply.wood = 1;
        player.supply.clay = 1;
        assert!(
            !can_play(&set, &card, &player, 1, 0),
            "one occupation must not satisfy the printed prerequisite"
        );
        player.played_cards.push(occupations[1].clone());
        assert!(can_play(&set, &card, &player, 1, 0));

        let mut hand = vec![ID.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            ID,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("E075 can be played with two occupations and its cost");
        assert!(hand.is_empty());
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.supply.clay, 0);
        assert_eq!(player.card_points, 1);
        assert!(player.played_cards.iter().any(|id| id == ID));
    }

    fn assert_accepted_exchange(players: usize, seed: u64, additional: bool, space: Space) {
        let mut game = game_with_e075(config(players, seed, additional), 1);
        let seat = game.public.active_player;
        let transition = apply_space(&mut game, space);
        assert!(
            matches!(transition, Transition::Paused(_)),
            "E075 must pause after using {space:?}"
        );
        let wood_after_space = game.public.players[seat].supply.wood;
        confirm_exchange(&mut game, space);
        let player = &game.public.players[seat];
        assert_eq!(player.supply.stone, 0, "one stone returns to supply");
        assert_eq!(
            player.supply.wood,
            wood_after_space + 3,
            "the exchange adds exactly three wood"
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn e075_accepts_stone_for_three_wood_on_forest() {
        assert_accepted_exchange(2, 0xA056, false, Space::Forest);
    }

    #[test]
    fn e075_accepts_stone_for_three_wood_on_copse() {
        assert_accepted_exchange(2, 0xA108, true, Space::Copse);
    }

    #[test]
    fn e075_accepts_stone_for_three_wood_on_grove() {
        assert_accepted_exchange(3, 0x5157, false, Space::Grove);
    }

    #[test]
    fn e075_decline_leaves_stone_and_additional_wood_unchanged() {
        let mut game = game_with_e075(config(2, 0xA056, false), 1);
        let seat = game.public.active_player;
        let transition = apply_space(&mut game, Space::Forest);
        assert!(matches!(transition, Transition::Paused(_)));
        let wood_after_space = game.public.players[seat].supply.wood;
        let transition = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({ "confirmed": false }),
            })
            .expect("declining E075 must resume");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(game.public.players[seat].supply.stone, 1);
        assert_eq!(game.public.players[seat].supply.wood, wood_after_space);
        assert!(!game.has_pending());
    }

    #[test]
    fn e075_without_stone_does_not_offer_or_make_the_exchange() {
        let cfg = config(2, 0xA056, false);
        let mut game = game_with_e075(cfg.clone(), 0);
        let mut control = Game::with_cards(cfg, card_set_for_game(2, true))
            .expect("control game must be valid");
        let seat = game.public.active_player;
        assert_eq!(control.public.active_player, seat);

        let transition = apply_space(&mut game, Space::Forest);
        let control_transition = apply_space(&mut control, Space::Forest);
        assert_eq!(transition, Transition::Completed);
        assert_eq!(control_transition, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[seat].supply.wood,
            control.public.players[seat].supply.wood,
            "without stone the normal space payout is unchanged"
        );
        assert_eq!(game.public.players[seat].supply.stone, 0);
    }
}
