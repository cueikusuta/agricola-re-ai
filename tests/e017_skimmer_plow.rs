//! E017 地ならし鋤 (Skimmer Plow) tests.
//!
//! Two printed effects:
//! 1. Every Farmland / Cultivation use plows 2 fields instead of 1.
//! 2. Every sow places 1 fewer good on each sown field.
//!
//! The plow half uses the generic `PlowField` vocabulary with an
//! `AfterWorkerSpaces` trigger and `amount: 1` ADDITIONAL field, i.e. 2 total
//! instead of the default 1; the sow half is the new
//! `PassiveRule::SowFieldGoodsReduction { per_field: 1 }` rule, consumed by
//! `engine::sow` through `Player::sow_yield_delta`.

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    verified_after_worker_space_cards, CardDefinition, CardEffect, CardKind, CardRequirement,
    PassiveRule, PlowFieldTrigger,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

/// The only card this test file cares about.
const TARGET: &str = "E017";

fn e017_definition() -> CardDefinition {
    verified_after_worker_space_cards()
        .into_iter()
        .find(|card| card.id == TARGET)
        .expect("E017 must be defined in verified_after_worker_space_cards")
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("E017FILL_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    }
}

fn game_with_e017() -> Game {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, 2, true);
    let mut card_set = card_set_from_pool(&registry, &pool);
    if !card_set.definitions.iter().any(|c| c.id == TARGET) {
        card_set.definitions.push(e017_definition());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .count();
        for i in count..14 {
            card_set.definitions.push(filler_card(kind, i));
        }
    }
    card_set.validate(2).expect("card set is valid");
    Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .expect("game builds")
}

/// Move E017 into `owner`'s played area, then run the on-play effects exactly
/// as a real play does (the passive rule lowers `sow_yield_delta`).
fn setup(card_id: &str) -> (Game, usize) {
    let mut game = game_with_e017();
    let owner = game.public.active_player;
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[owner]
        .played_cards
        .push(card_id.to_string());
    agricola_re_ai::cards::apply_on_play_effects(
        &game.card_set,
        &mut game.public.players[owner],
        card_id,
    )
    .expect("E017 on-play effects apply");
    (game, owner)
}

fn dispatch_aw(
    game: &mut Game,
    player: usize,
    space: Space,
    start_player: usize,
) -> Result<Transition, String> {
    dispatch_after_worker(
        &game.card_set,
        player,
        space,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        start_player,
        &game.public.used,
        &mut game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
        &mut game.public.well_food_schedule,
    )
}

fn stamp_and_resolve(game: &mut Game, resolution: PendingResolution) -> Result<Transition, String> {
    let hash = game.state_hash();
    if let Some(pending) = game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
    game.resolve_pending_and_resume(resolution)
}

fn plow_sites(game: &Game) -> Vec<usize> {
    match &game.pending().expect("a pending decision").kind {
        PendingKind::PlowFields { valid_sites, .. } => valid_sites.clone(),
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

fn pending_plow_amount(game: &Game) -> u32 {
    match &game.pending().expect("a pending decision").kind {
        PendingKind::PlowFields { amount, .. } => *amount,
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

fn field_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

/// Deterministic round-card swap (fixed seed, same helper the farm_crops tests use).
fn reveal(g: &mut Game, card: RoundCard) {
    if g.public.revealed[0] == card {
        return;
    }
    let at = g.hidden_round_deck.iter().position(|&x| x == card).unwrap();
    let old = g.public.revealed[0];
    g.public.revealed[0] = card;
    g.hidden_round_deck[at] = old;
}

#[test]
fn e017_is_registered_and_carries_the_printed_shape() {
    let registry = build_default_registry().expect("default registry builds");
    let card = registry
        .get_by_external(TARGET)
        .expect("E017 must be reachable through the registry")
        .to_card_definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )),
        "printed prerequisite: 2+ occupations"
    );
    // The plow half: the generic optional-plow vocabulary with amount 1
    // ADDITIONAL field, so 2 total instead of the default 1.
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: None,
            } if spaces == &vec![Space::Farmland, Space::Cultivation]
        )),
        "E017 must use PlowField/AfterWorkerSpaces for the +1 plow"
    );
    // The sow half: the new passive rule.
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Passive {
                rule: PassiveRule::SowFieldGoodsReduction { per_field: 1 }
            }
        )),
        "E017 must carry the sow-reduction passive rule"
    );
}

#[test]
fn e017_offers_one_extra_plow_on_every_farmland_use() {
    let (mut game, owner) = setup(TARGET);
    let before = field_count(&game, owner);
    let transition = dispatch_aw(&mut game, owner, Space::Farmland, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let sites = plow_sites(&game);
    assert_eq!(
        pending_plow_amount(&game),
        1,
        "E017 offers exactly 1 additional field"
    );

    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        field_count(&game, owner),
        before + 1,
        "one extra field plowed"
    );
    assert!(matches!(
        game.public.players[owner].farm[sites[0]].tile,
        Tile::Field { .. }
    ));
}

