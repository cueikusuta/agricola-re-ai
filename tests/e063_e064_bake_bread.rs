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
use agricola_re_ai::model::{Config, Game, RoundCard, Space};

fn set_with_e063_e064() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("basic 2p card set builds");
    for def in verified_band_e_cards() {
        if (def.id == "E063" || def.id == "E064")
            && !set.definitions.iter().any(|c| c.id == def.id)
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
