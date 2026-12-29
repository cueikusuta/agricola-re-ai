// B026 耕地の垣根 (Agrarian Fences) - per-card definition (Issue #2869).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for B026 耕地の垣根 (Agrarian Fences).
///
/// Minor improvement, no cost, no prerequisite, 0 printed points (ledger row
/// B026, data/bga-card-base-ledger.csv). Printed text (ledger card_text,
/// cross-checked against data/bga-card-specs/B026.json `bga_checked` with no
/// unresolved fields): each time the owner uses the action space 「穀物活用」
/// (Grain Utilization), they MAY take the 「柵の建設」 (Build Fences) action in
/// place of ONE of the space's two original actions (sow / bake bread). The
/// substitution is optional and the fences cost their normal wood
/// (`grant_action build_fences`, `substitute_for:
/// one_of_two_grain_utilization_actions`, `must_pay_cost: true` in the spec
/// JSON). The effect is the card-specific
/// `CardEffect::AfterWorkerSpaceBuildFencesReplacement` wired in
/// src/card_events/{conditions,resolve,worker}.rs,
/// src/pending.rs and src/model/pending_resume.rs (E015 釘入れかご shape
/// without the stone payment): the offer only opens when the use did not
/// perform BOTH printed actions, and the accepted fencing runs through the
/// `engine::build_pastures_with_plan_on_space`. Mechanism cross-check: the
/// established open-source Agricola engine
/// https://github.com/titanxxh/open-agricola models the same printed text as a
/// replacement flow on `grain-utilization` offering exactly the two combos
/// {fence + sow} / {fence + bake} (shared/cards/B/B026_AgrarianFences.ts) — no
/// fence-only use and no replacement once both actions were performed, which
/// is the gate implemented here.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B026".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpaceBuildFencesReplacement {
            space: Space::GrainUtilization,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, PostPlayDestination,
    };
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Improvement, RoundCard, Space, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    #[test]
    fn b026_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B026");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "the ledger cost is none");
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![CardEffect::AfterWorkerSpaceBuildFencesReplacement {
                space: Space::GrainUtilization,
            }]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn b026_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the default pool through all_per_card_definitions()
        // (the same chain every other per-card file rides) and the full
        // game catalog.
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B026"));
        assert!(card_set_for_game(2, true).definition("B026").is_some());
    }

    /// A 2-player full-catalog game where seat 0 has played the free B026 at
    /// the Meeting Place and it is seat 0's turn again (the E115/E015
    /// fixture pattern). Every behavior test below plays through the
    /// production dispatcher, pause and resume path.
    fn b026_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition("B026").is_some());
        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != "B026")
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        // `from_hands` requires every seat to hold exactly seven occupations
        // and seven minor improvements; B026 itself is one of seat 0's seven
        // minors.
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut seat0_hand = vec!["B026".to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2869,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B026".to_string(),
            },
        })
        .expect("B026 must be playable at the Meeting Place");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B026"),
            "B026 entered the played area"
        );
        assert!(!game.has_pending(), "playing B026 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        // Seat 1 takes an inert action so seat 0 becomes the actor again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Grain Utilization is a round space; reveal it so the space is
    /// placeable in the fixture's early round (the band-B regression
    /// fixture pattern).
    fn reveal_grain_utilization(game: &mut Game) {
        if !game.public.revealed.contains(&RoundCard::GrainUtilization) {
            game.public.revealed.push(RoundCard::GrainUtilization);
        }
    }

    /// Prepares the owner for a fenced single-cell pasture at farm cell 4
    /// (empty in the starting farm) and a bake of 1 grain.
    fn prepare_bake_and_fencing(game: &mut Game) -> u32 {
        let owner = &mut game.public.players[0];
        owner.supply.grain = 1;
        owner.supply.wood = 4;
        owner.improvements.push(Improvement::Fireplace2);
        owner.supply.food
    }

    /// Web-layer fixture (Issue #3897): the production pause at the B026
    /// replacement offer, after a Grain Utilization bake that leaves the sow
    /// half unused. Reused by `src/web/tests.rs` so the Web test drives the
    /// same pause the engine creates.
    pub(crate) fn web_pause_fixture() -> Game {
        let mut game = b026_game();
        reveal_grain_utilization(&mut game);
        prepare_bake_and_fencing(&mut game);
        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Paused(_)),
            "B026 must pause with the fence offer"
        );
        game
    }

    /// Contract `B026-fence-substitution`
    /// (data/bga-card-tests/B026.json): using Grain Utilization to bake
    /// bread (the unused sow half stays unused) opens the accept/decline
    /// decision; accepting builds the offered fences at the normal cost
    /// (`fences_built true`, `bread_baked true`).
    #[test]
    fn b026_normal_replaces_unused_bake_with_fences() {
        let mut game = b026_game();
        reveal_grain_utilization(&mut game);
        let food_before = prepare_bake_and_fencing(&mut game);
        let wood_before = game.public.players[0].supply.wood;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            })
            .unwrap();
        // The bake already resolved inside the space use; the fence offer
        // pauses afterwards.
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("B026 must pause with the fence offer"),
        };
        assert_eq!(pending.player, 0, "the offer goes to the B026 owner");
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerBuildFencesReplacement {
                source_card: "B026".to_string(),
                trigger_space: Space::GrainUtilization,
            }
        );
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 2,
            "the Fireplace bake resolved before the offer"
        );
        assert_eq!(game.public.players[0].supply.grain, 0);
        assert_eq!(
            game.public.players[0].supply.wood, wood_before,
            "no wood leaves the supply while the offer is open"
        );

        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerBuildFencesReplacement {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![4]],
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);

        let owner = &game.public.players[0];
        assert!(
            matches!(owner.farm[4].tile, Tile::Pasture { .. }),
            "the accepted replacement built cell 4"
        );
        assert_eq!(
            owner.supply.wood,
            wood_before - 4,
            "the granted Build Fences action pays its normal 4 wood"
        );
        assert!(!game.has_pending(), "the action completed after resolution");
    }

    /// The printed "may" can be declined: the bake is kept, no fence is
    /// built and no wood is paid.
    #[test]
    fn b026_declined_changes_nothing() {
        let mut game = b026_game();
        reveal_grain_utilization(&mut game);
        let food_before = prepare_bake_and_fencing(&mut game);
        let wood_before = game.public.players[0].supply.wood;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![],
                    bake: 1,
                },
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerBuildFencesReplacement {
                detail: None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, food_before + 2, "the bake is kept");
        assert_eq!(owner.supply.wood, wood_before, "no fence was paid for");
        assert!(
            matches!(owner.farm[4].tile, Tile::Empty),
            "no pasture was built"
        );
    }

    /// The replacement targets ONE of the space's two actions: a use that
    /// performed BOTH (sow and bake bread) has no action left to replace,
    /// so no decision opens. The recorded source check requires both the
    /// replaced-sow and the replaced-bake setups to stay legal
    /// (docs/needs-resolution-source-check-2026-12-08.md, B026 row), which
    /// the next test pins for the sow half.
    #[test]
    fn b026_use_performing_both_actions_offers_nothing() {
        let mut game = b026_game();
        reveal_grain_utilization(&mut game);
        let owner = &mut game.public.players[0];
        owner.supply.grain = 2;
        owner.supply.wood = 4;
        owner.improvements.push(Improvement::Fireplace2);
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let food_before = owner.supply.food;
        let wood_before = owner.supply.wood;

        let done = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 1,
                },
            })
            .unwrap();
        assert_eq!(done, Transition::Completed, "no decision may open");
        let owner = &game.public.players[0];
        assert!(
            matches!(
                owner.farm[1].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ),
            "the sow half resolved"
        );
        assert_eq!(owner.supply.food, food_before + 2, "the bake resolved");
        assert_eq!(owner.supply.wood, wood_before, "no fence was paid for");
        assert!(
            matches!(owner.farm[4].tile, Tile::Empty),
            "no pasture was built"
        );
    }

    /// The symmetric replacement (the recorded contract keeps both replaced
    /// actions legal): a sow-only use leaves the bake half unused, so the
    /// fence offer opens there too and building it keeps the sow.
    #[test]
    fn b026_sow_use_replaces_unused_bake_half_with_fences() {
        let mut game = b026_game();
        reveal_grain_utilization(&mut game);
        let owner = &mut game.public.players[0];
        owner.supply.grain = 1;
        owner.supply.wood = 4;
        owner.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        let wood_before = owner.supply.wood;

        let transition = game
            .apply_with_decisions(Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow {
                    plantings: vec![Plant {
                        cell: 1,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("B026 must pause with the fence offer"),
        };
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerBuildFencesReplacement {
                source_card: "B026".to_string(),
                trigger_space: Space::GrainUtilization,
            }
        );
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerBuildFencesReplacement {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![4]],
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert!(
            matches!(
                owner.farm[1].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ),
            "the sow half stays built"
        );
        assert!(
            matches!(owner.farm[4].tile, Tile::Pasture { .. }),
            "the accepted replacement built cell 4"
        );
        assert_eq!(owner.supply.wood, wood_before - 4, "the normal fence cost");
    }
}
