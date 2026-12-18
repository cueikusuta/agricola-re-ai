//! End-to-end tests for the improvement action remapping foundation
//! (`docs/vocab-design/improvement-action-remapping.md` §4.2–§4.6, §6 P1/P2):
//! - Generalized `PassiveRule::AllowMajorViaMinorScoped` (Only / Any / SupplyBoardBottomRow)
//! - `PassiveRule::ScopedMajorDiscount` (live-derived, non-leaking)
//! - `cost_override` (`Override` vs `Fixed`) and fail-closed conflict handling
//! - Unified `Detail::Buy` / `BuyDetailed` / `BuyWithMode` on `Space::MeetingPlace` (F3)
//! - `detail_hints(Space::MeetingPlace).improvements` population (F1)
//! - `CardChoiceDetails` policy resolver integration (F6)

use agricola_re_ai::cards::{
    major_via_minor_cost_override_for_defs, verified_basic_card_set, CardDefinition, CardEffect,
    CardKind, CardSet, MajorCostOverrideMode, MajorViaMinorScope, PassiveRule, PostPlayDestination,
    SUPPLY_BOARD_BOTTOM_ROW_MAJORS,
};
use agricola_re_ai::engine::{Action, BakeAllocation, Detail, PurchaseMode};
use agricola_re_ai::model::{Config, Good, Improvement, RoundCard, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy};
use agricola_re_ai::Game;

fn game_with_extra_cards(seed: u64, extra: Vec<CardDefinition>) -> Game {
    let mut definitions = verified_basic_card_set(2)
        .expect("2p verified basic card set")
        .definitions;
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
    let mut game = Game::with_cards(config, CardSet { definitions }).expect("game creation");
    game.public.active_player = 0;
    game
}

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

fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
    ensure_in_hand(game, player, card_id);
    game.cards.hands[player].retain(|c| c != card_id);
    game.public.players[player]
        .played_cards
        .push(card_id.to_owned());
}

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

fn scoped_card(
    id: &str,
    scope: MajorViaMinorScope,
    cost_override: Option<Vec<(Good, u32)>>,
    cost_mode: Option<MajorCostOverrideMode>,
) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::AllowMajorViaMinorScoped {
                scope,
                cost_override,
                cost_mode,
            },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn scoped_discount_card(
    id: &str,
    scope: MajorViaMinorScope,
    discounts: Vec<(Good, u32)>,
) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Passive {
            rule: PassiveRule::ScopedMajorDiscount { scope, discounts },
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[test]
fn scoped_only_and_bottom_row_permissions_enforce_scope_and_ownership() {
    let bottom_row_card = scoped_card(
        "T_BOTTOM_ROW",
        MajorViaMinorScope::SupplyBoardBottomRow,
        None,
        None,
    );
    let mut game = game_with_extra_cards(21, vec![bottom_row_card]);

    // Card in hand (not yet played) must NOT grant permission.
    ensure_in_hand(&mut game, 0, "T_BOTTOM_ROW");
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.reed = 5;
    game.public.players[0].supply.stone = 5;
    assert!(
        game.detail_hints(Space::MeetingPlace)
            .improvements
            .is_empty(),
        "hand-only card must not expose MeetingPlace major hints"
    );
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Joinery,
                instant_bake: 0,
            },
        })
        .is_err());

    // Opponent's played card must NOT grant permission to player 0.
    move_to_played(&mut game, 1, "T_BOTTOM_ROW");
    assert!(
        game.detail_hints(Space::MeetingPlace)
            .improvements
            .is_empty(),
        "opponent's passive must not grant permission to active player"
    );

    // Move to player 0's played area: bottom-row majors become allowed & hinted.
    move_to_played(&mut game, 0, "T_BOTTOM_ROW");
    let hints = game.detail_hints(Space::MeetingPlace);
    for &major in &SUPPLY_BOARD_BOTTOM_ROW_MAJORS {
        assert!(
            hints.improvements.contains(&major),
            "bottom-row major {major:?} must appear in MeetingPlace detail_hints"
        );
    }
    assert!(
        !hints.improvements.contains(&Improvement::Well),
        "non-bottom-row Well must not appear in MeetingPlace detail_hints"
    );

    // Out-of-scope major is rejected on MeetingPlace.
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        })
        .is_err());

    // In-scope Pottery succeeds on MeetingPlace and claims start player.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement: Improvement::Pottery,
            instant_bake: 0,
        },
    })
    .expect("in-scope bottom-row Pottery must succeed on MeetingPlace");
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Pottery));
    assert_eq!(game.public.start_player, 0);
}

