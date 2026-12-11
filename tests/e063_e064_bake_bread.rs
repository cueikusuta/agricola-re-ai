//! E063 鉄窯 (Iron Oven) / E064 簡易窯 (Simple Oven): before_bake_bread exchange.
//!
//! While the card is in play, the owner's Bake Bread action converts grain at
//! the card's rate instead of the normal conversion:
//!   E063: 1 grain -> 6 food
//!   E064: 1 grain -> 3 food
//!
//! These mirror `data/bga-card-tests/{E063,E064}.json` cases
//! `E063-normal-bake` / `E064-normal-bake` (and the equivalent on-play free
//! bake, which resolves to the same rate once the card is in play).

use agricola_re_ai::cards::{verified_band_e_cards, verified_basic_card_set, CardSet};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Improvement, RoundCard, Space};

fn set_with_e063_e064() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("basic 2p card set builds");
    for def in verified_band_e_cards() {
        if (def.id == "E063" || def.id == "E064") && !set.definitions.iter().any(|c| c.id == def.id)
        {
            set.definitions.push(def);
        }
    }
    set
}

fn game_with_card_in_play(card_id: &str, grain: u32) -> Game {
    let set = set_with_e063_e064();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    game.public.start_player = 0;
    let card = game
        .card_set
        .definition(card_id)
        .unwrap_or_else(|| panic!("{card_id} must be in the card set"))
        .clone();
    // GrainUtilization is a round-card space: reveal it so the bake action is
    // selectable this round.
    game.public
        .revealed
        .push(agricola_re_ai::model::RoundCard::GrainUtilization);
    game.public.players[0]
        .played_cards
        .push(card_id.to_string());
    agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[0], card.points)
        .expect("card points update");
    game.public.players[0].supply.grain = grain;
    game
}

fn bake_one_grain(game: &mut Game) {
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    })
    .expect("bake action applies");
}

#[test]
fn e063_bakes_one_grain_for_six_food() {
    let mut game = game_with_card_in_play("E063", 1);
    let before_food = game.public.players[0].supply.food;
    bake_one_grain(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0, "E063 consumes the grain");
    assert_eq!(p.supply.food, before_food + 6, "E063: 1 grain -> 6 food");
}

#[test]
fn e064_bakes_one_grain_for_three_food() {
    let mut game = game_with_card_in_play("E064", 1);
    let before_food = game.public.players[0].supply.food;
    bake_one_grain(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0, "E064 consumes the grain");
    assert_eq!(p.supply.food, before_food + 3, "E064: 1 grain -> 3 food");
}

#[test]
fn e063_rate_applies_per_grain() {
    let mut game = game_with_card_in_play("E063", 2);
    let before_food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 2,
        },
    })
    .expect("bake two grain applies");
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0, "E063 consumes both grain");
    assert_eq!(p.supply.food, before_food + 12, "E063: 2 grain -> 12 food");
}

#[test]
fn normal_bake_rate_unaffected_without_oven_card() {
    let set = verified_basic_card_set(2).expect("basic 2p card set builds");
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    game.public.start_player = 0;
    // Fireplace2: 1 grain -> 2 food (engine canonical rate).
    game.public.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::Fireplace2);
    game.public.revealed.push(RoundCard::GrainUtilization);
    game.public.players[0].supply.grain = 1;
    let before_food = game.public.players[0].supply.food;
    bake_one_grain(&mut game);
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0, "normal bake consumes the grain");
    assert_eq!(
        p.supply.food,
        before_food + 2,
        "Fireplace2: 1 grain -> 2 food (normal rate unchanged)"
    );
}

#[test]
fn e063_definition_matches_spec() {
    let set = set_with_e063_e064();
    let card = set.definition("E063").expect("E063 defined");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::MinorImprovement);
    assert_eq!(card.points, 2);
    assert_eq!(card.cost, vec![(agricola_re_ai::model::Good::Stone, 3)]);
    assert_eq!(card.effects.len(), 1);
    assert!(matches!(
        card.effects[0],
        agricola_re_ai::cards::CardEffect::BeforeBakeBread {
            give: agricola_re_ai::model::Good::Grain,
            give_amount: 1,
            receive: agricola_re_ai::model::Good::Food,
            receive_amount: 6,
        }
    ));
    let card = set.definition("E064").expect("E064 defined");
    assert_eq!(card.points, 1);
    assert_eq!(card.cost, vec![(agricola_re_ai::model::Good::Clay, 2)]);
    assert!(matches!(
        card.effects[0],
        agricola_re_ai::cards::CardEffect::BeforeBakeBread {
            give: agricola_re_ai::model::Good::Grain,
            give_amount: 1,
            receive: agricola_re_ai::model::Good::Food,
            receive_amount: 3,
        }
    ));
}

