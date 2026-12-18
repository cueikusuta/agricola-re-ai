//! End-to-end tests for the `other.kind: substitute_cost` foundation and its
//! verified `bga_checked` solo-unlock cards:
//! - A016 踏み粘土 (Rammed Clay): on play gain 1 clay; clay may substitute for
//!   wood when building fences (unlimited per action, mixed wood+clay allowed).
//! - D117 木の専門家 (Wood Expert): on play gain 2 wood; up to 2 wood in an
//!   improvement's cost may be replaced by a single food.

use agricola_re_ai::cards::{
    affordable as card_affordable, verified_band_a_cards, verified_band_d_cards,
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, CardSet, PassiveRule,
    PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Config, CostSubstitutionRule, CostSubstitutionScope, Good, Improvement, Player, RoundCard,
    Space,
};
use agricola_re_ai::Game;

fn find_card(defs: Vec<CardDefinition>, id: &str) -> CardDefinition {
    defs.into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id} must be defined in its band pool"))
}

fn game_with_extra_cards(seed: u64, extra: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_basic_card_set(2).unwrap().definitions;
    for card in extra {
        if !definitions.iter().any(|existing| existing.id == card.id) {
            definitions.push(card);
        }
    }
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, CardSet { definitions }).unwrap();
    game.public.active_player = 0;
    game
}

/// Swap `card` into the revealed round-1 slot while preserving the round-deck partition
/// (`revealed.len() == round` and every round card appears once).
fn reveal_round_card(game: &mut Game, card: RoundCard) {
    if game.public.revealed.contains(&card) {
        return;
    }
    if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == card) {
        let displaced = game.public.revealed[0];
        game.public.revealed[0] = card;
        game.hidden_round_deck[pos] = displaced;
    }
}

/// Ensure `card_id` is in `player`'s hand while preserving the card location invariant
/// (every card in `CardSet` resides in exactly one zone).
fn ensure_in_hand(game: &mut Game, player: usize, card_id: &str) {
    if game.cards.hands[player].iter().any(|c| c == card_id) {
        return;
    }
    for hand in &mut game.cards.hands {
        hand.retain(|c| c != card_id);
    }
    game.cards.undealt.retain(|c| c != card_id);
    for p in &mut game.public.players {
        p.played_cards.retain(|c| c != card_id);
    }
    game.cards.hands[player].push(card_id.to_owned());
}

#[test]
fn a016_on_play_gains_clay_and_substitutes_clay_for_all_fences() {
    let a016 = find_card(verified_band_a_cards(), "A016");
    let mut game = game_with_extra_cards(101, vec![a016]);
    ensure_in_hand(&mut game, 0, "A016");
    reveal_round_card(&mut game, RoundCard::Fencing);
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.clay = 3;

    // Play A016 via MeetingPlace: immediately gains 1 clay (3 -> 4).
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_owned(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.clay, 4);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "A016"));

    // Advance turn back to player 0.
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // With 0 wood and 4 clay, Fencing must be legal and fence_hints must reflect clay budget.
    assert!(game.legal_spaces().contains(&Space::Fencing));
    assert!(!game.fence_hints().proposals.is_empty());

    // Build a 1-cell pasture (4 fences) paying 0 wood + 4 clay (A016-substitute).
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2]],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].fences.len(), 4);
    assert_eq!(game.public.players[0].pastures.len(), 1);
    game.validate().unwrap();
}

#[test]
fn a016_allows_mixed_wood_and_clay_and_respects_free_fence_wood() {
    let a016 = find_card(verified_band_a_cards(), "A016");
    let mut game = game_with_extra_cards(102, vec![a016]);
    ensure_in_hand(&mut game, 0, "A016");
    reveal_round_card(&mut game, RoundCard::Fencing);
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.clay = 2;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_owned(),
        },
    })
    .unwrap();
    // On-play gain: clay 2 -> 3.
    assert_eq!(game.public.players[0].supply.clay, 3);

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    // 4-fence pasture with wood=2, clay=3 -> spends 2 wood + 2 clay, leaving clay=1.
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2]],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.clay, 1);
    assert_eq!(game.public.players[0].fences.len(), 4);

    // With free_fence_wood=2 and clay=1 (wood=0), a 3-fence extension costs 1 clay.
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.public.players[0].free_fence_wood = 2;
    game.public.used.remove(&Space::Fencing);
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![3]],
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert_eq!(game.public.players[0].fences.len(), 7);
}

