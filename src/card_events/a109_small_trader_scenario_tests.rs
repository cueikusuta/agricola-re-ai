//! A109 小商人 (Small Trader) scenario tests covering the Issue #390 engine
//! fixes and the gaps left by `tests/ch04_after_improvement_played.rs`
//! (`tests/` is a protected path in this change).
//!
//! Covered here through real `Game` actions:
//! - Printed definition in `verified_band_a_cards()` (Occupation, free, 0 VP,
//!   every-use `AfterImprovementPlayedGain { good: Food, amount: 3 }`)
//! - `MeetingPlace` + `PlayMinor` / `PlayMinorChoice` do NOT trigger A109
//! - `MajorImprovement` + `PlayMinorChoice` DOES trigger A109
//! - Card-granted Minor-only action (`RoundSpaceGrantedAction::MinorImprovement`)
//!   does NOT trigger A109 for either `PlayMinor` or `PlayMinorChoice`
//! - Card-granted Major-or-Minor action (`A095` / `MajorOrMinorImprovementAction`)
//!   DOES trigger A109
//! - Market major purchase (`Detail::Buy`) and `Lessons` occupation play do NOT
//!   trigger A109
//! - Cost-before-gain ordering (cannot fund a 3-food minor with A109's reward),
//!   play-order timing (before vs after A109), multiple uses, and owner-only
//!   boundary
//! - B049 天秤 regression checks confirming Phase 4b still fires B049 when
//!   `is_improvement_action` is false

use crate::cards::{
    verified_band_a_cards, verified_band_b_cards, CardDefinition, CardEffect, CardKind, CardSet,
    ChoiceGainOption, PostPlayDestination, RoundSpaceTargets,
};
use crate::engine::{Action, Detail};
use crate::model::{
    Config, Game, Good, House, Improvement, RoundCard, RoundSpaceAction, RoundSpaceGrantedAction,
    RoundSpacePayload, Space,
};
use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

const COST_MINOR: &str = "A109_COST_MINOR";
const FOOD3_MINOR: &str = "A109_FOOD3_MINOR";
const CHOICE_MINOR: &str = "A109_CHOICE_MINOR";
const FREE_MINOR: &str = "A109_FREE_MINOR";
const GRANTER_OCC: &str = "A109_GRANTER";

fn occ_filler(index: usize) -> String {
    format!("A109_FILLER_OCC_{index}")
}

fn min_filler(index: usize) -> String {
    format!("A109_FILLER_MIN_{index}")
}

fn a109() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A109")
        .expect("A109 must be defined in verified_band_a_cards")
}

fn a095() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A095")
        .expect("A095 must be defined in verified_band_a_cards")
}

fn b049() -> CardDefinition {
    verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B049")
        .expect("B049 must be defined in verified_band_b_cards")
}

fn game_set() -> CardSet {
    let mut definitions = vec![
        a109(),
        a095(),
        b049(),
        CardDefinition {
            use_limit: None,
            id: GRANTER_OCC.to_string(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                }],
                action: Some(RoundSpaceAction::ChooseAction {
                    options: vec![RoundSpaceGrantedAction::MinorImprovement],
                }),
                from_supply: false,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: COST_MINOR.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: FOOD3_MINOR.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 3)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: CHOICE_MINOR.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::OnPlayChoiceGain {
                options: vec![
                    ChoiceGainOption {
                        good: Good::Clay,
                        amount: 1,
                        per_animal: None,
                    },
                    ChoiceGainOption {
                        good: Good::Wood,
                        amount: 1,
                        per_animal: None,
                    },
                ],
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        CardDefinition {
            use_limit: None,
            id: FREE_MINOR.to_string(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        },
    ];
    for index in 0..11 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: occ_filler(index),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    for index in 0..9 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: min_filler(index),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Wood, 1)],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };
    set.validate(2)
        .expect("the A109 scenario set must be valid");
    set
}