#[test]
fn meeting_place_accepts_buy_detailed_and_buy_with_mode() {
    let any_card = scoped_card("T_ANY_MAJOR", MajorViaMinorScope::Any, None, None);

    // BuyDetailed with StoneOven instant baking on MeetingPlace.
    let mut game_bake = game_with_extra_cards(22, vec![any_card.clone()]);
    move_to_played(&mut game_bake, 0, "T_ANY_MAJOR");
    game_bake.public.players[0].supply.clay = 1;
    game_bake.public.players[0].supply.stone = 3;
    game_bake.public.players[0].supply.grain = 2;
    let food_before = game_bake.public.players[0].supply.food;

    game_bake
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::BuyDetailed {
                improvement: Improvement::StoneOven,
                instant_baking: vec![BakeAllocation {
                    improvement: Improvement::StoneOven,
                    grain: 2,
                }],
            },
        })
        .expect("BuyDetailed with StoneOven instant bake must succeed on MeetingPlace");
    assert!(game_bake.public.players[0]
        .improvements
        .contains(&Improvement::StoneOven));
    assert_eq!(game_bake.public.players[0].supply.grain, 0);
    assert_eq!(game_bake.public.players[0].supply.food, food_before + 8);

    // BuyWithMode with explicit Fireplace2 -> Hearth4 exchange on MeetingPlace.
    let mut game_ex = game_with_extra_cards(23, vec![any_card]);
    move_to_played(&mut game_ex, 0, "T_ANY_MAJOR");
    game_ex
        .public
        .improvement_market
        .retain(|&i| i != Improvement::Fireplace2);
    game_ex.public.players[0]
        .improvements
        .push(Improvement::Fireplace2);
    game_ex.public.players[0].supply.clay = 0;

    // Even with 0 clay, Hearth4 is hinted via Fireplace exchange.
    assert!(game_ex
        .detail_hints(Space::MeetingPlace)
        .improvements
        .contains(&Improvement::Hearth4));

    game_ex
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::BuyWithMode {
                improvement: Improvement::Hearth4,
                instant_baking: vec![],
                mode: PurchaseMode::Exchange(Improvement::Fireplace2),
            },
        })
        .expect("BuyWithMode exchange must succeed on MeetingPlace");
    assert!(game_ex.public.players[0]
        .improvements
        .contains(&Improvement::Hearth4));
    assert!(!game_ex.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(game_ex
        .public
        .improvement_market
        .contains(&Improvement::Fireplace2));
}

#[test]
fn scoped_major_discount_applies_only_to_matching_majors_on_both_spaces() {
    let blueprint = CardDefinition {
        use_limit: None,
        id: "T_BLUEPRINT".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Passive {
                rule: PassiveRule::AllowMajorViaMinorScoped {
                    scope: MajorViaMinorScope::Only(vec![
                        Improvement::Joinery,
                        Improvement::Pottery,
                        Improvement::Basketry,
                    ]),
                    cost_override: None,
                    cost_mode: None,
                },
            },
            CardEffect::Passive {
                rule: PassiveRule::ScopedMajorDiscount {
                    scope: MajorViaMinorScope::Only(vec![
                        Improvement::Joinery,
                        Improvement::Pottery,
                        Improvement::Basketry,
                    ]),
                    discounts: vec![(Good::Stone, 1)],
                },
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    };

    // Joinery normally costs 2 wood + 2 stone; with -1 stone it costs 2 wood + 1 stone.
    let mut game = game_with_extra_cards(24, vec![blueprint.clone()]);
    move_to_played(&mut game, 0, "T_BLUEPRINT");
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.stone = 1;

    // Reflected in MeetingPlace hints and succeeds via MeetingPlace.
    assert!(game
        .detail_hints(Space::MeetingPlace)
        .improvements
        .contains(&Improvement::Joinery));
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::Buy {
            improvement: Improvement::Joinery,
            instant_bake: 0,
        },
    })
    .expect("scoped stone discount should allow buying Joinery for 2 wood + 1 stone");
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.stone, 0);

    // Discount must NOT leak to non-matching Well (1 wood + 3 stone).
    let mut game_well = game_with_extra_cards(25, vec![blueprint]);
    move_to_played(&mut game_well, 0, "T_BLUEPRINT");
    reveal_round_card(&mut game_well, RoundCard::MajorImprovement);
    game_well.public.players[0].supply.wood = 1;
    game_well.public.players[0].supply.stone = 2;
    assert!(
        !game_well
            .detail_hints(Space::MajorImprovement)
            .improvements
            .contains(&Improvement::Well),
        "scoped discount must not leak to Well"
    );
    assert!(game_well
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        })
        .is_err());
}

