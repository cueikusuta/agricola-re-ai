//! E017 地ならし鋤 (Skimmer Plow) tests.
//!
//! Two printed effects:
//! 1. Every Farmland / Cultivation use plows 2 fields instead of 1.
//! 2. Every sow places 1 fewer good on each sown field.
//!
//! The plow half enables the ordinary action's optional ordered field pair,
//! before Cultivation starts sowing. The other passive reduces crop yield.

use agricola_re_ai::cards::{
    verified_band_e_cards, CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule,
};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, RoundCard, Space, Tile};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

/// The only card this test file cares about.
const TARGET: &str = "E017";

fn e017_definition() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == TARGET)
        .expect("E017 must be defined in verified_band_e_cards")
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
    let pool = CardPool::new(&registry, 2);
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
    let game = game_with_e017();
    let owner = game.public.active_player;
    setup_for(game, card_id, owner)
}

fn setup_for(mut game: Game, card_id: &str, owner: usize) -> (Game, usize) {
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
    assert!(card.effects.contains(&CardEffect::Passive {
        rule: PassiveRule::OrderedPlowPair,
    }));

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

fn work(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail }).unwrap();
}

fn choose_two(game: &mut Game, space: Space) -> [usize; 2] {
    let [a, b] = game.detail_hints(space).skimmer_plow_pairs[0];
    let detail = match space {
        Space::Farmland => Detail::PlowTwo { cells: [a, b] },
        Space::Cultivation => Detail::CultivateTwo {
            cells: [a, b],
            plantings: vec![
                Plant {
                    cell: a,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: b,
                    crop: Crop::Grain,
                    extra: false,
                },
            ],
        },
        _ => panic!("unexpected field space"),
    };
    work(game, space, detail);
    [a, b]
}

#[test]
fn e017_places_two_fields_before_cultivation_sowing() {
    let (mut game, owner) = setup(TARGET);
    reveal(&mut game, RoundCard::Cultivation);
    game.public.players[owner].supply.set(Good::Grain, 2);
    let chosen = choose_two(&mut game, Space::Cultivation);
    for i in chosen {
        assert_eq!(
            game.public.players[owner].farm[i].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2
            }
        );
    }
    assert_eq!(field_count(&game, owner), 2);
    assert_eq!(game.public.players[owner].supply.grain, 0);
    assert!(!game.has_pending(), "no deferred third field");
}

#[test]
fn e017_is_available_again_in_a_new_round() {
    let (mut game, owner) = setup(TARGET);
    choose_two(&mut game, Space::Farmland);
    assert_eq!(field_count(&game, owner), 2);
    work(&mut game, Space::DayLaborer, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, owner);
    choose_two(&mut game, Space::Farmland);
    assert_eq!(field_count(&game, owner), 4);
}

#[test]
fn e017_non_start_player_can_choose_two() {
    let game = game_with_e017();
    let owner = 1 - game.public.start_player;
    let (mut game, owner) = setup_for(game, TARGET, owner);
    assert!(game
        .detail_hints(Space::Farmland)
        .skimmer_plow_pairs
        .is_empty());
    work(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.active_player, owner);
    choose_two(&mut game, Space::Farmland);
    assert_eq!(field_count(&game, owner), 2);
}

#[test]
fn e017_can_decline_second_field_and_does_not_trigger_on_other_spaces() {
    let (mut game, owner) = setup(TARGET);
    assert!(game
        .detail_hints(Space::Forest)
        .skimmer_plow_pairs
        .is_empty());
    work(&mut game, Space::Farmland, Detail::Plow { cell: 14 });
    assert_eq!(field_count(&game, owner), 1);
    assert!(!game.has_pending());
}

#[test]
fn e017_rejects_invalid_pairs_and_pairs_without_played_card() {
    for owned in [false, true] {
        let mut game = if owned {
            setup(TARGET).0
        } else {
            game_with_e017()
        };
        let detail = if owned {
            Detail::PlowTwo { cells: [14, 14] }
        } else {
            Detail::PlowTwo { cells: [14, 13] }
        };
        let snapshot = game.save_json().unwrap();
        assert!(game
            .apply(Action {
                space: Space::Farmland,
                detail
            })
            .is_err());
        assert_eq!(game.save_json().unwrap(), snapshot);
    }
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