/// Zero grain bake returns an error (engine requires sow or bake).
#[test]
fn zero_grain_bake_returns_error() {
    let mut game = game_with_card_in_play("E063", 5);
    let before_food = game.public.players[0].supply.food;
    let result = game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 0,
        },
    });
    assert!(
        result.is_err(),
        "bake 0 grain must fail with 'must sow or bake'"
    );
    assert!(result.unwrap_err().contains("must sow or bake"));
    // State unchanged.
    assert_eq!(game.public.players[0].supply.grain, 5);
    assert_eq!(game.public.players[0].supply.food, before_food);
}

/// Player without grain cannot bake (pay fails).
#[test]
fn no_grain_prevents_bake() {
    let mut game = game_with_card_in_play("E063", 0);
    let before_food = game.public.players[0].supply.food;
    let result = game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    });
    assert!(result.is_err(), "bake with zero grain must fail");
    // State unchanged.
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].supply.food, before_food,
        "food unchanged on failed bake"
    );
}

/// Bake with SowDetailed detail (baking array) applies rate correctly.
#[test]
fn e063_sow_detailed_baking_array_applies_rate() {
    let mut game = game_with_card_in_play("E063", 3);
    let before_food = game.public.players[0].supply.food;
    // Use Detail::SowDetailed with a baking array: 2 entries of 1 grain each.
    // The improvement field is required but ignored when BeforeBakeBread is active.
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::SowDetailed {
            plantings: vec![],
            baking: vec![
                agricola_re_ai::engine::BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                },
                agricola_re_ai::engine::BakeAllocation {
                    improvement: Improvement::Fireplace2,
                    grain: 1,
                },
            ],
        },
    })
    .expect("SowDetailed bake applies");
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 1, "E063 consumes 2 of 3 grain");
    assert_eq!(
        p.supply.food,
        before_food + 12,
        "E063: 2 grain -> 12 food via SowDetailed"
    );
}

/// E063 + ClayOven: BeforeBakeBread rate completely replaces classic oven rate (no mixing).
#[test]
fn e063_with_clay_oven_uses_card_rate_only() {
    let set = set_with_e063_e064();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    game.public.start_player = 0;
    // Add ClayOven improvement (classic rate: 5 food per grain, cap 1).
    game.public.players[0]
        .improvements
        .push(agricola_re_ai::model::Improvement::ClayOven);
    // Add E063 in play.
    game.public.players[0].played_cards.push("E063".to_string());
    let card = game.card_set.definition("E063").unwrap().clone();
    agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[0], card.points)
        .expect("card points update");
    game.public.revealed.push(RoundCard::GrainUtilization);
    game.public.players[0].supply.grain = 2;

    let before_food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 2,
        },
    })
    .expect("bake applies");
    let p = &game.public.players[0];
    // E063 rate (6/grain) fully replaces ClayOven rate (5/grain cap 1).
    // 2 grain * 6 = 12 food, NOT 5 (ClayOven cap) + something.
    assert_eq!(p.supply.grain, 0, "E063 consumes both grain");
    assert_eq!(
        p.supply.food,
        before_food + 12,
        "E063+ClayOven: 2 grain -> 12 food (card rate only)"
    );
}