#[test]
fn a016_rejects_fencing_when_combined_wood_and_clay_are_insufficient() {
    let a016 = find_card(verified_band_a_cards(), "A016");
    let mut game = game_with_extra_cards(103, vec![a016]);
    ensure_in_hand(&mut game, 0, "A016");
    reveal_round_card(&mut game, RoundCard::Fencing);
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.clay = 1;

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_owned(),
        },
    })
    .unwrap();
    // Now wood=1, clay=2 (total budget 3 < 4 needed for first pasture).
    assert_eq!(game.public.players[0].supply.clay, 2);

    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();

    assert!(!game.legal_spaces().contains(&Space::Fencing));
    assert!(game
        .apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![2]],
            },
        })
        .is_err());
}

#[test]
fn d117_on_play_gains_wood_and_substitutes_up_to_two_wood_on_minor_improvements() {
    let d117 = find_card(verified_band_d_cards(), "D117");
    let minor_2w = CardDefinition {
        id: "TEST_MINOR_2W".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 1,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let minor_4w = CardDefinition {
        id: "TEST_MINOR_4W".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 4)],
        points: 2,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut game = game_with_extra_cards(201, vec![d117, minor_2w.clone(), minor_4w.clone()]);
    ensure_in_hand(&mut game, 0, "D117");
    ensure_in_hand(&mut game, 0, "TEST_MINOR_2W");
    ensure_in_hand(&mut game, 0, "TEST_MINOR_4W");
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.food = 5;

    // Play D117 via Lessons (first occupation is free): gains 2 wood (D117-on-play-wood).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D117".to_owned(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.food, 5);

    // D117-substitute-wood-cost: with wood=0, food=5, a 2-wood minor costs 1 food.
    game.public.players[0].supply.wood = 0;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "TEST_MINOR_2W".to_owned(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.food, 4);

    // D117-substitute-cap-2: a 4-wood minor cannot be paid with only 1 wood + 10 food
    // because D117 caps substitution at 2 wood per improvement.
    game.public.players[0].supply.wood = 1;
    game.public.players[0].supply.food = 10;
    assert!(!card_affordable(&minor_4w, &game.public.players[0], 0));

    // With 2 wood + 10 food, it IS affordable and pays 2 wood + 1 food.
    game.public.players[0].supply.wood = 2;
    assert!(card_affordable(&minor_4w, &game.public.players[0], 0));
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.public.used.remove(&Space::MeetingPlace);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "TEST_MINOR_4W".to_owned(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.food, 9);
    game.validate().unwrap();
}

#[test]
fn d117_does_not_double_spend_food_and_applies_to_major_improvements() {
    let d117 = find_card(verified_band_d_cards(), "D117");
    let minor_2w_1f = CardDefinition {
        id: "TEST_MINOR_2W_1F".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2), (Good::Food, 1)],
        points: 1,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut game = game_with_extra_cards(202, vec![d117, minor_2w_1f.clone()]);
    ensure_in_hand(&mut game, 0, "D117");
    reveal_round_card(&mut game, RoundCard::MajorImprovement);

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D117".to_owned(),
        },
    })
    .unwrap();

    // Printed food (1) plus the entire substitution (1) requires two food.
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.food = 1;
    assert!(!card_affordable(&minor_2w_1f, &game.public.players[0], 0));
    game.public.players[0].supply.food = 2;
    assert!(card_affordable(&minor_2w_1f, &game.public.players[0], 0));

    // Major improvement: Joinery costs 2 wood + 2 stone. With wood=0, stone=2, food=2,
    // D117 substitutes 2 wood with 1 food and leaves food=1, stone=0.
    game.public.players[0].supply.stone = 2;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert!(game.legal_spaces().contains(&Space::MajorImprovement));
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Joinery,
            instant_bake: 0,
        },
    })
    .unwrap();
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.stone, 0);
    assert_eq!(game.public.players[0].supply.food, 1);
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Joinery));
    game.validate().unwrap();
}

#[test]
fn d117_explicit_purchase_can_preserve_wood_or_decline_the_discount() {
    use agricola_re_ai::model::{CostSubstitutionEntry, CostSubstitutionPlan};

    let d117 = find_card(verified_band_d_cards(), "D117");
    let minor = CardDefinition {
        id: "TEST_D117_TWO_WOOD".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut game = game_with_extra_cards(201, vec![d117, minor]);
    ensure_in_hand(&mut game, 0, "D117");
    ensure_in_hand(&mut game, 0, "TEST_D117_TWO_WOOD");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D117".to_owned(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, 0);
    assert_eq!(game.public.players[0].supply.wood, 2);
    game.public.players[0].supply.food = 1;

    for (wood_replaced, food_paid) in [(0, 0), (1, 1), (2, 1)] {
        let mut branch = game.clone();
        let plan = if wood_replaced == 0 {
            CostSubstitutionPlan::default()
        } else {
            CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                material_from: Good::Wood,
                material_to: Good::Food,
                amount: wood_replaced,
            }])
        };
        branch
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::WithCostSubstitution {
                    detail: Box::new(Detail::PlayMinor {
                        card_id: "TEST_D117_TWO_WOOD".to_owned(),
                    }),
                    plan,
                },
            })
            .unwrap();
        let owner = &branch.public.players[0];
        assert_eq!(owner.supply.wood, wood_replaced);
        assert_eq!(owner.supply.food, 1 - food_paid);
    }
}

