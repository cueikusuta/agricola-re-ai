//! D042 教育手当 (Education Bonus): gain resources / field based on
//! occupation play order (1st..6th occupation), non-retroactive.
//!
//! Spec: `data/bga-card-specs/D042.json`
//! - Kind: minor improvement
//! - Cost: 1 food
//! - Prerequisite: 2 improvements (`MinimumImprovements(2)`)
//! - Printed points: 0
//! - Destination: played area (not a traveling card)
//! - Eligibility: 2, 3, and 4 players
//! - Effect: when you play your 1st / 2nd / 3rd / 4th / 5th / 6th occupation
//!   of the game after D042 is in play, immediately gain 1 grain / 1 clay /
//!   1 reed / 1 stone / 1 vegetable / 1 plowed field. Does not apply
//!   retroactively, and 7th+ occupations grant nothing.

use agricola_re_ai::cards::{
    can_play, card_set_for_game, verified_band_d_cards, verified_basic_card_set, CardDefinition,
    CardEffect, CardKind, CardRequirement, CardSet, OccupationOrderReward, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Improvement, Player, Space, Tile};

fn d042_definition() -> CardDefinition {
    verified_band_d_cards()
        .into_iter()
        .find(|card| card.id == "D042")
        .expect("D042 must be defined in verified_band_d_cards")
}

fn dummy_occupation(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn dummy_minor(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn d042_test_game() -> Game {
    let mut definitions = verified_basic_card_set(2)
        .expect("two-player base set")
        .definitions;
    definitions.push(d042_definition());
    for i in 1..=7 {
        definitions.push(dummy_occupation(&format!("D042_OCC_{i}")));
    }
    definitions.push(dummy_minor("D042_IMP_1"));
    definitions.push(dummy_minor("D042_IMP_2"));

    let mut hand0 = vec![
        "D042".to_owned(),
        "D042_IMP_1".to_owned(),
        "D042_IMP_2".to_owned(),
    ];
    for i in 1..=7 {
        hand0.push(format!("D042_OCC_{i}"));
    }
    // Fill player 1's hand with distinct unused base cards (7 occ + 7 minor).
    let mut hand1 = Vec::new();
    let mut occ1 = 0usize;
    let mut min1 = 0usize;
    for def in &definitions {
        if hand0.contains(&def.id) {
            continue;
        }
        match def.kind {
            CardKind::Occupation if occ1 < 7 => {
                hand1.push(def.id.clone());
                occ1 += 1;
            }
            CardKind::MinorImprovement if min1 < 7 => {
                hand1.push(def.id.clone());
                min1 += 1;
            }
            _ => {}
        }
    }

    let set = CardSet { definitions };
    let mut g = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            ..Config::default()
        },
        set,
        vec![hand0, hand1],
    )
    .expect("construct D042 test game");
    g.start_round().expect("start round 1");
    g.public.active_player = 0;
    g.public.start_player = 0;
    g.public.players[0].supply.food = 20;
    g
}

fn prepare_player0_turn(g: &mut Game) {
    g.public.used.remove(&Space::Lessons);
    g.public.used.remove(&Space::MeetingPlace);
    g.public.active_player = 0;
    g.public.workers_placed[0] = 0;
}

fn play_minor_p0(g: &mut Game, card_id: &str) {
    prepare_player0_turn(g);
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_owned(),
        },
    })
    .unwrap_or_else(|e| panic!("play minor {card_id} failed: {e}"));
}

fn play_occupation_p0(g: &mut Game, card_id: &str) {
    prepare_player0_turn(g);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    })
    .unwrap_or_else(|e| panic!("play occupation {card_id} failed: {e}"));
}

#[test]
fn d042_definition_registry_and_eligibility_match_spec() {
    let card = d042_definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Food, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumImprovements(2),
            },
            CardEffect::AfterOccupationPlayOrderReward {
                rewards: vec![
                    OccupationOrderReward::Gain {
                        good: Good::Grain,
                        amount: 1,
                    },
                    OccupationOrderReward::Gain {
                        good: Good::Clay,
                        amount: 1,
                    },
                    OccupationOrderReward::Gain {
                        good: Good::Reed,
                        amount: 1,
                    },
                    OccupationOrderReward::Gain {
                        good: Good::Stone,
                        amount: 1,
                    },
                    OccupationOrderReward::Gain {
                        good: Good::Vegetable,
                        amount: 1,
                    },
                    OccupationOrderReward::PlowField { amount: 1 },
                ],
            },
        ]
    );

    let registry =
        agricola_re_ai::registry::build_default_registry().expect("default registry builds");
    let registered = registry
        .get_by_external("D042")
        .expect("D042 must be reachable through the default registry");
    assert_eq!(registered.to_card_definition(), card);

    // Absent from base 2-player set (preserves verified_basic_card_set).
    let base = verified_basic_card_set(2).expect("base 2p set");
    assert!(base.definition("D042").is_none());

    // Eligible at 2, 3, and 4 players.
    assert!(card_set_for_game(2, true).definition("D042").is_some());
    assert!(card_set_for_game(3, true).definition("D042").is_some());
    assert!(card_set_for_game(4, true).definition("D042").is_some());
}

