//! Scenario tests for D020 折り返し鋤 (Turnwrest Plow) and the shared
//! card-field-tile storage + extra-plowing foundation.
//!
//! Printed rules (Agricola Revised Edition 2016 / BGA Wiki ?p=2901):
//! - Minor Improvement, cost 3 wood, prerequisite 2 occupations, 0 points.
//! - On play: place 2 field tiles on this card.
//! - Each time you use Farmland or Cultivation, you may plow up to 2 field
//!   tiles from this card (consuming tiles from the card).

use agricola_re_ai::cards::{verified_band_d_cards, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;

const SEED: u64 = 0xD020_2026;

fn build_d020_game(revealed_round1: Option<RoundCard>) -> Game {
    let registry = build_default_registry().expect("default registry");
    let full_set = registry.to_card_set();
    let all_defs = &full_set.definitions;
    let mut minors: Vec<String> = vec!["D020".to_string()];
    let mut occs: Vec<String> = Vec::new();
    for def in all_defs {
        match def.kind {
            CardKind::MinorImprovement => {
                if def.id != "D020" && minors.len() < 14 {
                    minors.push(def.id.clone());
                }
            }
            CardKind::Occupation => {
                if occs.len() < 14 {
                    occs.push(def.id.clone());
                }
            }
        }
    }
    assert_eq!(minors.len(), 14);
    assert_eq!(occs.len(), 14);

    let hand0: Vec<String> = minors[0..7]
        .iter()
        .chain(occs[0..7].iter())
        .cloned()
        .collect();
    let hand1: Vec<String> = minors[7..14]
        .iter()
        .chain(occs[7..14].iter())
        .cloned()
        .collect();
    let defs: Vec<_> = hand0
        .iter()
        .chain(hand1.iter())
        .map(|id| {
            all_defs
                .iter()
                .find(|d| &d.id == id)
                .cloned()
                .expect("definition in registry")
        })
        .collect();
    let set = CardSet { definitions: defs };
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: SEED,
            additional_action_space_enabled: false,
        },
        set,
        vec![hand0, hand1],
        0,
    )
    .expect("game created");

    if let Some(target) = revealed_round1 {
        if game.public.revealed[0] != target {
            if let Some(idx) = game.hidden_round_deck.iter().position(|&c| c == target) {
                let original = game.public.revealed[0];
                game.public.revealed[0] = target;
                game.hidden_round_deck[idx] = original;
            }
        }
    }
    game
}

fn give_two_occupations(game: &mut Game) {
    let occs: Vec<String> = game.cards.hands[0]
        .iter()
        .filter(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .take(2)
        .cloned()
        .collect();
    assert_eq!(occs.len(), 2);
    for occ in occs {
        game.cards.hands[0].retain(|id| id != &occ);
        game.public.players[0].played_cards.push(occ);
    }
}

fn play_d020(game: &mut Game) {
    give_two_occupations(game);
    game.public.players[0].supply.wood = 3;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D020".to_string(),
        },
    })
    .expect("playing D020 with 3 wood and 2 occupations must succeed");
    // Advance opponent's turn so player 0 can act again in round 1.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("opponent acts");
}

#[test]
fn d020_is_reachable_in_default_registry_and_band_d() {
    assert!(verified_band_d_cards().iter().any(|c| c.id == "D020"));
    let registry = build_default_registry().expect("default registry");
    let full_set = registry.to_card_set();
    let def = full_set
        .definitions
        .iter()
        .find(|c| c.id == "D020")
        .expect("D020 must be in default registry");
    assert_eq!(def.kind, CardKind::MinorImprovement);
    assert_eq!(def.cost, vec![(Good::Wood, 3)]);
    assert_eq!(def.points, 0);
}

#[test]
fn d020_enforces_cost_and_two_occupation_prerequisite() {
    // Missing prerequisite (1 occupation) -> rejected.
    let mut game = build_d020_game(None);
    let one_occ = game.cards.hands[0]
        .iter()
        .find(|id| {
            game.card_set
                .definition(id)
                .is_some_and(|d| d.kind == CardKind::Occupation)
        })
        .cloned()
        .unwrap();
    game.cards.hands[0].retain(|id| id != &one_occ);
    game.public.players[0].played_cards.push(one_occ);
    game.public.players[0].supply.wood = 3;
    let err = game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D020".to_string(),
        },
    });
    assert!(err.is_err(), "D020 must require 2 occupations");

    // Insufficient wood (2 wood) with 2 occupations -> rejected.
    let mut game2 = build_d020_game(None);
    give_two_occupations(&mut game2);
    game2.public.players[0].supply.wood = 2;
    let err2 = game2.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D020".to_string(),
        },
    });
    assert!(err2.is_err(), "D020 must cost 3 wood");
}