#[test]
fn e017_offers_one_extra_plow_on_every_cultivation_use() {
    let (mut game, owner) = setup(TARGET);
    let before = field_count(&game, owner);
    let transition = dispatch_aw(&mut game, owner, Space::Cultivation, 0).unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let sites = plow_sites(&game);
    assert_eq!(pending_plow_amount(&game), 1);

    stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(field_count(&game, owner), before + 1);
    assert!(matches!(
        game.public.players[owner].farm[sites[0]].tile,
        Tile::Field { .. }
    ));
}

#[test]
fn e017_fires_for_non_start_players_too() {
    // Unlike A018 車輪鋤 (first person of the round only), E017 is an
    // every-use effect with no start-player gate.
    let (mut game, owner) = setup(TARGET);
    let transition = dispatch_aw(&mut game, owner, Space::Farmland, 1).unwrap();
    assert!(
        matches!(transition, Transition::Paused(_)),
        "E017 must fire for any player, not only the start player"
    );
}

#[test]
fn e017_decline_leaves_the_extra_field_unplowed() {
    let (mut game, owner) = setup(TARGET);
    let before = field_count(&game, owner);
    dispatch_aw(&mut game, owner, Space::Farmland, 0).unwrap();
    assert!(!plow_sites(&game).is_empty());

    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        field_count(&game, owner),
        before,
        "declining plows nothing extra"
    );
}

#[test]
fn e017_fires_repeatedly_each_use() {
    let (mut game, owner) = setup(TARGET);
    for expected_extra in 1..=2u64 {
        let before = field_count(&game, owner);
        let transition = dispatch_aw(&mut game, owner, Space::Farmland, 0).unwrap();
        assert!(
            matches!(transition, Transition::Paused(_)),
            "use #{expected_extra} must still offer the plow"
        );
        stamp_and_resolve(
            &mut game,
            PendingResolution::PlowFields {
                site_indices: vec![0],
            },
        )
        .unwrap();
        assert_eq!(field_count(&game, owner), before + 1);
    }
}

#[test]
fn e017_is_silent_on_other_worker_spaces() {
    let (mut game, owner) = setup(TARGET);
    let transition = dispatch_aw(&mut game, owner, Space::Forest, 0).unwrap();
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none());
}

#[test]
fn e017_sow_starts_grain_one_good_lower() {
    let (mut game, owner) = setup(TARGET);
    reveal(&mut game, RoundCard::GrainUtilization);
    game.public.players[owner].farm[13].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[owner].supply.set(Good::Grain, 5);

    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 13,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();

    // The sowing payment is still exactly 1 grain per field.
    assert_eq!(game.public.players[owner].supply.grain, 4);
    // The field starts with 2 grain instead of the normal 3.
    assert_eq!(
        game.public.players[owner].farm[13].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        },
        "E017: each sown field receives 1 fewer good (3 -> 2)"
    );
}

#[test]
fn e017_sow_starts_vegetable_one_good_lower() {
    let (mut game, owner) = setup(TARGET);
    reveal(&mut game, RoundCard::GrainUtilization);
    game.public.players[owner].farm[13].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[owner].supply.set(Good::Vegetable, 5);

    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 13,
                crop: Crop::Vegetable,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();

    assert_eq!(game.public.players[owner].supply.vegetable, 4);
    assert_eq!(
        game.public.players[owner].farm[13].tile,
        Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        },
        "E017: each sown field receives 1 fewer good (2 -> 1)"
    );
}

#[test]
fn e017_reduction_applies_through_cultivation_sows_too() {
    let (mut game, owner) = setup(TARGET);
    reveal(&mut game, RoundCard::Cultivation);
    game.public.players[owner].farm[13].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[owner].farm[14].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[owner].supply.set(Good::Grain, 5);

    game.apply(Action {
        space: Space::Cultivation,
        detail: Detail::Cultivate {
            plow: None,
            plantings: vec![Plant {
                cell: 13,
                crop: Crop::Grain,
                extra: false,
            }],
        },
    })
    .unwrap();

    assert_eq!(game.public.players[owner].supply.grain, 4);
    assert_eq!(
        game.public.players[owner].farm[13].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        },
        "the same sow reduction applies on the Cultivation space"
    );
}

#[test]
fn normal_sow_keeps_the_full_starting_stack() {
    // Control: without E017 the sow multipliers are untouched.
    let mut game = game_with_e017();
    let player = game.public.active_player;
    reveal(&mut game, RoundCard::GrainUtilization);
    game.public.players[player].farm[13].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[player].supply.set(Good::Grain, 5);

    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 13,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    })
    .unwrap();

    assert_eq!(game.public.players[player].supply.grain, 4);
    assert_eq!(
        game.public.players[player].farm[13].tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        },
        "no E017 in play: the normal grain sow stack is 3"
    );
}
