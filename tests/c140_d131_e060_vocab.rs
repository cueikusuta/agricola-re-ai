//! C140 包装の達人 / D131 職人技術奨励者 / E060 軍手: engine wiring tests for
//! the three vocabulary mechanisms contract-checked in
//! `data/bga-card-tests/{C140,D131,E060}.json`.
//!
//! - C140 `ReplaceMinorActionWithBakeBread`: the Bake Bread action replaces a
//!   gained "Minor Improvement" action (MeetingPlace, or MajorImprovement used
//!   with PlayMinor), consumes the space, and requires grain + a baking
//!   improvement.
//! - D131 `AllowMajorViaMinorBottomRow`: bottom-row major improvements
//!   (ClayOven/StoneOven/Joinery/Pottery/Basketry) are buildable via the
//!   MeetingPlace action at the normal cost; other rows stay exclusive to the
//!   MajorImprovement action.
//! - E060 `OccupationCostFoodSubstitution`: only the Lessons/ExtraLessons fee
//!   (2 food at ExtraLessons in 3p) may be paid as 1 building material; the
//!   printed cost, any other fee, and any invalid request fall back to the
//!   normal food payment.

use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Space};

fn card(
    id: &str,
    kind: CardKind,
    effects: Vec<agricola_re_ai::cards::CardEffect>,
) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind,
        cost: vec![],
        points: 0,
        effects,
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn vocab_set() -> CardSet {
    use agricola_re_ai::cards::CardEffect::*;
    let mut definitions = vec![
        card(
            "C140",
            CardKind::Occupation,
            vec![
                OnPlayGain {
                    good: Good::Grain,
                    amount: 1,
                },
                Passive {
                    rule: agricola_re_ai::cards::PassiveRule::ReplaceMinorActionWithBakeBread,
                },
            ],
        ),
        card(
            "D131",
            CardKind::Occupation,
            vec![
                OnPlayGain {
                    good: Good::Stone,
                    amount: 1,
                },
                Passive {
                    rule: agricola_re_ai::cards::PassiveRule::AllowMajorViaMinorBottomRow,
                },
            ],
        ),
        card(
            "E060",
            CardKind::MinorImprovement,
            vec![
                OnPlayGain {
                    good: Good::Food,
                    amount: 1,
                },
                Passive {
                    rule: agricola_re_ai::cards::PassiveRule::OccupationCostFoodSubstitution {
                        max_food: 2,
                    },
                },
            ],
        ),
    ];
    for i in 0..24 {
        definitions.push(card(&format!("FILL_OCC_{i}"), CardKind::Occupation, vec![]));
    }
    for i in 0..24 {
        definitions.push(card(
            &format!("FILL_MIN_{i}"),
            CardKind::MinorImprovement,
            vec![],
        ));
    }
    CardSet { definitions }
}

/// 3-player game whose seat-0 hand carries C140, D131 and E060.
fn game3() -> Game {
    let mut seat0: Vec<String> = ["C140", "D131", "E060"]
        .iter()
        .map(|id| id.to_string())
        .collect();
    seat0.extend((0..5).map(|i| format!("FILL_OCC_{i}")));
    seat0.extend((0..6).map(|i| format!("FILL_MIN_{i}")));
    let seat1: Vec<String> = (7..14)
        .map(|i| format!("FILL_OCC_{i}"))
        .chain((7..14).map(|i| format!("FILL_MIN_{i}")))
        .collect();
    let seat2: Vec<String> = (14..21)
        .map(|i| format!("FILL_OCC_{i}"))
        .chain((14..21).map(|i| format!("FILL_MIN_{i}")))
        .collect();
    let config = Config {
        seed: 7,
        additional_action_space_enabled: false,
        players: 3,
    };
    Game::with_cards_and_hands_with_start_player(config, vocab_set(), vec![seat0, seat1, seat2], 0)
        .expect("valid vocabulary game")
}

/// Fill the other seats' turns with Forest placements until seat 0 acts again
/// (the round auto-advances once every worker is placed).
fn pass_to_seat0(game: &mut Game) {
    // Accumulation spaces hold up to two workers each, so the fillers rotate
    // over every still-unused simple space instead of one fixed space.
    const FILLERS: [Space; 7] = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::Grove,
        Space::Hollow,
    ];
    let mut guard = 0;
    while game.public.active_player != 0 {
        let space = FILLERS
            .into_iter()
            .find(|s| !game.public.used.contains(s) && game.available_spaces().contains(s))
            .expect("an unused filler space must exist");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("filler placement must be legal");
        guard += 1;
        assert!(guard < 24, "seat-0 turn never returned");
    }
}

