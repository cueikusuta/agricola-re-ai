//! Foundation tests for the `trigger: after_room_construction` event pipeline
//! and batch room-construction discounts. Applied cards: A014, A093, A111, E049
//! (plus unified E052 room-construction counter dispatch).

use agricola_re_ai::cards::{
    default_registry, verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_d_cards, verified_band_e_cards, verified_basic_card_set, CardDefinition,
    CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Good, House, RoundSpaceItem, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

fn all_band_cards() -> Vec<CardDefinition> {
    let mut all = Vec::new();
    all.extend(verified_band_a_cards());
    all.extend(verified_band_b_cards());
    all.extend(verified_band_c_cards());
    all.extend(verified_band_d_cards());
    all.extend(verified_band_e_cards());
    all
}

fn new_game_with_cards(p0_cards: &[&str], p1_cards: &[&str], round: u8) -> Game {
    let all = all_band_cards();
    let mut definitions = verified_basic_card_set(2).expect("base 2p set").definitions;
    for id in p0_cards.iter().chain(p1_cards.iter()) {
        if !definitions.iter().any(|d| d.id == *id) {
            let def = all
                .iter()
                .find(|d| d.id == *id)
                .unwrap_or_else(|| panic!("missing card definition {id}"))
                .clone();
            definitions.push(def);
        }
    }
    let mut hand0: Vec<String> = p0_cards.iter().map(|s| (*s).to_string()).collect();
    let mut hand1: Vec<String> = p1_cards.iter().map(|s| (*s).to_string()).collect();
    let count_kind = |hand: &[String], kind: CardKind| {
        hand.iter()
            .filter(|id| {
                definitions
                    .iter()
                    .find(|d| &d.id == *id)
                    .is_some_and(|d| d.kind == kind)
            })
            .count()
    };
    let mut occ0 = count_kind(&hand0, CardKind::Occupation);
    let mut min0 = count_kind(&hand0, CardKind::MinorImprovement);
    let mut occ1 = count_kind(&hand1, CardKind::Occupation);
    let mut min1 = count_kind(&hand1, CardKind::MinorImprovement);

    for def in &definitions {
        if hand0.contains(&def.id) || hand1.contains(&def.id) {
            continue;
        }
        match def.kind {
            CardKind::Occupation => {
                if occ0 < 7 {
                    hand0.push(def.id.clone());
                    occ0 += 1;
                } else if occ1 < 7 {
                    hand1.push(def.id.clone());
                    occ1 += 1;
                }
            }
            CardKind::MinorImprovement => {
                if min0 < 7 {
                    hand0.push(def.id.clone());
                    min0 += 1;
                } else if min1 < 7 {
                    hand1.push(def.id.clone());
                    min1 += 1;
                }
            }
        }
    }

    let mut game = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        vec![hand0, hand1],
    )
    .expect("game with hands");
    while game.public.round < round {
        game.start_round().expect("advance round");
    }
    game.public.active_player = 0;
    game.public.start_player = 0;
    game
}

fn play_occupation(game: &mut Game, player: usize, card_id: &str) {
    game.public.active_player = player;
    game.public.players[player].supply.food += 5;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    })
    .expect("play occupation");
}

fn play_minor(game: &mut Game, player: usize, card_id: &str) {
    game.public.active_player = player;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_owned(),
        },
    })
    .expect("play minor");
}

#[test]
fn registry_and_basic_pool_compatibility() {
    let reg = default_registry();
    for id in ["A014", "A093", "A111", "E049"] {
        assert!(
            reg.get_by_external(id).is_some(),
            "{id} should be registered in default_registry"
        );
    }
    let basic = verified_basic_card_set(2).expect("basic 2p set");
    for id in ["A014", "A093", "A111", "E049"] {
        assert!(
            !basic.definitions.iter().any(|c| c.id == id),
            "{id} must not alter the 55-card verified_basic_card_set"
        );
    }
}