fn game_hands() -> Vec<Vec<String>> {
    let mut seat0 = vec![
        "A109".to_string(),
        "A095".to_string(),
        GRANTER_OCC.to_string(),
    ];
    seat0.extend((0..4).map(occ_filler));
    seat0.extend([
        "B049".to_string(),
        COST_MINOR.to_string(),
        FOOD3_MINOR.to_string(),
        CHOICE_MINOR.to_string(),
        FREE_MINOR.to_string(),
    ]);
    seat0.extend((0..2).map(min_filler));
    assert_eq!(seat0.len(), 14, "seat 0 deals seven of each kind");

    let mut seat1: Vec<String> = (4..11).map(occ_filler).collect();
    seat1.extend((2..9).map(min_filler));
    assert_eq!(seat1.len(), 14, "seat 1 deals seven of each kind");

    vec![seat0, seat1]
}

fn new_game(start_player: usize) -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 11,
            additional_action_space_enabled: false,
        },
        game_set(),
        game_hands(),
        start_player,
    )
    .expect("the A109 scenario game must set up")
}

fn ensure_major_improvement_revealed(game: &mut Game) {
    assert_eq!(game.public.round, 1, "swap expects round 1 setup");
    if game.public.revealed.contains(&RoundCard::MajorImprovement) {
        return;
    }
    let hidden_pos = game
        .hidden_round_deck
        .iter()
        .position(|card| *card == RoundCard::MajorImprovement)
        .expect("MajorImprovement must remain in hidden_round_deck");
    // Swap within stage 1 so revealed/deck counts and uniqueness stay valid.
    let previous = game.public.revealed[0];
    game.public.revealed[0] = RoundCard::MajorImprovement;
    game.hidden_round_deck[hidden_pos] = previous;
    game.public.accumulations.remove(&Space::from(previous));
    game.public
        .animal_accumulations
        .remove(&Space::from(previous));
}

fn ensure_house_redevelopment_revealed(game: &mut Game) {
    assert_eq!(game.public.round, 1, "swap expects round 1 setup");
    if game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        return;
    }
    let hidden_pos = game
        .hidden_round_deck
        .iter()
        .position(|card| *card == RoundCard::HouseRedevelopment)
        .expect("HouseRedevelopment must remain in hidden_round_deck");
    let previous = game.public.revealed[0];
    game.public.revealed[0] = RoundCard::HouseRedevelopment;
    game.hidden_round_deck[hidden_pos] = previous;
    game.public.accumulations.remove(&Space::from(previous));
    game.public
        .animal_accumulations
        .remove(&Space::from(previous));
}

fn move_to_played(game: &mut Game, player: usize, card_id: &str) {
    let before = game.cards.hands[player].len();
    game.cards.hands[player].retain(|id| id != card_id);
    assert_eq!(
        game.cards.hands[player].len() + 1,
        before,
        "{card_id} must start in seat {player}'s hand"
    );
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
}

fn advance_to_round_2_paused_delivery(game: &mut Game, food: u32) {
    // Round 1, seat 0 places on Lessons with the granter occupation.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: GRANTER_OCC.to_string(),
        },
    })
    .expect("granter occupation must be playable at Lessons");

    game.public.players[0].supply.set(Good::Food, food);
    game.public.players[0].supply.set(Good::Wood, 0);
    game.public.players[0].supply.set(Good::Clay, 0);

    // Remaining three placements complete round 1 and trigger the round-2 delivery.
    // Seat 0 takes GrainSeeds so wood/clay/food stay exactly as seeded above.
    for space in [Space::Forest, Space::GrainSeeds, Space::ReedBank] {
        let transition = game
            .apply_with_decisions(Action {
                space,
                detail: Detail::None,
            })
            .expect("filler round-1 placement must succeed");
        if matches!(transition, Transition::Paused(_)) {
            break;
        }
    }
    assert!(game.has_pending(), "round 2 must pause on the delivery");
    assert_eq!(game.public.round, 2);
}