/// Seat 0 plays `card_id` through Lessons (fee 0 for the first occupation).
fn play_occupation(game: &mut Game, card_id: &str) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("Lessons {card_id} must be legal: {e}"));
    pass_to_seat0(game);
}

/// Seat 0 buys `improvement` on the MajorImprovement space.
fn buy_improvement(game: &mut Game, improvement: Improvement) {
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement,
            instant_bake: 0,
        },
    })
    .unwrap_or_else(|e| panic!("buy {improvement:?} must be legal: {e}"));
    pass_to_seat0(game);
}

#[test]
fn c140_bake_bread_replaces_minor_improvement_at_meetingplace() {
    let mut game = game3();
    game.public.players[0].supply.clay = 3;
    buy_improvement(&mut game, Improvement::Fireplace2);
    play_occupation(&mut game, "C140");
    assert_eq!(game.public.players[0].supply.grain, 1, "C140 on-play grain");

    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::BakeBreadInsteadOfMinor { bake: 1 },
    })
    .expect("C140 owner may take Bake Bread instead of the Minor Improvement action");
    assert_eq!(game.public.players[0].supply.grain, 0, "grain baked");
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 2,
        "fireplace bakes 1 grain into 2 food"
    );
    assert!(
        game.public.used.contains(&Space::MeetingPlace),
        "space consumed"
    );
    assert_eq!(
        game.public.start_player, 0,
        "MeetingPlace marker still granted"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .all(|id| id != "FILL_MIN_0"),
        "no minor improvement was played instead"
    );
}

#[test]
fn c140_bake_bread_replaces_minor_at_major_improvement_space() {
    let mut game = game3();
    game.public.players[0].supply.clay = 3;
    buy_improvement(&mut game, Improvement::Fireplace2);
    play_occupation(&mut game, "C140");

    let food_before = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::BakeBreadInsteadOfMinor { bake: 1 },
    })
    .expect("MajorImprovement with PlayMinor is also a Minor Improvement action");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
    assert!(game.public.used.contains(&Space::MajorImprovement));
}

#[test]
fn c140_bake_bread_requires_the_played_card_grain_and_oven() {
    // Without C140 played the replacement is illegal even with oven + grain.
    let mut game = game3();
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.grain = 1;
    buy_improvement(&mut game, Improvement::Fireplace2);
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::BakeBreadInsteadOfMinor { bake: 1 },
        })
        .is_err());

    // With C140 played but no grain the replacement is illegal.
    let mut game = game3();
    game.public.players[0].supply.clay = 3;
    buy_improvement(&mut game, Improvement::Fireplace2);
    play_occupation(&mut game, "C140");
    game.public.players[0].supply.grain = 0;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::BakeBreadInsteadOfMinor { bake: 1 },
        })
        .is_err());

    // With C140 played and grain but no baking improvement it stays illegal.
    let mut game = game3();
    play_occupation(&mut game, "C140");
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::BakeBreadInsteadOfMinor { bake: 1 },
        })
        .is_err());
}

#[test]
fn d131_bottom_row_majors_are_buildable_via_meetingplace() {
    let mut game = game3();
    play_occupation(&mut game, "D131");
    assert_eq!(game.public.players[0].supply.stone, 1, "D131 on-play stone");
    assert!(
        game.public
            .improvement_market
            .contains(&Improvement::Joinery),
        "Joinery starts in the improvement market"
    );

    // Joinery costs 2 wood + 2 stone (engine cost table); D131's on-play
    // stone covers one of the two.
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 2;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement: Improvement::Joinery,
            instant_bake: 0,
        },
    })
    .expect("D131 lets the owner build the bottom-row Joinery via MeetingPlace");
    assert_eq!(game.public.players[0].supply.wood, 0, "normal cost paid");
    assert_eq!(game.public.players[0].supply.stone, 0, "normal cost paid");
    assert!(!game
        .public
        .improvement_market
        .contains(&Improvement::Joinery));
    assert!(game.public.used.contains(&Space::MeetingPlace));

    // The other bottom-row production improvements (ClayOven, StoneOven) are
    // offered on the same terms.
    let mut game = game3();
    play_occupation(&mut game, "D131");
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.stone = 1;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement: Improvement::ClayOven,
            instant_bake: 0,
        },
    })
    .expect("ClayOven is a bottom-row major improvement");
    assert!(!game
        .public
        .improvement_market
        .contains(&Improvement::ClayOven));
}

