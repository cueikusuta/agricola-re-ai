// B157 塩作り (Salter) - per-card definition (PR #3141 split, card B157).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (source of truth: data/bga-card-base-ledger.csv row B157
// `card_text` and data/bga-card-specs/B157.json):
//   「いつでも、農場に飼っている羊/猪/牛を1頭払える。そうしたなら、その先
//     3/5/7ラウンドスペースに食料1ずつ置く。各ラウンドのはじめにその食料を得る。」
// At any time the owner may pay 1 sheep / wild boar / cattle from their farm.
// If they do, 1 food is placed on each of the next 3 / 5 / 7 round spaces
// respectively, and the food is gained at the beginning of each such round.
//
// The printed payment is one animal per use and the number of reserved round
// spaces depends on the species paid: sheep -> next 3, boar -> next 5,
// cattle -> next 7. Each species therefore has its own `AnytimeSpec` with
// `RoundSpaceTargets::NextN(n)` and a single-element `animal_choices`, so the
// engine offers one legal free action per species the owner actually holds and
// pays exactly that animal before scheduling 1 food on each target round
// (`src/engine/anytime.rs`, `AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost`).
// This matches the ledger text and the species-offset reservation in
// `src/future_delivery_ops.rs` (`SpeciesOffsetSchedule { 3, 5, 7 }`), not the
// legacy fixed-offset 3/5/7-round case in `data/bga-card-tests/B157.json`.
//
// Cost, points and eligibility: occupation, no play cost, 0 printed points,
// played area; 4-player only (`eligible_4: yes`, `eligible_2/3: no` in the
// ledger and spec, Consul Dirigens rule), expressed by the leading
// `MinimumPlayers(4)` prerequisite. Unlimited repetition follows the printed
// いつでも with no per-round or per-game cap; future rounds past 14 are dropped
// by the shared `RoundSpaceTargets::resolve` rule. Rounds are collected by the
// shared `StartRoundCollectOwnRoundSpace` pair used by B069/B076.
// Own-turn before/after work windows follow the existing V10 timing boundary
// (the printed "anytime" on other players' turns stays deferred as for B069).

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CardRequirement, CommitBoundary, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Animal, Good, RoundSpacePayload};

fn species_anytime(animal: Animal, rounds: u8) -> CardEffect {
    CardEffect::Anytime(AnytimeSpec {
        allowed_windows: vec![
            AnytimeWindowKind::OwnTurnBeforeWork,
            AnytimeWindowKind::OwnTurnAfterWork,
        ],
        frequency: AnytimeFrequency::Unlimited,
        commit_boundary: CommitBoundary::HardCommitImmediate,
        triggers_downstream: false,
        action: AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
            animal_choices: vec![animal],
            payload: RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            },
            targets: RoundSpaceTargets::NextN(rounds),
            allow_batch_quantity: false,
        },
    })
}