#[test]
fn a109_definition_and_self_play_match_printed_text() {
    let card = a109();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "A109 has no play cost");
    assert_eq!(card.points, 0, "A109 prints 0 VP");
    assert!(card.use_limit.is_none(), "A109 triggers on every use");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![CardEffect::AfterImprovementPlayedGain {
            good: Good::Food,
            amount: 3,
        }]
    );

    let mut game = new_game(0);
    game.public.players[0].supply.set(Good::Food, 0);
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A109".to_string(),
        },
    })
    .expect("A109 must be playable for free as the first occupation");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A109"));
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "playing A109 itself grants no food"
    );
    assert!(!game.has_pending());
}

#[test]
fn a109_meeting_place_play_minor_and_choice_do_not_trigger() {
    // Subcase 1: MeetingPlace + PlayMinor grants Minor Improvement only.
    let mut game = new_game(1);
    move_to_played(&mut game, 0, "A109");
    game.public.players[0].supply.set(Good::Food, 0);
    game.public.players[0].supply.set(Good::Wood, 1);
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("seat 1 filler turn");
    let meeting_food = game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: COST_MINOR.to_string(),
        },
    })
    .expect("MeetingPlace + PlayMinor must succeed");
    assert_eq!(game.public.start_player, 0);
    assert_eq!(game.public.players[0].supply.wood, 0, "wood 1 cost paid");
    assert_eq!(
        game.public.players[0].supply.food, meeting_food,
        "A109 must NOT trigger on MeetingPlace + PlayMinor"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == COST_MINOR));

    // Subcase 2: MeetingPlace + PlayMinorChoice also grants Minor Improvement only.
    let mut choice_game = new_game(1);
    move_to_played(&mut choice_game, 0, "A109");
    choice_game.public.players[0].supply.set(Good::Food, 2);
    choice_game.public.players[0].supply.set(Good::Clay, 0);
    choice_game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 filler turn");
    let choice_meeting_food = choice_game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    choice_game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: CHOICE_MINOR.to_string(),
                option: 0,
            },
        })
        .expect("MeetingPlace + PlayMinorChoice must succeed");
    assert_eq!(choice_game.public.start_player, 0);
    assert_eq!(choice_game.public.players[0].supply.clay, 1);
    assert_eq!(
        choice_game.public.players[0].supply.food, choice_meeting_food,
        "A109 must NOT trigger on MeetingPlace + PlayMinorChoice (2 - 2 = 0)"
    );
    assert!(choice_game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CHOICE_MINOR));
}

#[test]
fn a109_major_improvement_play_minor_choice_triggers() {
    let mut game = new_game(0);
    ensure_major_improvement_revealed(&mut game);
    move_to_played(&mut game, 0, "A109");
    game.public.players[0].supply.set(Good::Food, 2);
    game.public.players[0].supply.set(Good::Wood, 0);
    game.public.players[0].supply.set(Good::Clay, 0);

    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinorChoice {
            card_id: CHOICE_MINOR.to_string(),
            option: 1,
        },
    })
    .expect("MajorImprovement + PlayMinorChoice must succeed");

    assert_eq!(
        game.public.players[0].supply.food, 3,
        "A109 must trigger on MajorImprovement + PlayMinorChoice (2 - 2 + 3 = 3)"
    );
    assert_eq!(game.public.players[0].supply.wood, 1);
    assert_eq!(game.public.players[0].supply.clay, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CHOICE_MINOR));
}

#[test]
fn a109_granted_minor_only_does_not_trigger_for_play_minor_or_choice() {
    // Subcase 1: RoundSpaceGrantedAction::MinorImprovement + PlayMinor.
    let mut game = new_game(0);
    move_to_played(&mut game, 0, "A109");
    advance_to_round_2_paused_delivery(&mut game, 0);
    let transition = game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: COST_MINOR.to_string(),
            }),
        })
        .expect("granted MinorImprovement + PlayMinor must succeed");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "delivery wood 1 pays COST_MINOR"
    );
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "A109 must NOT trigger on card-granted Minor-only PlayMinor"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == COST_MINOR));

    // Subcase 2: RoundSpaceGrantedAction::MinorImprovement + PlayMinorChoice.
    let mut choice_game = new_game(0);
    move_to_played(&mut choice_game, 0, "A109");
    advance_to_round_2_paused_delivery(&mut choice_game, 2);
    let choice_transition = choice_game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinorChoice {
                card_id: CHOICE_MINOR.to_string(),
                option: 0,
            }),
        })
        .expect("granted MinorImprovement + PlayMinorChoice must succeed");
    assert!(matches!(choice_transition, Transition::Completed));
    assert_eq!(choice_game.public.players[0].supply.wood, 1);
    assert_eq!(choice_game.public.players[0].supply.clay, 1);
    assert_eq!(
        choice_game.public.players[0].supply.food, 0,
        "A109 must NOT trigger on card-granted Minor-only PlayMinorChoice (2 - 2 = 0)"
    );
    assert!(choice_game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CHOICE_MINOR));
}