#[test]
fn d020_on_play_places_two_tiles_and_farmland_plows_up_to_two_consuming_them() {
    let mut game = build_d020_game(None);
    play_d020(&mut game);

    assert_eq!(
        game.public.players[0].card_field_tiles.get("D020"),
        Some(&2),
        "on play must place 2 field tiles on D020"
    );

    // Use Farmland at cell 1 (adjacent to room at 0).
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Farmland action is legal");

    let Transition::Paused(pending) = transition else {
        panic!("D020 must pause after Farmland, got {transition:?}");
    };
    let PendingKind::PlowFields {
        source_card,
        valid_sites,
        amount,
        up_to,
        from_card_tiles,
        ..
    } = &pending.kind
    else {
        panic!("expected PlowFields pending, got {:?}", pending.kind);
    };
    assert_eq!(source_card, "D020");
    assert_eq!(*amount, 2);
    assert!(*up_to);
    assert!(*from_card_tiles);

    // Choose chained cells: cell 2 (adjacent to 1) and cell 3 (adjacent to 2, not 1!).
    let idx_2 = valid_sites
        .iter()
        .position(|&c| c == 2)
        .expect("cell 2 must be offered");
    let idx_3 = valid_sites
        .iter()
        .position(|&c| c == 3)
        .expect("cell 3 (distance 2) must be offered");

    let outcome = game
        .resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![idx_2, idx_3],
        })
        .expect("plowing 2 chained fields from D020 must succeed");
    assert_eq!(outcome, Transition::Completed);

    let p = &game.public.players[0];
    assert!(matches!(p.farm[1].tile, Tile::Field { .. }));
    assert!(matches!(p.farm[2].tile, Tile::Field { .. }));
    assert!(matches!(p.farm[3].tile, Tile::Field { .. }));
    assert_eq!(p.fields(), 3);
    assert!(
        !p.card_field_tiles.contains_key("D020"),
        "consuming both tiles must remove D020 from card_field_tiles"
    );
    game.validate()
        .expect("invariants must hold after plowing from card");
}

#[test]
fn d020_partial_plow_preserves_remaining_tile_for_cultivation() {
    let mut game = build_d020_game(Some(RoundCard::Cultivation));
    play_d020(&mut game);

    // First use: Farmland at cell 1, plow only 1 tile from D020 (cell 2).
    let Transition::Paused(pending1) = game
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Farmland succeeds")
    else {
        panic!("expected D020 pause on Farmland");
    };
    let PendingKind::PlowFields {
        valid_sites,
        amount,
        ..
    } = &pending1.kind
    else {
        panic!("expected PlowFields");
    };
    assert_eq!(*amount, 2);
    let idx_2 = valid_sites.iter().position(|&c| c == 2).unwrap();
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![idx_2],
        })
        .expect("partial plow of 1 tile succeeds"),
        Transition::Completed
    );
    assert_eq!(
        game.public.players[0].card_field_tiles.get("D020"),
        Some(&1),
        "1 field tile must remain on D020"
    );

    // Finish round 1 and advance to round 2 so player 0 can use Cultivation.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("opponent finishes round 1");

    // Round 2: player 0 uses Cultivation (plow cell 3, no sow) -> D020 offers amount=1.
    let Transition::Paused(pending2) = game
        .apply_with_plans(
            Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: Some(3),
                    plantings: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Cultivation succeeds")
    else {
        panic!("expected D020 pause on Cultivation with 1 tile remaining");
    };
    let PendingKind::PlowFields {
        valid_sites: sites2,
        amount: amount2,
        trigger_space,
        ..
    } = &pending2.kind
    else {
        panic!("expected PlowFields");
    };
    assert_eq!(*amount2, 1, "only 1 tile remains on D020");
    assert_eq!(*trigger_space, Space::Cultivation);
    let idx_4 = sites2.iter().position(|&c| c == 4).unwrap();
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![idx_4],
        })
        .expect("final tile plow succeeds"),
        Transition::Completed
    );
    assert_eq!(game.public.players[0].fields(), 4);
    assert!(!game.public.players[0].card_field_tiles.contains_key("D020"));
}

#[test]
fn d020_decline_keeps_tiles_and_non_plow_space_does_not_fire() {
    let mut game = build_d020_game(None);
    play_d020(&mut game);

    // Non-plow space (Forest) must not pause.
    let t = game
        .apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Forest succeeds");
    assert_eq!(t, Transition::Completed);
    assert_eq!(
        game.public.players[0].card_field_tiles.get("D020"),
        Some(&2)
    );

    // Advance to round 2 and decline on Farmland -> both tiles stay on D020.
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("opponent finishes round 1");

    let Transition::Paused(_) = game
        .apply_with_plans(
            Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("Farmland succeeds")
    else {
        panic!("expected pause on Farmland");
    };
    assert_eq!(
        game.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![],
        })
        .expect("declining optional plow must succeed"),
        Transition::Completed
    );
    assert_eq!(game.public.players[0].fields(), 1);
    assert_eq!(
        game.public.players[0].card_field_tiles.get("D020"),
        Some(&2),
        "declining must preserve all tiles on D020"
    );
}
