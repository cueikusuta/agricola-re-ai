// B015 工作台 (Carpenter's Bench) - per-card definition.
// Implemented as part of the per-card wave 1a (Issue #2853).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for B015 工作台 (Carpenter's Bench).
///
/// Printed contract, in own words (authority: the ledger row's
/// original-text field, data/bga-card-base-ledger.csv B015, Consul
/// Dirigens rules sheet; the spec JSON data/bga-card-specs/B015.json
/// records the same contract): a minor improvement costing 1 wood that
/// prints no points. Every time the owner uses a wood accumulation space
/// (printed: Forest / Copse / Grove), immediately afterwards they MAY
/// build exactly one NEW pasture paying only with the wood gained on that
/// space use, and one fence segment of that pasture is free (printed
/// 「その直後にそこで得た木材（だけ）を使って牧場を1つだけ建設できる。
/// そうしたらなら、柵1本分は無料となる。」).
///
/// The whole contract is one effect in the existing after-worker decision
/// family: `CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood`
/// follows the E015 釘入れかご shape — an offer through
/// `PendingKind::AfterWorkerBuildPastureFromGainedWood` gated on the
/// gained-wood budget (the pre-placement snapshot delta the after-worker
/// dispatcher threads), resolved through the canonical
/// `engine::build_pastures_with_plan_on_space` with the printed free
/// segment applied as a temporary `free_fence_wood` bump, an EMPTY
/// substitution plan (wood-only payment) and a spend cap at the payout.
/// The offer declines on the one-shot headless path (E115/E015/B016
/// precedent), so simulations never stall or build without a decision.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B015".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
            spaces: vec![Space::Forest, Space::Copse, Space::Grove],
            free_fence_segments: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{card_definition as registered_definition, card_set_for_game};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Pasture, Tile};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    const ID: &str = "B015";

    fn game_with_b015_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "B015 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2853,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    fn play_b015(game: &mut Game) {
        // The printed 1-wood cost is paid from the owner's supply; the
        // fixture funds it directly because the play path itself is under
        // test.
        game.public.players[0].supply.wood = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing B015 with 1 wood must succeed");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == ID));
    }

    /// Fixture surgery: two fenced single-cell pastures on cells 3 and 9
    /// so cell 4 (their common neighbour) is a legal new pasture costing
    /// exactly 2 new fence segments — 1 payable after the printed free
    /// segment. Cell 4 borders only cells 3 and 9 on the 5x3 grid, so its
    /// shared edges are already fenced and the offer/resolution math is
    /// independent of the round's pile size.
    fn seed_two_pastures(game: &mut Game) {
        let owner = &mut game.public.players[0];
        owner.farm[3].tile = Tile::Pasture { id: 0 };
        owner.farm[9].tile = Tile::Pasture { id: 1 };
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![3],
            animal: None,
            quantity: 0,
        });
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![9],
            animal: None,
            quantity: 0,
        });
        for cell in [3usize, 9usize] {
            owner.fences.extend(crate::model::cell_edges(cell));
        }
    }

    #[test]
    fn b015_definition_matches_the_printed_contract_and_auto_registration() {
        let def = card_definition();
        assert_eq!(def.id, ID);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.use_limit, None);
        assert_eq!(
            def.effects,
            vec![CardEffect::AfterWorkerSpaceBuildPastureFromGainedWood {
                spaces: vec![Space::Forest, Space::Copse, Space::Grove],
                free_fence_segments: 1,
            }]
        );
        // build.rs auto-collection wires the file into verified_band_a_cards
        // and therefore into the default registry and every deal pool.
        assert!(crate::cards::verified_band_a_cards()
            .iter()
            .any(|card| card.id == ID));
        assert_eq!(registered_definition(ID).as_ref(), Some(&def));
        assert!(card_set_for_game(2, true).definition(ID).is_some());
    }

    #[test]
    fn b015_play_pays_one_wood_and_enters_the_played_area() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert!(
            !game.has_pending(),
            "playing B015 raises no decision by itself"
        );
    }

    #[test]
    fn b015_forest_use_opens_the_offer_and_accepting_builds_one_discounted_pasture() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        seed_two_pastures(&mut game);
        // Seat 1 takes an inert action so seat 0 becomes the actor again.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        let wood_before = game.public.players[0].supply.wood;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        let pending = match transition {
            Transition::Paused(decision) => decision,
            Transition::Completed => panic!("B015 must pause with the pasture offer"),
        };
        assert_eq!(pending.player, 0);
        // The Forest wood is collected before the offer; the printed
        // budget is exactly that payout.
        let gained = game.public.players[0].supply.wood - wood_before;
        assert!(gained >= 1, "the Forest use must pay out its wood first");
        assert_eq!(
            pending.kind,
            PendingKind::AfterWorkerBuildPastureFromGainedWood {
                source_card: ID.to_string(),
                trigger_space: Space::Forest,
                wood_budget: gained,
                free_fence_segments: 1,
            }
        );
        let wood_at_pause = game.public.players[0].supply.wood;
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerBuildPastureFromGainedWood {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![4]],
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert!(
            matches!(owner.farm[4].tile, Tile::Pasture { .. }),
            "the accepted answer built the cell-4 pasture"
        );
        // Cell 4 needs 2 new fence segments; the printed free segment
        // makes exactly 1 of them payable.
        assert_eq!(
            owner.supply.wood,
            wood_at_pause - 1,
            "one fence segment is free, one is paid from the gained wood"
        );
        assert_eq!(owner.pastures.len(), 3, "exactly one pasture was built");
        // The printed free segment is applied per build through a
        // temporary bump: the owner's standing free-fence value is
        // untouched after the resolution.
        assert_eq!(owner.free_fence_wood, 0);
        assert!(!game.has_pending(), "the action completed after resolution");
    }

    #[test]
    fn b015_declined_changes_nothing() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        seed_two_pastures(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));
        let wood_at_pause = game.public.players[0].supply.wood;
        let done = game
            .resolve_pending_and_resume(PendingResolution::AfterWorkerBuildPastureFromGainedWood {
                detail: None,
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, wood_at_pause, "no fence was paid for");
        assert!(
            matches!(owner.farm[4].tile, Tile::Empty),
            "no pasture was built"
        );
        assert_eq!(owner.pastures.len(), 2);
    }

    /// Without an affordable site there is no decision at all: an empty
    /// farm leaves every new pasture at 4 new segments (3 payable after
    /// the free one), which a 1-wood use can never fund. The 2p board's
    /// only legal wood accumulation space is Forest, so the test pins the
    /// Forest pile to 1 wood (the printed effect's other spaces, Copse and
    /// Grove, are 3p+ spaces the engine rejects here).
    #[test]
    fn b015_offer_is_absent_without_an_affordable_site() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        // Pin the pile so the budget math cannot drift with round setup.
        game.public.accumulations.insert(Space::Forest, 1);
        let wood_before = game.public.players[0].supply.wood;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "a 1-wood Forest use cannot fund any new pasture, so no decision opens"
        );
        assert!(!game.has_pending());
        let owner = &game.public.players[0];
        assert!(owner.pastures.is_empty());
        assert!(matches!(owner.farm[4].tile, Tile::Empty));
        assert_eq!(
            owner.supply.wood,
            wood_before + 1,
            "the Forest wood itself is kept"
        );
    }

    /// One-shot headless `apply` never stalls on the optional decision and
    /// never builds without a choice (E115/E015/B016 precedent): the
    /// effect resolves without opening a pending at all.
    #[test]
    fn b015_headless_apply_never_stalls_or_builds() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        seed_two_pastures(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        let wood_before = game.public.players[0].supply.wood;
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("headless play must never stall on B015");
        assert!(!game.has_pending());
        let owner = &game.public.players[0];
        assert!(
            matches!(owner.farm[4].tile, Tile::Empty),
            "headless play never builds without a decision"
        );
        assert!(
            owner.supply.wood > wood_before,
            "headless play keeps the Forest wood"
        );
    }

    /// The offer gate only pre-filters; the resolution re-checks the plan
    /// against live state, so an answer that would cost more wood than the
    /// space use paid out is rejected and commits nothing. The seeded
    /// cell-4 site (1 payable) opens the offer on a 2-wood Forest payout;
    /// the answered two-cell region [13, 14] is legal but needs 5 new
    /// segments — 4 payable, above the budget — and the owner holds enough
    /// pre-existing wood that the canonical builder would happily pay it:
    /// only the printed budget cap rejects the plan.
    #[test]
    fn b015_overpaying_answer_is_rejected_and_commits_nothing() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        seed_two_pastures(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        // Pin the payout and pre-fund the supply: the payment itself must
        // succeed so the rejection is provably the budget cap.
        game.public.accumulations.insert(Space::Forest, 2);
        game.public.players[0].supply.wood = 5;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Paused(_)),
            "the seeded cell-4 site (1 payable) fits the 2-wood budget"
        );
        assert_eq!(game.public.players[0].supply.wood, 7);
        let result = game.resolve_pending_and_resume(
            PendingResolution::AfterWorkerBuildPastureFromGainedWood {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![13, 14]],
                }),
            },
        );
        assert!(
            result.is_err(),
            "an answer costing more than the gained wood must be rejected"
        );
        let owner = &game.public.players[0];
        assert!(
            matches!(owner.farm[13].tile, Tile::Empty)
                && matches!(owner.farm[14].tile, Tile::Empty),
            "the rejected plan built nothing"
        );
        assert_eq!(owner.supply.wood, 7, "the rejected plan paid nothing");
        assert_eq!(owner.pastures.len(), 2);
    }

    /// Another seat's wood-space use never opens the owner's workbench:
    /// the after-worker scan only offers the effect for the actor's own
    /// use (`ctx.actor == ctx.card_owner`).
    #[test]
    fn b015_other_seats_wood_use_does_not_trigger() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        seed_two_pastures(&mut game);
        // Seat 1 takes an inert action so seat 0 becomes the actor again;
        // seat 0 then moves aside on Grain Seeds so seat 1 acts.
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 1);
        let owner_wood = game.public.players[0].supply.wood;
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(
            matches!(transition, Transition::Completed),
            "another seat's Forest use must not open B015's decision"
        );
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.wood, owner_wood,
            "the owner's wood is untouched"
        );
        assert!(matches!(game.public.players[0].farm[4].tile, Tile::Empty));
    }

    /// A save taken mid-pause keeps the decision and its state hash, and
    /// the reloaded game accepts the fenced answer cleanly (the new enum
    /// variants sit at the serde tails, so older saves keep loading).
    #[test]
    fn b015_paused_decision_survives_save_load() {
        let mut game = game_with_b015_in_hand();
        play_b015(&mut game);
        seed_two_pastures(&mut game);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        let transition = game
            .apply_with_decisions(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .unwrap();
        assert!(matches!(transition, Transition::Paused(_)));

        let saved = serde_json::to_string(&game).unwrap();
        let mut reloaded: Game = serde_json::from_str(&saved).unwrap();
        assert_eq!(reloaded.state_hash(), game.state_hash());

        let wood_at_pause = reloaded.public.players[0].supply.wood;
        let done = reloaded
            .resolve_pending_and_resume(PendingResolution::AfterWorkerBuildPastureFromGainedWood {
                detail: Some(Detail::Fence {
                    pastures: vec![vec![4]],
                }),
            })
            .unwrap();
        assert_eq!(done, Transition::Completed);
        assert!(matches!(
            reloaded.public.players[0].farm[4].tile,
            Tile::Pasture { .. }
        ));
        assert_eq!(
            reloaded.public.players[0].supply.wood,
            wood_at_pause - 1,
            "one fence segment is free, one is paid from the gained wood"
        );
    }
}