#[test]
fn d131_top_row_and_unaffordable_buys_stay_illegal() {
    // Fireplace (top row) is refused at MeetingPlace even with D131.
    let mut game = game3();
    play_occupation(&mut game, "D131");
    game.public.players[0].supply.clay = 3;
    game.public.players[0].supply.stone = 1;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0
            },
        })
        .is_err());

    // Well (top row) is refused as well.
    let mut game = game3();
    play_occupation(&mut game, "D131");
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 1;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0
            },
        })
        .is_err());

    // Without D131 even the bottom row is refused (no passive, no play).
    let mut game = game3();
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 2;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0
            },
        })
        .is_err());

    // With D131 the normal cost still applies (2 wood + 2 stone for Joinery).
    let mut game = game3();
    play_occupation(&mut game, "D131");
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 0;
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0
            },
        })
        .is_err());
}

#[test]
fn e060_substitutes_one_building_material_for_the_two_food_fee() {
    let mut game = game3();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E060".to_string(),
        },
    })
    .expect("E060 plays through MeetingPlace");
    pass_to_seat0(&mut game);

    // ExtraLessons in 3p charges a 2-food fee; 1 wood substitutes it.
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.wood = 1;
    game.apply(Action {
        space: Space::ExtraLessons,
        detail: Detail::PlayOccupationWithCostSubstitution {
            card_id: "FILL_OCC_0".to_string(),
            substitute_material: Some(Good::Wood),
        },
    })
    .expect("E060 owner may pay the 2-food fee with 1 wood");
    assert_eq!(game.public.players[0].supply.food, 2, "fee substituted");
    assert_eq!(game.public.players[0].supply.wood, 0, "material paid");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "FILL_OCC_0"));
}

#[test]
fn e060_substitution_is_optional_and_falls_back_when_invalid() {
    // substitute: None -> normal 2-food payment.
    let mut game = game3();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E060".to_string(),
        },
    })
    .unwrap();
    pass_to_seat0(&mut game);
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.wood = 1;
    game.apply(Action {
        space: Space::ExtraLessons,
        detail: Detail::PlayOccupationWithCostSubstitution {
            card_id: "FILL_OCC_0".to_string(),
            substitute_material: None,
        },
    })
    .expect("paying food normally stays legal");
    assert_eq!(game.public.players[0].supply.food, 0, "fee paid in food");
    assert_eq!(game.public.players[0].supply.wood, 1, "material untouched");

    // Non-building material and missing material both fall back to food.
    for substitute in [Some(Good::Food), Some(Good::Wood)] {
        let mut game = game3();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "E060".to_string(),
            },
        })
        .unwrap();
        pass_to_seat0(&mut game);
        if substitute == Some(Good::Wood) {
            game.public.players[0].supply.wood = 0; // not in supply
        }
        game.public.players[0].supply.food = 2;
        game.apply(Action {
            space: Space::ExtraLessons,
            detail: Detail::PlayOccupationWithCostSubstitution {
                card_id: "FILL_OCC_0".to_string(),
                substitute_material: substitute,
            },
        })
        .expect("invalid substitution requests fall back to the normal payment");
        assert_eq!(game.public.players[0].supply.food, 0, "fee paid in food");
    }

    // Without E060 the substitution request falls back to food as well.
    let mut game = game3();
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.wood = 1;
    game.apply(Action {
        space: Space::ExtraLessons,
        detail: Detail::PlayOccupationWithCostSubstitution {
            card_id: "FILL_OCC_0".to_string(),
            substitute_material: Some(Good::Wood),
        },
    })
    .expect("no E060 -> normal payment");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.wood, 1);
}

#[test]
fn e060_does_not_substitute_a_one_food_lessons_fee() {
    // Lessons fee is 1 for the second occupation; 1 food cannot be
    // substituted (ratio is 2 food = 1 material), so the request falls back.
    let mut game = game3();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E060".to_string(),
        },
    })
    .unwrap();
    pass_to_seat0(&mut game);
    play_occupation(&mut game, "FILL_OCC_0");
    game.public.players[0].supply.food = 1;
    game.public.players[0].supply.wood = 1;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationWithCostSubstitution {
            card_id: "FILL_OCC_1".to_string(),
            substitute_material: Some(Good::Wood),
        },
    })
    .expect("fee 1 falls back to the normal food payment");
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "1 food fee paid in food"
    );
    assert_eq!(game.public.players[0].supply.wood, 1, "material untouched");
}