#[test]
fn cost_override_modes_and_conflict_fail_closed() {
    let override_card = scoped_card(
        "T_BASKET_OVR",
        MajorViaMinorScope::Only(vec![Improvement::Basketry]),
        Some(vec![(Good::Reed, 1), (Good::Stone, 1)]),
        Some(MajorCostOverrideMode::Override),
    );
    let fixed_card = scoped_card(
        "T_BASKET_FIX",
        MajorViaMinorScope::Only(vec![Improvement::Basketry]),
        Some(vec![(Good::Reed, 1), (Good::Stone, 1)]),
        Some(MajorCostOverrideMode::Fixed),
    );
    let stone_disc = scoped_discount_card(
        "T_STONE_DISC",
        MajorViaMinorScope::Only(vec![Improvement::Basketry]),
        vec![(Good::Stone, 1)],
    );

    // Override mode: stacks with scoped stone -1 -> 1 reed, 0 stone.
    let mut game_ovr = game_with_extra_cards(26, vec![override_card.clone(), stone_disc.clone()]);
    move_to_played(&mut game_ovr, 0, "T_BASKET_OVR");
    move_to_played(&mut game_ovr, 0, "T_STONE_DISC");
    game_ovr.public.players[0].supply.reed = 1;
    game_ovr.public.players[0].supply.stone = 0;
    game_ovr
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Basketry,
                instant_bake: 0,
            },
        })
        .expect("Override mode must stack with scoped stone discount");
    assert_eq!(game_ovr.public.players[0].supply.reed, 0);

    // Fixed mode: does NOT stack with scoped stone -1 -> still requires 1 reed + 1 stone.
    let mut game_fix = game_with_extra_cards(27, vec![fixed_card.clone(), stone_disc]);
    move_to_played(&mut game_fix, 0, "T_BASKET_FIX");
    move_to_played(&mut game_fix, 0, "T_STONE_DISC");
    game_fix.public.players[0].supply.reed = 1;
    game_fix.public.players[0].supply.stone = 0;
    assert!(
        game_fix
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::Buy {
                    improvement: Improvement::Basketry,
                    instant_bake: 0,
                },
            })
            .is_err(),
        "Fixed mode must not stack discounts"
    );

    // Conflicting overrides for the same improvement fail closed.
    let defs = vec![override_card, fixed_card];
    let played = vec!["T_BASKET_OVR".to_owned(), "T_BASKET_FIX".to_owned()];
    assert!(
        major_via_minor_cost_override_for_defs(&defs, &played, Improvement::Basketry).is_err(),
        "conflicting overrides must fail closed"
    );
}

#[test]
fn policy_discovers_generalized_scoped_and_discounted_meeting_place_buy() {
    let basket_card = scoped_card(
        "T_BASKET_POL",
        MajorViaMinorScope::Only(vec![Improvement::Basketry]),
        Some(vec![(Good::Reed, 1), (Good::Stone, 1)]),
        Some(MajorCostOverrideMode::Override),
    );
    let mut game = game_with_extra_cards(28, vec![basket_card]);
    move_to_played(&mut game, 0, "T_BASKET_POL");
    // Only 1 reed + 1 stone (cannot afford printed 2 reed + 2 stone, CAN afford override).
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.stone = 1;

    let obs = game.observation(0).expect("observation");
    let action = CardChoiceDetails
        .produce(&obs, Space::MeetingPlace)
        .expect("CardChoiceDetails must produce a MeetingPlace Buy under overridden cost");
    assert_eq!(
        action,
        Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Basketry,
                instant_bake: 0,
            },
        }
    );
    game.apply(action)
        .expect("policy-produced MeetingPlace Buy must be accepted by engine");
}

#[test]
fn permission_keeps_play_minor_and_none_legal_and_leaves_state_unchanged_on_error() {
    let any_card = scoped_card("T_ANY_KEEP", MajorViaMinorScope::Any, None, None);
    let mut game = game_with_extra_cards(29, vec![any_card]);
    move_to_played(&mut game, 0, "T_ANY_KEEP");

    // Failed buy (insufficient resources) must leave game state unchanged.
    let before = game.public.clone();
    assert!(game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        })
        .is_err());
    assert_eq!(game.public, before);

    // Declining with Detail::None remains legal.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::None,
    })
    .expect("Detail::None must remain legal when AllowMajorViaMinorScoped is active");
    assert_eq!(game.public.start_player, 0);
}

#[test]
fn remapping_public_types_keep_their_serialized_contract() {
    let scope = MajorViaMinorScope::Only(vec![Improvement::Joinery, Improvement::Well]);
    let encoded = serde_json::to_string(&scope).unwrap();
    assert_eq!(encoded, r#"{"only":["joinery","well"]}"#);
    assert_eq!(
        serde_json::from_str::<MajorViaMinorScope>(&encoded).unwrap(),
        scope
    );
    let mode = MajorCostOverrideMode::Fixed;
    assert_eq!(serde_json::to_string(&mode).unwrap(), r#""fixed""#);
    assert_eq!(
        serde_json::from_str::<MajorCostOverrideMode>(r#""fixed""#).unwrap(),
        mode
    );
}