#[test]
fn d117_d095_can_replace_two_wood_and_one_stone_without_double_charging() {
    use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

    let d117 = find_card(verified_band_d_cards(), "D117");
    let d095 = agricola_re_ai::cards::card_definition("D095").expect("registered D095");
    let mut game = game_with_extra_cards(201, vec![d117, d095]);
    for id in ["D117", "D095"] {
        ensure_in_hand(&mut game, 0, id);
    }
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D117".to_owned(),
        },
    })
    .unwrap();
    for space in [Space::DayLaborer, Space::MeetingPlace, Space::Forest] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!((game.public.round, game.public.active_player), (2, 0));
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.stone = 1;
    game.public.players[0].supply.food = 3;
    let Transition::Paused(pending) = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D095".to_owned(),
            },
        })
        .unwrap()
    else {
        panic!("payable D095 purchase");
    };
    let PendingKind::SiteManagerPurchase { options } = pending.kind else {
        panic!("D095 payment options");
    };
    let option_index = options
        .iter()
        .position(|option| {
            option.improvement == Improvement::Joinery
                && option.cost
                    == [(Good::Food, 2), (Good::Stone, 1)]
                        .into_iter()
                        .collect()
        })
        .expect("one extra food covers two wood, the other covers one stone");
    game.resolve_pending_and_resume(PendingResolution::SiteManagerPurchase {
        option_index,
        baking: vec![],
    })
    .unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, 0);
    assert_eq!(owner.supply.stone, 0);
    assert_eq!(owner.supply.wood, 0);
    assert!(owner.improvements.contains(&Improvement::Joinery));
}

#[test]
fn occupation_cost_substitution_scope_and_serialization_compatibility() {
    // Empty cost_substitutions must be omitted from Player JSON to preserve v5 saves/hashes.
    let plain_player = Player::new(0, 2);
    let plain_json = serde_json::to_value(&plain_player).unwrap();
    assert!(
        plain_json.get("cost_substitutions").is_none(),
        "empty cost_substitutions must not serialize"
    );

    // OccupationCost scope allows wood to pay occupation food fee (foundation for A028).
    let occ_sub_card = CardDefinition {
        id: "TEST_OCC_SUB".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::SubstituteCost {
                scope: CostSubstitutionScope::OccupationCost,
                material_from: Good::Food,
                material_to: Good::Wood,
                max_per_action: None,
            },
        }],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let dummy_occ = CardDefinition {
        id: "TEST_DUMMY_OCC".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    };
    let mut player = Player::new(0, 0);
    player.supply.wood = 1;
    assert!(!card_affordable(&dummy_occ, &player, 1));
    player.cost_substitutions.push(CostSubstitutionRule {
        scope: CostSubstitutionScope::OccupationCost,
        material_from: Good::Food,
        material_to: Good::Wood,
        max_per_action: None,
    });
    assert!(card_affordable(&dummy_occ, &player, 1));
    let _ = occ_sub_card;
}

#[test]
fn substitute_cost_game_save_load_and_replay_preserve_state_hash() {
    let a016 = find_card(verified_band_a_cards(), "A016");
    let d117 = find_card(verified_band_d_cards(), "D117");
    let mut definitions = verified_basic_card_set(2).unwrap().definitions;
    definitions.push(a016);
    definitions.push(d117);
    let set = CardSet { definitions };

    // Find a seed where player 0 is dealt A016 naturally so replay_with_cards matches from turn 0.
    let (config, mut game) = (0..128)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            };
            let game = Game::with_cards(config.clone(), set.clone()).ok()?;
            if game.cards.hands[0].iter().any(|c| c == "A016") {
                Some((config, game))
            } else {
                None
            }
        })
        .expect("A016 should be dealt to player 0 for at least one seed in 0..128");

    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A016".to_owned(),
        },
    })
    .unwrap();

    let replay = Game::replay_with_cards(config, set, &game.log.events).unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.public.players[0].cost_substitutions.len(), 1);

    let saved = game.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.public.players[0].cost_substitutions.len(), 1);
}