#[test]
fn a111_places_food_on_next_four_rounds_once_per_build_event_and_stacks() {
    let mut game = new_game_with_cards(&["A111"], &[], 4);
    play_occupation(&mut game, 0, "A111");

    // Build 2 rooms in a single FarmExpansion action: still places only 1 food
    // on each of rounds 5, 6, 7, 8 (A111-normal / A111-boundary).
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 10;
    game.public.players[0].supply.reed = 4;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 6],
            stables: vec![],
        },
    })
    .expect("build 2 rooms");

    for r in 5..=8u8 {
        let entries = game
            .public
            .round_space_deliveries
            .get(&r)
            .expect("delivery on round");
        assert_eq!(entries.len(), 1, "round {r} should have 1 delivery");
        assert_eq!(entries[0].player, 0);
        assert_eq!(
            entries[0].item,
            RoundSpaceItem::Good {
                good: Good::Food,
                amount: 1
            }
        );
    }

    // Advance to round 5 start: collects 1 food from round 5 delivery (A111-collect).
    let food_before_r5 = game.public.players[0].supply.food;
    game.start_round().expect("advance to round 5");
    assert_eq!(game.public.players[0].supply.food, food_before_r5 + 1);
    assert!(!game.public.round_space_deliveries.contains_key(&5));

    // Second build event in round 5 stacks on rounds 6, 7, 8, 9.
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![2],
            stables: vec![],
        },
    })
    .expect("build 3rd room");

    // Round 6 now has 2 stacked deliveries from A111.
    let r6 = game.public.round_space_deliveries.get(&6).unwrap();
    assert_eq!(r6.len(), 2);

    // Building only a stable (0 rooms) does not trigger A111.
    let r9_before = game
        .public
        .round_space_deliveries
        .get(&9)
        .map_or(0, Vec::len);
    game.start_round().expect("next round");
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 2;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![10],
        },
    })
    .expect("build stable only");
    assert_eq!(
        game.public
            .round_space_deliveries
            .get(&9)
            .map_or(0, Vec::len),
        r9_before
    );
}

#[test]
fn e049_twibil_grants_food_on_any_player_wood_room_and_skips_clay() {
    let mut game = new_game_with_cards(&["E049"], &[], 2);
    game.public.players[0].supply.stone = 1;
    play_minor(&mut game, 0, "E049");

    // 1. Owner builds 1 wood room -> owner gains 1 food.
    let food_before = game.public.players[0].supply.food;
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .expect("owner builds wood room");
    assert_eq!(game.public.players[0].supply.food, food_before + 1);

    // 2. Other player (p1) builds 2 wood rooms at once -> E049 owner gains 1 food
    //    (once per construction event, matching E049-normal).
    game.start_round().expect("next round");
    let food_before = game.public.players[0].supply.food;
    game.public.active_player = 1;
    game.public.players[1].supply.wood = 10;
    game.public.players[1].supply.reed = 4;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 6],
            stables: vec![],
        },
    })
    .expect("other player builds 2 wood rooms");
    assert_eq!(game.public.players[0].supply.food, food_before + 1);

    // 3. Other player builds a clay room -> E049 does NOT trigger (E049-not-triggered).
    game.start_round().expect("next round");
    let food_before = game.public.players[0].supply.food;
    game.public.players[1].house = House::Clay;
    game.public.players[1].supply.clay = 5;
    game.public.players[1].supply.reed = 2;
    game.public.active_player = 1;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![2],
            stables: vec![],
        },
    })
    .expect("other player builds clay room");
    assert_eq!(game.public.players[0].supply.food, food_before);
}

