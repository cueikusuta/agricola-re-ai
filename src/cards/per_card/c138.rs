// C138 家畜餌やり (Animal Feeder) - per-card definition (Issue #3604).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   アクションスペース「日雇い労働者」で、羊1か小麦のどちらかも選んで得る
//   ことができる。もしくは、食料1を払って猪を購入するか、食料2を払って牛1
//   を購入することができる。
// On the Day Laborer space the owner chooses one of: gain 1 sheep, gain 1
// grain, pay 1 food for 1 wild boar, or pay 2 food for 1 cattle. The two
// purchases require the animal to fit on the farm (spec requires_capacity).
//
// Cost: none, printed points 0, post_play.destination `played_area`. Spec
// eligibility is 3+ players (2 = no, 3 = yes, 4 = yes), encoded as the
// whole-card `Prerequisite { MinimumPlayers(3) }` guard like B147.
//
// Sources checked (2026-12-26; AGENTS.md #3). My own words only; no rulebook
// PDF, card image or card text is added to the repository or the PR.
// - In-repo authority: ledger row C138 and data/bga-card-specs/C138.json
//   (review.status `bga_checked`, unresolved_fields [], trigger
//   `on_use_day_laborer`, one exclusive choice with 4 options; test_case_ids
//   C138-sheep / C138-grain / C138-buy-boar / C138-buy-cattle /
//   C138-not-triggered, matching data/bga-card-tests/C138.json).
// - Official 2016 revised Lookout rules: the Day Laborer space is a
//   non-accumulating space that grants 2 food; card effects that add an
//   option to a space action resolve as part of that action. The card is a
//   Consul Dirigens C-deck card (`base_2016 = no`) with no card-specific
//   official ruling recorded beyond the printed text.
// - Unofficial: BGA Japanese card wiki https://agricola.cloudfree.jp/?p=2951
//   (recorded in the spec references, checked 2026-11-14) agrees with the
//   ledger card_text; nothing is inferred beyond the printed options.
//
// Mechanism: one `CardEffect::AfterWorkerDayLaborerChoice` row gates on
// EventKind::WorkerPlaced with Space::DayLaborer and resolves in
// `handle_after_worker_day_laborer_choice` (src/card_events/worker.rs),
// which stamps the currently legal options (`can_sheep`, `can_grain`,
// `can_boar`, `can_cattle`) into a Custom pending decision (payload type
// `day_laborer_choice`). `model::pending_resume::apply_c138_day_laborer_choice`
// applies the owner's answer; the headless one-shot default takes the first
// available option in printed order (pending.rs).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains for
// C-prefixed ids, so C138 reaches the default registry and
// `card_set_for_game(3/4, true)` without a second definition site.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};

