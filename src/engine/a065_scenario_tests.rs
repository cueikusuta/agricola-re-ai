use crate::cards::card_set_for_game;
use crate::engine::{Action, Detail, Plant};
use crate::model::{Config, Crop, Game, Good, Improvement, Space, Tile};

fn a065_game() -> Game {
    let set = card_set_for_game(2, true);
    Game::with_cards(
        Config {
            players: 2,
            seed: 65,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("A065 scenario game")
}

fn grain_sow(cell: usize) -> Action {
    Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    }
}

#[test]
fn a065_grain_is_available_before_the_same_sow_pays_for_its_seed() {
    let mut game = a065_game();
    let owner = game.public.active_player;
    let player = &mut game.public.players[owner];
    player.played_cards.push("A065".into());
    player.supply.grain = 0;
    for cell in &mut player.farm[..3] {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }

    let card = game.card_set.definition("A065").expect("A065 definition");
    assert!(card.cost.is_empty(), "A065 has no play cost");
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        crate::cards::CardEffect::AfterSowGain {
            good: Good::Grain,
            amount: 1,
        }
    )));

    // Starting with no grain makes this a timing assertion: the Sow can only
    // pay its seed if A065's printed pre-sow grain arrives before `sow()`.
    game.execute_work(owner, &grain_sow(0))
        .expect("A065 grain pays for the same sow action");
    assert_eq!(game.public.players[owner].supply.grain, 0);
    assert!(matches!(
        game.public.players[owner].farm[0].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            ..
        }
    ));

    // The benefit is every-use, not a one-time seed: the next unconditional
    // sow gets its own grain before paying for the next field.
    game.public.players[owner].farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.execute_work(owner, &grain_sow(1))
        .expect("A065 repeats on the next Sow action");
    assert_eq!(game.public.players[owner].supply.grain, 0);
    assert!(matches!(
        game.public.players[owner].farm[1].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            ..
        }
    ));
}

#[test]
fn a065_supplies_the_seed_when_sowing_and_baking_together() {
    let mut game = a065_game();
    let owner = game.public.active_player;
    let player = &mut game.public.players[owner];
    player.played_cards.push("A065".into());
    player.improvements.push(Improvement::Fireplace2);
    player.supply.grain = 1;
    let food_before = player.supply.food;
    player.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let Detail::Sow { plantings, .. } = grain_sow(2).detail else {
        unreachable!();
    };
    game.execute_work(
        owner,
        &Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow { plantings, bake: 1 },
        },
    )
    .expect("one grain is baked and A065 supplies the seed");
    let player = &game.public.players[owner];
    assert_eq!(player.supply.grain, 0);
    assert_eq!(player.supply.food, food_before + 2);
    assert!(matches!(
        player.farm[2].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            ..
        }
    ));
}

#[test]
fn a065_does_not_grant_for_baking_only_or_non_sow_actions() {
    let mut game = a065_game();
    let owner = game.public.active_player;
    let player = &mut game.public.players[owner];
    player.played_cards.push("A065".into());
    player.improvements.push(Improvement::Fireplace2);
    player.supply.grain = 1;
    let food_before = player.supply.food;
    game.execute_work(
        owner,
        &Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: Vec::new(),
                bake: 1,
            },
        },
    )
    .expect("baking alone uses only the grain already in supply");
    let card = game.card_set.as_ref();
    let mut player = game.public.players[owner].clone();
    assert_eq!(player.supply.grain, 0, "baking did not trigger A065");
    assert_eq!(player.supply.food, food_before + 2);

    let non_sow = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    crate::sow_hooks::apply_before_sow_gains(card, &mut player, &non_sow)
        .expect("non-sow condition check");
    assert_eq!(player.supply.grain, 0, "unrelated work cannot trigger A065");

    let plow_only = Action {
        space: Space::Cultivation,
        detail: Detail::Cultivate {
            plow: Some(0),
            plantings: vec![],
        },
    };
    crate::sow_hooks::apply_before_sow_gains(card, &mut player, &plow_only)
        .expect("plow-only condition check");
    assert_eq!(
        player.supply.grain, 0,
        "plowing without sowing is outside scope"
    );
}