/// Returns the CardDefinition for B157 塩作り (Salter).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B157".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            species_anytime(Animal::Sheep, 3),
            species_anytime(Animal::Boar, 5),
            species_anytime(Animal::Cattle, 7),
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, default_registry, AnytimeActionKind,
        AnytimeFrequency, AnytimeWindowKind, CardDefinition, CardEffect, CardKind, CardRequirement,
        CardSet, CommitBoundary, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{AnytimePayload, FreeAction};
    use crate::model::{Animal, Config, Game, Good, Pasture, RoundSpacePayload, Tile};

    const CARD: &str = "B157";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B157.json"
    ));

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
        let mut game = Game::with_cards(
            Config {
                players: 4,
                seed: 157,
                additional_action_space_enabled: false,
            },
            CardSet { definitions },
        )
        .expect("4p B157 game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.active_player = 0;
        game.public.players[0].played_cards.push(CARD.into());
        for player in &mut game.public.players {
            player.supply.food = 0;
        }
        game
    }

    #[test]
    fn b157_definition_matches_the_printed_card_text() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        match def.effects.as_slice() {
            [
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Anytime(sheep),
                CardEffect::Anytime(boar),
                CardEffect::Anytime(cattle),
                CardEffect::StartRoundCollectOwnRoundSpace,
            ] => {
                for (spec, animal, count) in [
                    (sheep, Animal::Sheep, 3),
                    (boar, Animal::Boar, 5),
                    (cattle, Animal::Cattle, 7),
                ] {
                    assert_eq!(
                        spec.allowed_windows,
                        vec![
                            AnytimeWindowKind::OwnTurnBeforeWork,
                            AnytimeWindowKind::OwnTurnAfterWork,
                        ]
                    );
                    assert_eq!(spec.frequency, AnytimeFrequency::Unlimited);
                    assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
                    assert!(!spec.triggers_downstream);
                    match &spec.action {
                        AnytimeActionKind::PlaceOnFutureRoundSpacesAnimalCost {
                            animal_choices,
                            payload,
                            targets,
                            allow_batch_quantity,
                        } => {
                            assert_eq!(*animal_choices, vec![animal]);
                            assert_eq!(
                                *payload,
                                RoundSpacePayload::Good {
                                    good: Good::Food,
                                    amount: 1,
                                }
                            );
                            assert_eq!(*targets, RoundSpaceTargets::NextN(count));
                            assert!(!allow_batch_quantity);
                        }
                        other => panic!("unexpected B157 anytime action: {other:?}"),
                    }
                }
            }
            other => panic!("unexpected B157 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B157 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "塩作り");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "anytime");
        assert_eq!(spec["effects"][0]["optional"], true);
        assert_eq!(spec["effects"][0]["frequency"], "every_use");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"]["animals"],
            serde_json::json!(["sheep", "boar", "cattle"])
        );
        assert_eq!(
            spec["effects"][0]["steps"][1]["params"]["kind"],
            "place_food_on_future_rounds"
        );
        assert_eq!(
            spec["effects"][0]["steps"][1]["params"]["rounds"],
            serde_json::json!([3, 5, 7])
        );
        assert_eq!(spec["effects"][0]["steps"][1]["params"]["food_per_round"], 1);
    }

    #[test]
    fn b157_is_registered_only_for_four_players() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("B157 in default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::No);
        assert_eq!(entry.review.eligible_at_3, Eligibility::No);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert!(card_set_for_game(4, true).definition(CARD).is_some());
        assert!(card_set_for_game(2, true).definition(CARD).is_none());
        assert!(card_set_for_game(3, true).definition(CARD).is_none());
    }

    #[test]
    fn b157_pays_the_farm_animal_and_reserves_next_three_five_seven_rounds() {
        for (animal, count) in [
            (Animal::Sheep, 3_u8),
            (Animal::Boar, 5_u8),
            (Animal::Cattle, 7_u8),
        ] {
            let mut game = setup();
            assert!(game.legal_anytime_actions(0).is_empty(), "no animal yet");
            game.public.players[0].pet = Some(animal);
            let action = game
                .legal_anytime_actions(0)
                .into_iter()
                .find(|free| {
                    matches!(
                        free,
                        FreeAction::CardAnytime {
                            card_id,
                            payload:
                                AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost { animal: a },
                            ..
                        } if card_id == CARD && *a == animal
                    )
                })
                .unwrap_or_else(|| panic!("missing {animal:?} anytime action"));

            game.apply_free(0, action.clone())
                .unwrap_or_else(|e| panic!("{animal:?} use must succeed: {e}"));
            assert_eq!(game.public.players[0].pet, None);
            let expected_rounds: Vec<u8> = (2..=1 + count).collect();
            let deliveries = &game.public.players[0].round_space_deliveries;
            assert_eq!(deliveries.keys().copied().collect::<Vec<_>>(), expected_rounds);
            for round in expected_rounds {
                assert_eq!(deliveries[&round].len(), 1);
                assert_eq!(deliveries[&round][0].card_id, CARD);
                assert_eq!(
                    deliveries[&round][0].payload,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }
                );
            }
            // A repeat use with no animal left must be rejected atomically.
            let after = game.state_hash();
            assert!(game.legal_anytime_actions(0).is_empty());
            assert!(game.apply_free(0, action).is_err());
            assert_eq!(game.state_hash(), after);

            // A second animal of the same species is a separate unlimited use.
            game.public.players[0].pet = Some(animal);
            let repeat = game
                .legal_anytime_actions(0)
                .into_iter()
                .next()
                .expect("B157 repeats while the owner pays another animal");
            game.apply_free(0, repeat).expect("second B157 use succeeds");
            assert_eq!(game.public.players[0].pet, None);
            for round in 2..=1 + count {
                assert_eq!(game.public.players[0].round_space_deliveries[&round].len(), 2);
            }
        }
    }

    /// Regression for Issue #3342: in a non-initial round, paying a boar from
    /// a pasture reserves the next five round spaces (one food each), rather
    /// than fixed rounds 3/5/7 or only the single round five spaces ahead.
    #[test]
    fn b157_regression_boar_paid_in_round_4_reserves_next_five_round_spaces() {
        let mut game = setup();
        while game.public.round < 4 {
            game.start_round().expect("round starts cleanly");
        }
        game.public.active_player = 0;
        game.public.players[0].supply.food = 0;
        game.public.players[0].farm[14].tile = Tile::Pasture { id: 0 };
        game.public.players[0].fences.extend(crate::model::cell_edges(14));
        game.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: Some(Animal::Boar),
            quantity: 2,
        });

        let action = game
            .legal_anytime_actions(0)
            .into_iter()
            .find(|free| {
                matches!(
                    free,
                    FreeAction::CardAnytime {
                        card_id,
                        payload:
                            AnytimePayload::PlaceOnFutureRoundSpacesAnimalCost { animal },
                        ..
                    } if card_id == CARD && *animal == Animal::Boar
                )
            })
            .expect("boar in the pasture enables the B157 anytime action");
        game.apply_free(0, action)
            .expect("paying the boar in round 4 succeeds");

        assert_eq!(game.public.players[0].supply.food, 0, "food is not gained immediately");
        assert_eq!(game.public.players[0].pastures[0].animal, Some(Animal::Boar));
        assert_eq!(game.public.players[0].pastures[0].quantity, 1);
        {
            let deliveries = &game.public.players[0].round_space_deliveries;
            assert_eq!(deliveries.keys().copied().collect::<Vec<_>>(), vec![5, 6, 7, 8, 9]);
            for round in [5, 6, 7, 8, 9] {
                assert_eq!(deliveries[&round].len(), 1, "round {round}");
                assert_eq!(deliveries[&round][0].card_id, CARD);
                assert_eq!(
                    deliveries[&round][0].payload,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }
                );
            }
        }

        game.start_round().expect("round 5 starts cleanly");
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].supply.food, 1);
        assert_eq!(
            game.public.players[0]
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![6, 7, 8, 9]
        );
    }

    #[test]
    fn b157_delivers_food_at_each_reserved_round_start_and_drops_rounds_past_14() {
        let mut game = setup();
        game.public.players[0].pet = Some(Animal::Sheep);
        let action = game
            .legal_anytime_actions(0)
            .into_iter()
            .next()
            .expect("sheep payment is legal");
        game.apply_free(0, action).expect("sheep use succeeds");
        for expected_food in 1..=3 {
            game.start_round().expect("round starts cleanly");
            assert_eq!(game.public.players[0].supply.food, expected_food);
        }
        assert!(game.public.players[0].round_space_deliveries.is_empty());

        // Late in the game only the remaining future round spaces are marked.
        // Advance through real round boundaries so revealed.len() == round.
        while game.public.round < 12 {
            game.start_round().expect("round starts cleanly");
        }
        game.public.active_player = 0;
        game.public.players[0].pet = Some(Animal::Cattle);
        let late = game
            .legal_anytime_actions(0)
            .into_iter()
            .next()
            .expect("cattle payment still has rounds 13 and 14");
        game.apply_free(0, late).expect("late cattle use succeeds");
        assert_eq!(
            game.public.players[0]
                .round_space_deliveries
                .keys()
                .copied()
                .collect::<Vec<_>>(),
            vec![13, 14]
        );

        // On the last round there is no future round space to place on.
        while game.public.round < 14 {
            game.start_round().expect("round starts cleanly");
        }
        game.public.active_player = 0;
        game.public.players[0].pet = Some(Animal::Cattle);
        assert!(game.legal_anytime_actions(0).is_empty());
    }
}