#[test]
fn a109_granted_major_or_minor_action_triggers() {
    let mut game = new_game(0);
    move_to_played(&mut game, 0, "A109");
    move_to_played(&mut game, 0, "A095");
    game.public.players[0].supply.set(Good::Food, 0);
    game.public.players[0].supply.set(Good::Wood, 1);
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing).copied(),
        Some(1)
    );

    let paused = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("Fishing must succeed");
    assert!(matches!(paused, Transition::Paused(_)));

    let option = match &game
        .pending
        .as_ref()
        .expect("A095 must pause for Major or Minor Improvement")
        .kind
    {
        PendingKind::MajorOrMinorImprovementAction { options, .. } => options
            .iter()
            .position(|candidate| {
                matches!(
                    candidate,
                    MajorOrMinorOption::Minor { card_id, .. } if card_id == COST_MINOR
                )
            })
            .expect("COST_MINOR must be offered"),
        other => panic!("expected MajorOrMinorImprovementAction, got {other:?}"),
    };

    let resolved = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(option),
        })
        .expect("resolving granted Major-or-Minor action with COST_MINOR must succeed");
    assert!(matches!(resolved, Transition::Completed));
    assert_eq!(game.public.players[0].supply.wood, 0, "wood 1 cost paid");
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "1 food from Fishing + 3 food from A109"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == COST_MINOR));
}

#[test]
fn a109_market_major_purchase_and_lessons_occupation_do_not_trigger() {
    // Market purchase of a major improvement does not play from hand.
    let mut buy_game = new_game(0);
    ensure_major_improvement_revealed(&mut buy_game);
    move_to_played(&mut buy_game, 0, "A109");
    buy_game.public.players[0].supply.set(Good::Clay, 2);
    buy_game.public.players[0].supply.set(Good::Food, 0);
    buy_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Fireplace2,
                instant_bake: 0,
            },
        })
        .expect("buying Fireplace2 must succeed");
    assert_eq!(buy_game.public.players[0].supply.clay, 0);
    assert!(buy_game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(
        buy_game.public.players[0].supply.food, 0,
        "A109 must NOT trigger on market major improvement purchase"
    );

    // Lessons plays an occupation (paying the 2nd-occupation food fee), not an improvement.
    let mut occ_game = new_game(0);
    move_to_played(&mut occ_game, 0, "A109");
    occ_game.public.players[0].supply.set(Good::Food, 1);
    let second_occ = occ_filler(0);
    occ_game
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: second_occ.clone(),
            },
        })
        .expect("playing 2nd occupation at Lessons must succeed");
    assert_eq!(
        occ_game.public.players[0].supply.food, 0,
        "1 food fee paid and A109 must NOT trigger on occupation play"
    );
    assert!(occ_game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == &second_occ));
}