#[test]
fn a093_bed_maker_offers_single_family_growth_after_room_build() {
    let mut game = new_game_with_cards(&["A093"], &[], 2);
    play_occupation(&mut game, 0, "A093");

    // Build 2 rooms at once with 2 wood + 2 grain leftover:
    // pauses ONCE for A093 (BGA bug #98124 / A093-boundary).
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 12;
    game.public.players[0].supply.reed = 4;
    game.public.players[0].supply.grain = 2;

    let transition = game
        .apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1, 6],
                    stables: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("apply_with_plans");

    let pending = match transition {
        Transition::Paused(p) => p,
        Transition::Completed => panic!("expected A093 AfterRoomConstructionFamilyGrowth pause"),
    };
    assert_eq!(pending.player, 0);
    assert!(matches!(
        pending.kind,
        PendingKind::AfterRoomConstructionFamilyGrowth { ref source_card, .. }
            if source_card == "A093"
    ));

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::AfterRoomConstructionFamilyGrowth {
            take: true,
        })
        .expect("resume after taking A093");
    assert!(
        matches!(resumed, Transition::Completed),
        "building 2 rooms must grant at most 1 Family Growth"
    );
    assert_eq!(game.public.players[0].rooms(), 4);
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].newborns, 1);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.grain, 1);
}

#[test]
fn a093_bed_maker_decline_and_non_trigger_cases() {
    let mut game = new_game_with_cards(&["A093"], &[], 2);
    play_occupation(&mut game, 0, "A093");

    // Decline option leaves wood/grain/family untouched.
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 6;
    game.public.players[0].supply.reed = 2;
    game.public.players[0].supply.grain = 1;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![1],
                    stables: vec![],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("build 1 room");
    assert!(matches!(transition, Transition::Paused(_)));

    let resumed = game
        .resolve_pending_and_resume(PendingResolution::AfterRoomConstructionFamilyGrowth {
            take: false,
        })
        .expect("decline A093");
    assert!(matches!(resumed, Transition::Completed));
    assert_eq!(game.public.players[0].family, 2);
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.grain, 1);

    // Building only a stable (0 rooms) does NOT pause for A093.
    game.start_round().expect("next round");
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 3;
    game.public.players[0].supply.grain = 1;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::FarmExpansion,
                detail: Detail::Build {
                    rooms: vec![],
                    stables: vec![10],
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("build stable only");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(game.public.players[0].family, 2);
}

#[test]
fn a014_carpenters_hammer_discounts_two_or_more_rooms_by_house_type() {
    // Wood house: 2 rooms cost 10-2=8 wood and 4-2=2 reed (A014-normal).
    let mut game = new_game_with_cards(&["A014"], &[], 2);
    game.public.players[0].supply.wood = 1;
    play_minor(&mut game, 0, "A014");

    game.public.active_player = 0;
    game.public.players[0].supply.wood = 8;
    game.public.players[0].supply.reed = 2;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1, 6],
            stables: vec![],
        },
    })
    .expect("build 2 wood rooms with A014 discount");
    assert_eq!(game.public.players[0].rooms(), 4);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);

    // Building 1 wood room alone gets NO discount (A014-not-triggered).
    game.start_round().expect("next round");
    game.public.active_player = 0;
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.reed = 2;
    game.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![2],
            stables: vec![],
        },
    })
    .expect("build 1 wood room without discount");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.reed, 0);

    // Stone house: 2 rooms cost 10-4=6 stone and 4-2=2 reed (A014-stone).
    let mut stone_game = new_game_with_cards(&["A014"], &[], 2);
    stone_game.public.players[0].supply.wood = 1;
    play_minor(&mut stone_game, 0, "A014");
    stone_game.public.players[0].house = House::Stone;
    stone_game.public.players[0].supply.stone = 6;
    stone_game.public.players[0].supply.reed = 2;
    stone_game.public.active_player = 0;
    stone_game
        .apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1, 6],
                stables: vec![],
            },
        })
        .expect("build 2 stone rooms with A014 discount");
    assert_eq!(stone_game.public.players[0].rooms(), 4);
    assert_eq!(stone_game.public.players[0].supply.stone, 0);
    assert_eq!(stone_game.public.players[0].supply.reed, 0);
}