/// Returns the CardDefinition for C138 家畜餌やり (Animal Feeder).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C138".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterWorkerDayLaborerChoice {
                sheep_amount: 1,
                grain_amount: 1,
                boar_food: 1,
                cattle_food: 2,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardDefinition,
        CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "C138";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C138.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C138.json"
    ));

    /// Definition parity with the printed card, the spec and the test
    /// contract: occupation, no cost, 0 points, played_area, MinimumPlayers(3),
    /// and the single Day Laborer choice row.
    #[test]
    fn c138_definition_matches_the_printed_card_and_contract() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C138 contract JSON");
        assert_eq!(contract["card_id"], ID);
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(
            ids,
            vec![
                "C138-sheep",
                "C138-grain",
                "C138-buy-boar",
                "C138-buy-cattle",
                "C138-not-triggered"
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C138 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "家畜餌やり");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_use_day_laborer");
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        let options = effect["steps"][0]["params"]["options"]
            .as_array()
            .expect("options");
        assert_eq!(options.len(), 4);
        assert_eq!(options[0]["good"], "sheep");
        assert_eq!(options[1]["good"], "grain");
        assert_eq!(options[2]["receive"][0]["good"], "boar");
        assert_eq!(options[2]["give"][0]["amount"], 1);
        assert_eq!(options[3]["receive"][0]["good"], "cattle");
        assert_eq!(options[3]["give"][0]["amount"], 2);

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
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerDayLaborerChoice {
                    sheep_amount: 1,
                    grain_amount: 1,
                    boar_food: 1,
                    cattle_food: 2,
                },
            ]
        );
    }

    /// Per-card wiring: collected exactly once into all_per_card_definitions,
    /// chained into verified_band_c_cards, and dealt at 3/4 players but not 2.
    #[test]
    fn c138_is_collected_once_and_only_pooled_at_three_plus_players() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1, "collected exactly once");
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_c_cards().iter().any(|card| card.id == ID),
            "C138 must be chained into verified_band_c_cards"
        );
        assert!(card_set_for_game(3, true).definition(ID).is_some());
        assert!(card_set_for_game(4, true).definition(ID).is_some());
        assert!(
            card_set_for_game(2, true).definition(ID).is_none(),
            "eligibility 2:no keeps C138 out of the two-player pool"
        );
        let registry = crate::cards::default_registry();
        let entry = registry
            .get_by_external(ID)
            .expect("C138 must be catalogued in the default registry");
        assert_eq!(entry.to_card_definition(), card_definition());
    }

    /// Four-player game with C138 in seat 0's played area. Empty pad cards
    /// keep the hand deal valid without adding another trigger; food starts
    /// at zero so each test controls affordability.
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
            players: 4,
            seed: 138,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(cfg, CardSet { definitions }).expect("4p C138 game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(ID.into());
        for player in &mut game.public.players {
            player.supply.food = 0;
        }
        game
    }

    fn use_day_laborer(game: &mut Game) -> Transition {
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        game.apply_with_decisions(action)
            .unwrap_or_else(|e| panic!("Day Laborer must be legal: {e}"))
    }

    fn assert_choice_payload(tr: &Transition) -> &serde_json::Value {
        let Transition::Paused(decision) = tr else {
            panic!("expected the C138 choice decision, got {tr:?}");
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
        assert_eq!(payload["type"], serde_json::json!("day_laborer_choice"));
        payload
    }

    /// Contract C138-sheep: the free sheep option adds one sheep; the
    /// headless default picks the first available printed option (sheep).
    #[test]
    fn c138_sheep_choice_gains_one_sheep_and_headless_default_picks_sheep() {
        let mut game = setup();
        let tr = use_day_laborer(&mut game);
        let payload = assert_choice_payload(&tr);
        assert_eq!(payload["can_sheep"], serde_json::json!(true));
        assert_eq!(payload["can_grain"], serde_json::json!(true));
        assert_eq!(payload["can_boar"], serde_json::json!(true));
        assert_eq!(payload["can_cattle"], serde_json::json!(true));
        let default = match &tr {
            Transition::Paused(decision) => decision
                .kind
                .default_resolution()
                .expect("C138 has a headless default"),
            _ => unreachable!(),
        };
        match default {
            PendingResolution::Custom { payload } => {
                assert_eq!(payload["choice"], serde_json::json!("sheep"));
            }
            other => panic!("expected Custom default, got {other:?}"),
        }
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "sheep"}),
        })
        .expect("sheep choice resolves");
        let player = &game.public.players[0];
        assert_eq!(player.pet, Some(Animal::Sheep));
        assert_eq!(player.animal_count(Animal::Sheep), 1);
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.supply.food, 2, "Day Laborer's 2 food is untouched");
    }

    /// Contract C138-grain: the free grain option adds one grain and no animal.
    #[test]
    fn c138_grain_choice_gains_one_grain() {
        let mut game = setup();
        let tr = use_day_laborer(&mut game);
        assert_choice_payload(&tr);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "grain"}),
        })
        .expect("grain choice resolves");
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 1);
        assert_eq!(player.pet, None);
        assert_eq!(player.supply.food, 2);
    }

    /// Contract C138-buy-boar: paying 1 food buys one boar (placed on the
    /// empty pet slot) out of Day Laborer's 2 food.
    #[test]
    fn c138_buy_boar_pays_one_food_and_places_boar() {
        let mut game = setup();
        let tr = use_day_laborer(&mut game);
        assert_choice_payload(&tr);
        assert_eq!(game.public.players[0].supply.food, 2);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "buy_boar"}),
        })
        .expect("boar purchase resolves");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 1);
        assert_eq!(player.pet, Some(Animal::Boar));
        assert_eq!(player.animal_count(Animal::Boar), 1);
    }

    /// Contract C138-buy-cattle: paying 2 food buys one cattle out of Day
    /// Laborer's 2 food, leaving no food.
    #[test]
    fn c138_buy_cattle_pays_two_food_and_places_cattle() {
        let mut game = setup();
        let tr = use_day_laborer(&mut game);
        assert_choice_payload(&tr);
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "buy_cattle"}),
        })
        .expect("cattle purchase resolves");
        let player = &game.public.players[0];
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.pet, Some(Animal::Cattle));
        assert_eq!(player.animal_count(Animal::Cattle), 1);
    }

    /// Contract C138-not-triggered: using a different space never offers the
    /// choice and changes nothing in the grain/sheep supplies.
    #[test]
    fn c138_not_triggered_on_other_space() {
        let mut game = setup();
        let action = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        let tr = game
            .apply_with_decisions(action)
            .expect("Forest must be legal");
        assert!(matches!(tr, Transition::Completed), "got {tr:?}");
        let player = &game.public.players[0];
        assert_eq!(player.supply.grain, 0);
        assert_eq!(player.pet, None);
        assert_eq!(player.animal_count(Animal::Sheep), 0);
        assert_eq!(player.animal_count(Animal::Boar), 0);
        assert_eq!(player.animal_count(Animal::Cattle), 0);
    }

    /// A choice that was not offered (unknown string) is rejected without
    /// changing the farm or supplies.
    #[test]
    fn c138_unknown_choice_is_rejected_without_changes() {
        let mut game = setup();
        let tr = use_day_laborer(&mut game);
        assert_choice_payload(&tr);
        let err = game
            .resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"choice": "buy_sheep"}),
            })
            .expect_err("unknown option must be rejected");
        assert!(err.contains("unsupported C138 choice"), "{err}");
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
        assert_eq!(game.public.players[0].pet, None);
        assert_eq!(game.public.players[0].animal_count(Animal::Boar), 0);
    }
}
