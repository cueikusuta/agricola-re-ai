// C152 人形使い (Puppeteer) - per-card definition (Issue #3270).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-specs/C152.json, the authoritative source):
//   「他のプレイヤーが累積スペース「小劇場」を使うたびに、そのプレイヤーへ
//    食料1を払うことですぐに職業コストなしで職業1を出すことができる。」
// Each time another player uses the Traveling Players accumulation space, you
// may pay that player 1 food to immediately play an occupation without paying
// an occupation cost.
//
// Cost: none (spec play.cost []), no prerequisite, 0 printed points.
// Eligibility: 4 players only (spec bga.eligibility 2=no / 3=no / 4=yes).
//
// Mechanism: `CardEffect::OtherPlayerInterruptCard { kind: C152Puppeteer }`.
// When another player uses `TravelingPlayers`, the engine's worker-placed
// dispatch (`dispatch_c152_puppeteer_interrupt`) opens the owner's optional
// accept/decline decision. Accepting transfers 1 food from the owner to the
// acting player and grants the owner a free occupation play
// (`play_occupation_with_fee` at fee 0); declining changes nothing.
//
// Spec: data/bga-card-specs/C152.json. Test contract:
// data/bga-card-tests/C152.json (C152-normal / C152-decline / C152-not-triggered).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