#[test]
fn a109_renovation_combined_play_minor_triggers() {
    // The House Redevelopment follow-up ("1 Renovation and afterward Major or
    // Minor Improvement") lets the owner play a hand minor improvement, which
    // fires A109. Buying a major improvement from the market (the
    // `bonus_improvement` path) intentionally does NOT fire A109 because it is
    // a supply-board purchase, not a hand play — covered by
    // `a109_market_major_purchase_and_lessons_occupation_do_not_trigger`.
    let mut game = new_game(0);
    ensure_house_redevelopment_revealed(&mut game);
    move_to_played(&mut game, 0, "A109");
    game.public.players[0].house = House::Clay;
    game.public.players[0].supply.set(Good::Stone, 2);
    game.public.players[0].supply.set(Good::Reed, 1);
    game.public.players[0].supply.set(Good::Food, 0);
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::RenovateAndPlayMinor {
            card_id: FREE_MINOR.to_string(),
            pastures: vec![],
        },
    })
    .expect("renovation followed by a hand minor must succeed");
    let p = &game.public.players[0];
    assert_eq!(p.house, House::Stone, "Clay -> Stone renovation");
    assert_eq!(p.supply.stone, 0, "stone 2 paid for the renovation");
    assert_eq!(p.supply.reed, 0, "reed 1 paid for the renovation");
    assert!(
        p.played_cards.iter().any(|id| id == FREE_MINOR),
        "the hand minor must be played"
    );
    assert_eq!(
        p.supply.food, 3,
        "A109 fires on the renovation-combined hand minor play (0 + 3)"
    );
    assert!(!game.has_pending());
    game.validate().expect("state stays valid");
}

#[test]
fn a109_cost_must_be_paid_before_reward_is_granted() {
    let mut game = new_game(0);
    ensure_major_improvement_revealed(&mut game);
    move_to_played(&mut game, 0, "A109");
    game.public.players[0].supply.set(Good::Food, 2);

    assert!(
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: FOOD3_MINOR.to_string(),
            },
        })
        .is_err(),
        "A109's +3 reward cannot subsidize a 3-food minor when the owner holds 2 food"
    );
    assert_eq!(game.public.players[0].supply.food, 2);
    assert!(game.cards.hands[0].iter().any(|id| id == FOOD3_MINOR));

    game.public.players[0].supply.set(Good::Food, 3);
    game.apply(Action {
        space: Space::MajorImprovement,
        detail: Detail::PlayMinor {
            card_id: FOOD3_MINOR.to_string(),
        },
    })
    .expect("3 food pays FOOD3_MINOR before A109 grants 3 food");
    assert_eq!(
        game.public.players[0].supply.food, 3,
        "3 - 3 (cost) + 3 (A109) = 3"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == FOOD3_MINOR));
}

#[test]
fn a109_play_order_multiple_uses_and_owner_only_boundaries() {
    // Play before A109 -> no food; play A109 -> no food; play after A109 -> +3 food.
    let mut order_game = new_game(0);
    ensure_major_improvement_revealed(&mut order_game);
    order_game.public.players[0].supply.set(Good::Food, 0);
    order_game.public.players[0].supply.set(Good::Wood, 1);

    order_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: FREE_MINOR.to_string(),
            },
        })
        .expect("free minor before A109");
    assert_eq!(order_game.public.players[0].supply.food, 0);
    order_game
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 1 filler");
    order_game
        .apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A109".to_string(),
            },
        })
        .expect("play A109 after first minor");
    assert_eq!(order_game.public.players[0].supply.food, 0);
    order_game
        .apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("seat 1 filler");
    assert_eq!(order_game.public.round, 2);
    order_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: COST_MINOR.to_string(),
            },
        })
        .expect("cost minor after A109 in round 2");
    assert_eq!(order_game.public.players[0].supply.wood, 0);
    assert_eq!(
        order_game.public.players[0].supply.food, 3,
        "A109 fires only for improvements played after it"
    );

    // Every use triggers: two MajorImprovement plays after A109 yield +6 food.
    let mut multi_game = new_game(0);
    ensure_major_improvement_revealed(&mut multi_game);
    move_to_played(&mut multi_game, 0, "A109");
    multi_game.public.players[0].supply.set(Good::Food, 0);
    multi_game.public.players[0].supply.set(Good::Wood, 1);

    multi_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: FREE_MINOR.to_string(),
            },
        })
        .expect("first minor after A109");
    assert_eq!(multi_game.public.players[0].supply.food, 3);
    for space in [Space::Forest, Space::ClayPit, Space::ReedBank] {
        multi_game
            .apply(Action {
                space,
                detail: Detail::None,
            })
            .expect("finish round 1");
    }
    assert_eq!(multi_game.public.round, 2);
    multi_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: COST_MINOR.to_string(),
            },
        })
        .expect("second minor after A109");
    assert_eq!(multi_game.public.players[0].supply.wood, 0);
    assert_eq!(
        multi_game.public.players[0].supply.food, 6,
        "A109 triggers on every qualifying play"
    );

    // Owner-only: seat 1 playing a minor on MajorImprovement grants nothing to either seat.
    let mut owner_game = new_game(0);
    ensure_major_improvement_revealed(&mut owner_game);
    move_to_played(&mut owner_game, 0, "A109");
    owner_game.public.players[0].supply.set(Good::Food, 0);
    owner_game.public.players[1].supply.set(Good::Food, 0);
    owner_game.public.players[1].supply.set(Good::Wood, 1);
    owner_game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 0 filler");
    let opponent_minor = min_filler(2);
    owner_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: opponent_minor.clone(),
            },
        })
        .expect("seat 1 plays minor on MajorImprovement");
    assert_eq!(owner_game.public.players[0].supply.food, 0);
    assert_eq!(owner_game.public.players[1].supply.food, 0);
    assert_eq!(owner_game.public.players[1].supply.wood, 0);
    assert!(owner_game.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == &opponent_minor));
}