/// Multiple E063/E064 cards in play: first in played_cards order wins.
#[test]
fn multiple_oven_cards_first_in_played_order_wins() {
    let set = set_with_e063_e064();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    game.public.start_player = 0;
    // Play E064 FIRST, then E063.
    game.public.players[0].played_cards.push("E064".to_string());
    game.public.players[0].played_cards.push("E063".to_string());
    for cid in ["E064", "E063"] {
        let card = game.card_set.definition(cid).unwrap().clone();
        agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[0], card.points)
            .expect("card points update");
    }
    game.public.revealed.push(RoundCard::GrainUtilization);
    game.public.players[0].supply.grain = 1;

    let before_food = game.public.players[0].supply.food;
    bake_one_grain(&mut game);
    let p = &game.public.players[0];
    // E063 is second in played_cards but first matching BeforeBakeBread effect (E063 is checked after E064).
    // Wait - the implementation iterates played_cards in order and returns first match.
    // E064 is first, so its rate (3) should win.
    assert_eq!(
        p.supply.food,
        before_food + 3,
        "First card in played_cards (E064) wins -> 3 food"
    );

    // Now reverse order: E063 first, then E064.
    let mut game2 = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set_with_e063_e064(),
    )
    .expect("game builds");
    game2.public.active_player = 0;
    game2.public.start_player = 0;
    game2.public.players[0]
        .played_cards
        .push("E063".to_string());
    game2.public.players[0]
        .played_cards
        .push("E064".to_string());
    for cid in ["E063", "E064"] {
        let card = game2.card_set.definition(cid).unwrap().clone();
        agricola_re_ai::cards::update_card_points_on_play(
            &mut game2.public.players[0],
            card.points,
        )
        .expect("card points update");
    }
    game2.public.revealed.push(RoundCard::GrainUtilization);
    game2.public.players[0].supply.grain = 1;

    let before_food2 = game2.public.players[0].supply.food;
    game2
        .apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("bake applies");
    let p2 = &game2.public.players[0];
    assert_eq!(
        p2.supply.food,
        before_food2 + 6,
        "First card in played_cards (E063) wins -> 6 food"
    );
}

/// Owner scope: other players' bake actions use normal rate.
#[test]
fn oven_card_only_affects_owner() {
    let set = set_with_e063_e064();

    // Test P0 (owner) gets E063 rate
    {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            set.clone(),
        )
        .expect("game builds");
        game.public.active_player = 0;
        game.public.start_player = 0;
        game.public.players[0].played_cards.push("E063".to_string());
        let card = game.card_set.definition("E063").unwrap().clone();
        agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[0], card.points)
            .expect("card points update");
        game.public.revealed.push(RoundCard::GrainUtilization);
        game.public.players[0].supply.grain = 1;

        let before_food0 = game.public.players[0].supply.food;
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("P0 bake applies");
        assert_eq!(
            game.public.players[0].supply.food,
            before_food0 + 6,
            "P0 (owner) gets E063 rate: 6 food"
        );
    }

    // Test P1 (non-owner) gets normal Fireplace2 rate (2 food)
    {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("game builds");
        game.public.active_player = 1;
        game.public.start_player = 0;
        // P0 has E063 in play (but P1 is active)
        game.public.players[0].played_cards.push("E063".to_string());
        let card = game.card_set.definition("E063").unwrap().clone();
        agricola_re_ai::cards::update_card_points_on_play(&mut game.public.players[0], card.points)
            .expect("card points update");
        game.public.revealed.push(RoundCard::GrainUtilization);
        game.public.players[1].supply.grain = 1;
        // Give P1 a Fireplace2 for normal bake rate
        game.public.players[1]
            .improvements
            .push(Improvement::Fireplace2);

        let before_food1 = game.public.players[1].supply.food;
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![],
                bake: 1,
            },
        })
        .expect("P1 bake applies");
        assert_eq!(
            game.public.players[1].supply.food,
            before_food1 + 2,
            "P1 (non-owner) gets normal rate: 2 food"
        );
    }
}

/// On-play free bake uses the modified rate once card is in play.
/// Note: on-play free bake grant_action is not yet implemented in engine (Phase 3 debt).
/// This test documents the expected behavior once implemented.
#[test]
#[ignore = "on-play free bake not yet implemented (Phase 3 debt)"]
fn e063_on_play_free_bake_uses_card_rate() {
    let set = set_with_e063_e064();
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 42,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game builds");
    game.public.active_player = 0;
    game.public.start_player = 0;
    game.public.revealed.push(RoundCard::GrainUtilization);
    game.public.players[0].supply.grain = 1;
    game.public.players[0].supply.stone = 3; // Cost for E063.

    // Play E063 from hand (cost 3 stone).
    // On-play effect: free bake_bread action using the card's rate.
    // Expected: 1 grain -> 6 food (E063 rate).
    let before_food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E063".to_string(),
        },
    })
    .expect("E063 play applies");
    // After play, card is in played_cards, on-play free bake should have fired.
    let p = &game.public.players[0];
    assert_eq!(p.supply.grain, 0, "on-play bake consumes the grain");
    assert_eq!(
        p.supply.food,
        before_food + 6,
        "on-play free bake uses E063 rate: 6 food"
    );
}