#[test]
fn d042_requires_two_improvements_and_one_food() {
    let card = d042_definition();
    let set = CardSet {
        definitions: vec![
            card.clone(),
            dummy_minor("M1"),
            dummy_minor("M2"),
            dummy_occupation("O1"),
            dummy_occupation("O2"),
        ],
    };

    let mut player = Player::new(0, 0);
    player.supply.food = 1;

    // 0 improvements -> rejected.
    assert!(!can_play(&set, &card, &player, 1, 0));

    // Occupations do NOT satisfy the 2-improvement prerequisite.
    player.played_cards.push("O1".to_owned());
    player.played_cards.push("O2".to_owned());
    assert!(!can_play(&set, &card, &player, 1, 0));

    // 1 minor improvement -> still rejected.
    player.played_cards.push("M1".to_owned());
    assert!(!can_play(&set, &card, &player, 1, 0));

    // 1 minor + 1 major improvement -> satisfied with 1 food.
    player.improvements.insert(Improvement::Fireplace2);
    assert!(can_play(&set, &card, &player, 1, 0));

    // 0 food -> rejected even with 2 improvements.
    player.supply.food = 0;
    assert!(!can_play(&set, &card, &player, 1, 0));
}

#[test]
fn d042_grants_sequential_rewards_for_1st_through_6th_occupation_and_none_on_7th() {
    let mut g = d042_test_game();

    // Play 2 minor improvements to meet the prerequisite, then play D042.
    play_minor_p0(&mut g, "D042_IMP_1");
    play_minor_p0(&mut g, "D042_IMP_2");
    play_minor_p0(&mut g, "D042");

    // Playing D042 itself grants no resources or fields.
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);
    assert_eq!(g.public.players[0].supply.stone, 0);
    assert_eq!(g.public.players[0].supply.vegetable, 0);
    assert_eq!(g.public.players[0].fields(), 0);

    // 1st occupation -> +1 grain.
    play_occupation_p0(&mut g, "D042_OCC_1");
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.clay, 0);

    // 2nd occupation -> +1 clay.
    play_occupation_p0(&mut g, "D042_OCC_2");
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // 3rd occupation -> +1 reed.
    play_occupation_p0(&mut g, "D042_OCC_3");
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(g.public.players[0].supply.stone, 0);

    // 4th occupation -> +1 stone.
    play_occupation_p0(&mut g, "D042_OCC_4");
    assert_eq!(g.public.players[0].supply.stone, 1);
    assert_eq!(g.public.players[0].supply.vegetable, 0);

    // 5th occupation -> +1 vegetable.
    play_occupation_p0(&mut g, "D042_OCC_5");
    assert_eq!(g.public.players[0].supply.vegetable, 1);
    assert_eq!(g.public.players[0].fields(), 0);

    // 6th occupation -> +1 plowed field.
    play_occupation_p0(&mut g, "D042_OCC_6");
    assert_eq!(g.public.players[0].fields(), 1);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(g.public.players[0].supply.stone, 1);
    assert_eq!(g.public.players[0].supply.vegetable, 1);

    // 7th occupation -> no additional reward.
    play_occupation_p0(&mut g, "D042_OCC_7");
    assert_eq!(g.public.players[0].fields(), 1);
    assert_eq!(g.public.players[0].supply.grain, 1);
    assert_eq!(g.public.players[0].supply.clay, 1);
    assert_eq!(g.public.players[0].supply.reed, 1);
    assert_eq!(g.public.players[0].supply.stone, 1);
    assert_eq!(g.public.players[0].supply.vegetable, 1);
}

#[test]
fn d042_is_non_retroactive_and_uses_total_occupation_order() {
    let mut g = d042_test_game();

    // Play 2 occupations BEFORE D042 is played.
    play_occupation_p0(&mut g, "D042_OCC_1");
    play_occupation_p0(&mut g, "D042_OCC_2");

    // Meet prerequisite and play D042.
    play_minor_p0(&mut g, "D042_IMP_1");
    play_minor_p0(&mut g, "D042_IMP_2");
    play_minor_p0(&mut g, "D042");

    // Must NOT retroactively grant 1st (grain) or 2nd (clay) rewards.
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.reed, 0);

    // Next occupation is the 3rd overall -> grants 1 reed (NOT grain).
    play_occupation_p0(&mut g, "D042_OCC_3");
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].supply.clay, 0);
    assert_eq!(g.public.players[0].supply.reed, 1);

    // 4th -> 1 stone, 5th -> 1 vegetable, 6th -> 1 field.
    play_occupation_p0(&mut g, "D042_OCC_4");
    assert_eq!(g.public.players[0].supply.stone, 1);

    play_occupation_p0(&mut g, "D042_OCC_5");
    assert_eq!(g.public.players[0].supply.vegetable, 1);

    play_occupation_p0(&mut g, "D042_OCC_6");
    assert_eq!(g.public.players[0].fields(), 1);
}

#[test]
fn d042_sixth_occupation_succeeds_gracefully_when_farm_has_no_empty_space() {
    let mut g = d042_test_game();

    play_minor_p0(&mut g, "D042_IMP_1");
    play_minor_p0(&mut g, "D042_IMP_2");
    play_minor_p0(&mut g, "D042");

    for i in 1..=5 {
        play_occupation_p0(&mut g, &format!("D042_OCC_{i}"));
    }

    // Fill every empty farm cell with a field so no cell can be plowed.
    for cell in &mut g.public.players[0].farm {
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    let fields_before = g.public.players[0].fields();

    // 6th occupation must still succeed cleanly without failing on a full farm.
    play_occupation_p0(&mut g, "D042_OCC_6");
    assert_eq!(g.public.players[0].fields(), fields_before);
    assert!(g.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D042_OCC_6"));
}

#[test]
fn d042_card_effect_serde_roundtrip() {
    let card = d042_definition();
    let json = serde_json::to_string(&card).expect("serialize D042");
    let decoded: CardDefinition = serde_json::from_str(&json).expect("deserialize D042");
    assert_eq!(decoded, card);
}