#[test]
fn b049_scales_stays_decoupled_from_a109_action_gate() {
    // MeetingPlace + PlayMinor: 1 imp (B049) + 2 occs (A109 + filler) -> 2 == 2.
    // B049 grants +2 food, while A109 grants +0 food.
    let mut meeting_game = new_game(1);
    move_to_played(&mut meeting_game, 0, "B049");
    move_to_played(&mut meeting_game, 0, "A109");
    move_to_played(&mut meeting_game, 0, &occ_filler(0));
    meeting_game.public.players[0].supply.set(Good::Food, 0);
    meeting_game.public.players[0].supply.set(Good::Wood, 1);
    meeting_game
        .apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 filler");
    let meeting_food = meeting_game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    meeting_game
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: COST_MINOR.to_string(),
            },
        })
        .expect("MeetingPlace + PlayMinor with B049 and A109");
    assert_eq!(
        meeting_game.public.players[0].supply.food,
        meeting_food + 2,
        "B049 grants +2 food while A109 stays silent on MeetingPlace"
    );

    // MajorImprovement + PlayMinorChoice: B049 grants +2 and A109 grants +3 -> 2 - 2 + 2 + 3 = 5.
    let mut major_game = new_game(0);
    ensure_major_improvement_revealed(&mut major_game);
    move_to_played(&mut major_game, 0, "B049");
    move_to_played(&mut major_game, 0, "A109");
    move_to_played(&mut major_game, 0, &occ_filler(0));
    major_game.public.players[0].supply.set(Good::Food, 2);
    major_game.public.players[0].supply.set(Good::Wood, 0);
    major_game
        .apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinorChoice {
                card_id: CHOICE_MINOR.to_string(),
                option: 1,
            },
        })
        .expect("MajorImprovement + PlayMinorChoice with B049 and A109");
    assert_eq!(
        major_game.public.players[0].supply.food, 5,
        "B049 (+2) and A109 (+3) both fire on MajorImprovement + PlayMinorChoice"
    );
    assert_eq!(major_game.public.players[0].supply.wood, 1);

    // Granted Minor-only action + PlayMinor: granter occ + A109 = 2 occs, B049 = 1 imp -> 2 == 2.
    // B049 grants +2 food, while A109 grants +0 food.
    let mut granted_game = new_game(0);
    move_to_played(&mut granted_game, 0, "B049");
    move_to_played(&mut granted_game, 0, "A109");
    advance_to_round_2_paused_delivery(&mut granted_game, 0);
    let transition = granted_game
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::PlayMinor {
                card_id: COST_MINOR.to_string(),
            }),
        })
        .expect("granted Minor-only PlayMinor with B049 and A109");
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(
        granted_game.public.players[0].supply.food, 2,
        "B049 grants +2 food while A109 stays silent on granted Minor-only action"
    );
}