/// Returns the CardDefinition for C152 人形使い (Puppeteer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C152".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::C152Puppeteer,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::model::{Good, Player, Space};
    use crate::other_player_interrupt_ops::{
        apply_puppeteer_interrupt, InterruptError, PuppeteerOutcome,
    };
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C152.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C152.json"
    ));

    #[test]
    fn c152_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "C152");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation has no cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OtherPlayerInterruptCard {
                kind: OtherPlayerInterruptCardKind::C152Puppeteer,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C152 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "人形使い");
        assert_eq!(spec["identity"]["name_en"], "Puppeteer");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        for players in ["2", "3", "4"] {
            let expected = if players == "4" { "yes" } else { "no" };
            assert_eq!(
                spec["bga"]["eligibility"][players],
                expected,
                "ledger eligible_{players} must match the spec"
            );
        }
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(
            effect["conditions"][0]["predicate"],
            "worker_space_used",
            "the trigger watches another player's space use"
        );
        assert_eq!(
            effect["conditions"][0]["params"]["space"],
            "traveling_players",
            "the trigger space is the 小劇場 accumulation space"
        );
        assert_eq!(
            effect["conditions"][1]["predicate"],
            "other_player_only",
            "the trigger names another player"
        );
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "spend_resource");
        assert_eq!(step["params"]["good"], "food");
        assert_eq!(step["params"]["amount"], 1);
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["decision_owner"], "owner");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C152 contract");
        let cases: Vec<&serde_json::Value> =
            tests["cases"].as_array().expect("cases").iter().collect();
        assert_eq!(cases.len(), 3, "C152-normal / C152-decline / C152-not-triggered");
        assert_eq!(cases[0]["id"], "C152-normal");
        assert_eq!(cases[1]["id"], "C152-decline");
        assert_eq!(cases[2]["id"], "C152-not-triggered");
    }

    #[test]
    fn c152_is_collected_by_the_generated_per_card_registration() {
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "C152"));
    }

    // --- C152 interrupt primitive (apply_puppeteer_interrupt) --------------

    fn owner_and_actor() -> (Player, Player) {
        let mut owner = Player::new(0, 3);
        owner.supply.set(Good::Food, 2);
        let actor = Player::new(1, 2);
        (owner, actor)
    }

    #[test]
    fn c152_pays_one_food_to_the_actor_and_grants_a_free_play() {
        let (mut owner, mut actor) = owner_and_actor();
        let result = apply_puppeteer_interrupt(
            &mut owner.supply,
            &mut actor.supply,
            1,
            0,
        );
        let PuppeteerOutcome {
            food_transferred_to_actor,
            free_occupation_play_granted,
        } = result.expect("another player's Traveling Players use triggers");
        assert_eq!(food_transferred_to_actor, 1);
        assert!(free_occupation_play_granted);
        assert_eq!(owner.supply.get(Good::Food), 1, "the owner paid 1 food");
        assert_eq!(actor.supply.get(Good::Food), 3, "the actor received 1 food");
    }

    #[test]
    fn c152_refuses_the_owner_own_use() {
        let (mut owner, mut actor) = owner_and_actor();
        let result =
            apply_puppeteer_interrupt(&mut owner.supply, &mut actor.supply, 0, 0);
        assert!(result.is_err(), "the owner's own use must not trigger");
        assert_eq!(
            result.err(),
            Some(InterruptError::SelfActionNotAllowed),
            "self-use is rejected"
        );
        assert_eq!(owner.supply.get(Good::Food), 2, "no food moves on self-use");
        assert_eq!(actor.supply.get(Good::Food), 2, "no food moves on self-use");
    }

    #[test]
    fn c152_refuses_when_the_owner_cannot_pay() {
        let (mut owner, mut actor) = owner_and_actor();
        owner.supply.set(Good::Food, 0);
        let result =
            apply_puppeteer_interrupt(&mut owner.supply, &mut actor.supply, 1, 0);
        assert!(
            result.is_err(),
            "an owner without food cannot pay for the interrupt"
        );
        assert_eq!(owner.supply.get(Good::Food), 0, "no payment on refusal");
        assert_eq!(actor.supply.get(Good::Food), 2, "no gift on refusal");
    }

    // --- Engine-level interrupt flow --------------------------------------

    /// 4 人用の配列を手動構築: 各席に職業 7 枚＋マイナー改良 7 枚（重複なし）。
    /// 席 0 は C152 を職業 1 枚目に持つ。
    fn c152_engine_game() -> (crate::model::Game, crate::cards::CardSet) {
        let set = crate::cards::card_set_for_game(4, true);
        assert!(
            set.definition("C152").is_some(),
            "C152 must be wired into the 4-player deal pool"
        );
        assert!(
            crate::cards::card_set_for_game(2, true).definition("C152").is_none(),
            "C152 is 4-player only and must not be dealt at 2 players"
        );
        assert!(
            crate::cards::card_set_for_game(3, true).definition("C152").is_none(),
            "C152 must not be dealt at 3 players"
        );

        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        occupations.retain(|id| id != "C152");
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            occupations.len() >= 27 && minors.len() >= 28,
            "enough cards to deal seven occupations and minors to four seats"
        );

        let mut hands: Vec<Vec<String>> = Vec::new();
        for seat in 0..4 {
            let mut hand: Vec<String> = Vec::new();
            if seat == 0 {
                hand.push("C152".to_owned());
                hand.extend(occupations[0..6].iter().cloned());
            } else {
                let base = 6 + (seat - 1) * 7;
                hand.extend(occupations[base..base + 7].iter().cloned());
            }
            let base = seat * 7;
            hand.extend(minors[base..base + 7].iter().cloned());
            hands.push(hand);
        }

        let game = crate::model::Game::with_cards_and_hands_with_start_player(
            crate::model::Config {
                players: 4,
                seed: 3270,
                additional_action_space_enabled: false,
            },
            set.clone(),
            hands,
            0,
        )
        .expect("C152 engine game setup");
        (game, set)
    }

    #[test]
    fn c152_engine_accept_transfers_food_and_plays_free_occupation() {
        use crate::engine::{Action, Detail};
        use crate::model::Good;
        use crate::cards::{CardKind, CardPlayContext};
        use crate::pending::{PendingResolution, Transition};

        let (mut game, set) = c152_engine_game();
        for c in &set.definitions {
            if c.kind == CardKind::Occupation
                && c.id != "C152"
                && c.cost.is_empty()
            {
                game.cards.hands[0].push(c.id.clone());
            }
        }

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C152".to_owned(),
            },
        })
        .expect("playing C152 succeeds");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C152"));
        assert_eq!(game.public.active_player, 1, "the turn passes to seat 1");

        game.public.players[0].supply.set(Good::Food, 2);

        let free_occ = game
            .cards
            .hands[0]
            .iter()
            .find(|id| {
                let card = set.definition(id).expect("hand card is defined");
                card.kind == CardKind::Occupation
                    && id.as_str() != "C152"
                    && crate::cards::can_play_in_context(
                        &set,
                        card,
                        &game.public.players[0],
                        CardPlayContext::with_worker_spaces(
                            game.public.round,
                            Some(&game.public.used),
                        ),
                        0,
                    )
            })
            .cloned()
            .expect("a playable free occupation is in seat 0's hand");

        let food0_before = game.public.players[0].supply.food;
        let food1_before = game.public.players[1].supply.food;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("seat 1 uses Traveling Players");
        let Transition::Paused(decision) = transition else {
            panic!("expected the C152 interrupt, got {:?}", transition);
        };
        assert_eq!(decision.player, 0, "the C152 owner decides");

        game.resolve_pending_and_resume(PendingResolution::C152PuppeteerInterrupt {
            detail: Some(Detail::PlayOccupation {
                card_id: free_occ.clone(),
            }),
        })
        .expect("accepting the interrupt succeeds");

        assert_eq!(
            game.public.players[0].supply.food,
            food0_before - 1,
            "the owner paid 1 food"
        );
        assert!(
            game.public.players[1].supply.food >= food1_before + 1,
            "the actor received 1 food"
        );
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == &free_occ),
            "the free occupation was played"
        );
        assert!(!game.has_pending(), "the interrupt is resolved");
    }

    #[test]
    fn c152_engine_decline_changes_nothing() {
        use crate::engine::{Action, Detail};
        use crate::model::Good;
        use crate::pending::{PendingResolution, Transition};

        let (mut game, _set) = c152_engine_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C152".to_owned(),
            },
        })
        .expect("playing C152 succeeds");
        game.public.players[0].supply.set(Good::Food, 2);
        assert_eq!(game.public.active_player, 1);

        let transition = game
            .apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("seat 1 uses Traveling Players");
        let Transition::Paused(decision) = transition else {
            panic!("expected the C152 interrupt, got {:?}", transition);
        };
        assert_eq!(decision.player, 0);

        game.resolve_pending_and_resume(PendingResolution::C152PuppeteerInterrupt {
            detail: None,
        })
        .expect("declining resolves");

        assert_eq!(game.public.players[0].supply.food, 2, "the owner paid nothing");
        assert!(!game.has_pending(), "the interrupt is closed by the decline");
    }

    #[test]
    fn c152_engine_not_triggered_for_other_space() {
        use crate::engine::{Action, Detail};
        use crate::model::Good;
        use crate::pending::Transition;

        let (mut game, _set) = c152_engine_game();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C152".to_owned(),
            },
        })
        .expect("playing C152 succeeds");
        game.public.players[0].supply.set(Good::Food, 2);
        assert_eq!(game.public.active_player, 1);

        // Another space does not trigger C152: the actor's action completes
        // without opening the owner's interrupt decision.
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("seat 1 uses Forest");
        assert!(
            matches!(transition, Transition::Completed),
            "Forest does not trigger C152"
        );
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.food,
            2,
            "no food moves when the trigger space does not match"
        );
    }
}
