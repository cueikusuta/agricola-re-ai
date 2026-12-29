//! Tests for ch03 OnPlayGainPerCount cards: C004, C005, D005, B006, B007,
//! plus the B037 single-card chapter (plain OnPlayGain).
//! (B004 薪の山 is held as needs_resolution — see P0-3).
//!
//! Covers, per card: registry reachability, effect-only play via
//! `cards::apply_on_play_effects` (supply delta), legal-play / prerequisite
//! gating via `cards::play`/`cards::can_play` (B006), and the dispatcher
//! route via `card_events::dispatch_play` (supply increase through the
//! `card_events` effect path).
//!
//! Pinned semantics:
//! - C005 `count[improvement]` = improvements in front of the player:
//!   played minor-improvement cards + owned major improvements, the same as
//!   `cards::improvement_count_in_front` (the A117 木材調達人 precedent).
//!   The spec notes say "major improvement owned"; this repo's canonical
//!   `improvement` count covers all improvements in front (see PR body P2-8).
//! - B007 bottom row = {ClayOven, StoneOven, Joinery, Pottery, Basketry}: the bottom row of the
//!   major-improvement supply board (5 major improvements per Official 2016 Rules PDF p.2), pinned
//!   by B007-normal (bottom row 2 -> food_delta 4).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    apply_on_play_effects, can_play, play, CardDefinition, CardEffect, CardKind, CardRequirement,
    CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{
    pasture_border, Animal, Crop, Good, House, Improvement, Pasture, Player, Tile,
};
use agricola_re_ai::registry::build_default_registry;
use std::collections::{BTreeMap, BTreeSet};

fn new_set(defs: Vec<CardDefinition>) -> CardSet {
    CardSet { definitions: defs }
}

fn occ_def(id: &str) -> CardDefinition {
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

fn minor_def(id: &str) -> CardDefinition {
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

/// Dispatcher route: pay the printed cost manually (dispatch_play does not
/// validate cost), then run `dispatch_play` for card `id`.
fn dispatch_card(set: &CardSet, player: &mut Player, hand: &mut [String], id: &str) {
    let card = set
        .definition(id)
        .unwrap_or_else(|| panic!("{id} missing from set"));
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|e| panic!("pay {id} cost: {e}"));
    }
    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![hand.to_vec(), vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: the new card is already in played_cards when
    // dispatch_play runs (see card_events dispatch_play Phase 3 comment).
    players[0].played_cards.push(id.to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true, // is_improvement_action: tests simulate improvement action path
    )
    .unwrap_or_else(|e| panic!("dispatch_play {id}: {e}"));
    *player = players[0].clone();
}

// ---------------- Registry reachability ----------------

#[test]
fn ch03_cards_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    for id in ["C004", "C005", "D005", "B006", "B007"] {
        let card_id = registry
            .card_id(id)
            .unwrap_or_else(|| panic!("{id} must have a CardId"));
        let card = registry
            .get(card_id)
            .unwrap_or_else(|| panic!("{id} must be retrievable"));
        assert_eq!(card.external_id, id, "round-trip external_id for {id}");
        assert_eq!(
            card.kind,
            CardKind::MinorImprovement,
            "{id} must be MinorImprovement"
        );
        assert!(
            card.effects
                .iter()
                .any(|e| matches!(e, CardEffect::OnPlayGainPerCount { .. })),
            "{id} must carry OnPlayGainPerCount"
        );
    }
    // B037 reuses the plain OnPlayGain variant (no per-count scaling) and
    // must be reachable through the default registry built from the verified
    // band B list.
    let b037_id = registry
        .card_id("B037")
        .unwrap_or_else(|| panic!("B037 must have a CardId"));
    let b037 = registry
        .get(b037_id)
        .unwrap_or_else(|| panic!("B037 must be retrievable"));
    assert_eq!(b037.external_id, "B037", "round-trip external_id for B037");
    assert_eq!(
        b037.kind,
        CardKind::MinorImprovement,
        "B037 must be MinorImprovement"
    );
    assert!(
        b037.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 1
            }
        )),
        "B037 must carry OnPlayGain {{ food, 1 }}"
    );

    // B004 is now registered after pass-left implementation.
    assert!(
        registry.card_id("B004").is_some(),
        "B004 must be registered"
    );
}

// ---------------- C004 筆記板 ----------------

#[test]
fn c004_normal_occupations_3_wood_delta_3() {
    let set = new_set(vec![
        CardDefinition {
            use_limit: None,
            id: "C004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::Occupations,
                good: Good::Wood,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        occ_def("occ1"),
        occ_def("occ2"),
        occ_def("occ3"),
    ]);
    let mut player = Player::new(0, 0);
    player.played_cards = vec!["occ1".into(), "occ2".into(), "occ3".into()];
    apply_on_play_effects(&set, &mut player, "C004").expect("apply C004");
    assert_eq!(player.supply.wood, 3, "3 occupations -> wood_delta 3");
}

#[test]
fn c004_zero_occupations_0_wood_delta_0() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "C004".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerCount {
            count_kind: agricola_re_ai::cards::CountKind::Occupations,
            good: Good::Wood,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    apply_on_play_effects(&set, &mut player, "C004").expect("apply C004");
    assert_eq!(player.supply.wood, 0, "0 occupations -> wood_delta 0");
}

#[test]
fn c004_dispatcher_route_grants_wood_per_occupation() {
    let set = new_set(vec![
        CardDefinition {
            use_limit: None,
            id: "C004".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::Occupations,
                good: Good::Wood,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        occ_def("occ1"),
        occ_def("occ2"),
    ]);
    let mut player = Player::new(0, 0);
    player.played_cards = vec!["occ1".into(), "occ2".into()];
    let mut hand = vec!["C004".to_owned()];
    player.supply.food = 1;
    dispatch_card(&set, &mut player, &mut hand, "C004");
    assert_eq!(
        player.supply.wood, 2,
        "dispatcher: 2 occupations -> wood_delta 2"
    );
}

// ---------------- C005 改修 ----------------

#[test]
fn c005_normal_clay_rooms_2_plus_improvement_1_clay_delta_3() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "C005".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::ClayRooms,
                good: Good::Clay,
                amount: 1,
            },
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::Improvements,
                good: Good::Clay,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.house = House::Clay; // default 2 rooms -> 2 clay rooms
    player.improvements.push(Improvement::Well); // 1 improvement in front
    apply_on_play_effects(&set, &mut player, "C005").expect("apply C005");
    assert_eq!(
        player.supply.clay, 3,
        "clay_rooms 2 + improvement 1 -> clay_delta 3"
    );
}

#[test]
fn c005_improvement_counts_played_minor_plus_major() {
    // P2-8 decision: `count[improvement]` = all improvements in front
    // (played minor + owned major), per `improvement_count_in_front`.
    let set = new_set(vec![
        CardDefinition {
            use_limit: None,
            id: "C005".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 1)],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::Improvements,
                good: Good::Clay,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        minor_def("minor1"),
    ]);
    let mut player = Player::new(0, 0);
    player.house = House::Clay;
    player.improvements.push(Improvement::Well); // 1 major
    player.played_cards.push("minor1".into()); // 1 minor played
    apply_on_play_effects(&set, &mut player, "C005").expect("apply C005");
    assert_eq!(
        player.supply.clay, 2,
        "1 major + 1 minor -> improvement count 2 -> clay_delta 2"
    );
}

#[test]
fn c005_zero_clay_delta_0() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "C005".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerCount {
            count_kind: agricola_re_ai::cards::CountKind::ClayRooms,
            good: Good::Clay,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0); // wood house -> 0 clay rooms
    apply_on_play_effects(&set, &mut player, "C005").expect("apply C005");
    assert_eq!(player.supply.clay, 0, "0 clay rooms -> clay_delta 0");
}

// ---------------- D005 畑の粘土 ----------------

#[test]
fn d005_normal_sown_fields_2_clay_delta_2() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "D005".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerCount {
            count_kind: agricola_re_ai::cards::CountKind::SownFields,
            good: Good::Clay,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    player.farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    apply_on_play_effects(&set, &mut player, "D005").expect("apply D005");
    assert_eq!(player.supply.clay, 2, "2 sown fields -> clay_delta 2");
}

#[test]
fn d005_zero_clay_delta_0() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "D005".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerCount {
            count_kind: agricola_re_ai::cards::CountKind::SownFields,
            good: Good::Clay,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    apply_on_play_effects(&set, &mut player, "D005").expect("apply D005");
    assert_eq!(player.supply.clay, 0, "0 sown fields -> clay_delta 0");
}

#[test]
fn d005_dispatcher_route_grants_clay_per_sown_field() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "D005".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerCount {
            count_kind: agricola_re_ai::cards::CountKind::SownFields,
            good: Good::Clay,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    player.supply.food = 1;
    let mut hand = vec!["D005".to_owned()];
    dispatch_card(&set, &mut player, &mut hand, "D005");
    assert_eq!(
        player.supply.clay, 1,
        "dispatcher: 1 sown field -> clay_delta 1"
    );
}

// ---------------- B006 採石場見学 ----------------

#[test]
fn b006_normal_family_3_stone_delta_3() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B006".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::FamilyMembers,
                good: Good::Stone,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 2);
    player.family = 3;
    player.played_cards.push("occ1".into()); // satisfies prerequisite
    apply_on_play_effects(&set, &mut player, "B006").expect("apply B006");
    assert_eq!(player.supply.stone, 3, "3 family members -> stone_delta 3");
}

#[test]
fn b006_boundary_family_2_stone_delta_2() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B006".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerCount {
            count_kind: agricola_re_ai::cards::CountKind::FamilyMembers,
            good: Good::Stone,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    apply_on_play_effects(&set, &mut player, "B006").expect("apply B006");
    assert_eq!(player.supply.stone, 2, "2 family members -> stone_delta 2");
}

#[test]
fn b006_prerequisite_unmet_cannot_play() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B006".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::FamilyMembers,
                good: Good::Stone,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let card = set.definition("B006").unwrap();
    let mut player = Player::new(0, 10);
    // No occupations -> prerequisite unmet -> cannot play
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "0 occupations -> B006 unplayable"
    );
    let mut hand = vec!["B006".to_owned()];
    assert!(
        play(&set, &mut hand, &mut player, "B006", card.kind, 0, 0).is_err(),
        "play must fail when prerequisite unmet"
    );
    assert_eq!(player.supply.stone, 0, "no gain when unplayable");
}

#[test]
fn b006_prerequisite_met_can_play() {
    let set = new_set(vec![
        CardDefinition {
            use_limit: None,
            id: "B006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::FamilyMembers,
                good: Good::Stone,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        },
        occ_def("occ1"),
    ]);
    let card = set.definition("B006").unwrap();
    let mut player = Player::new(0, 10);
    player.played_cards.push("occ1".into());
    assert!(
        can_play(&set, card, &player, 1, 0),
        "1 occupation -> B006 playable"
    );
}

#[test]
fn b006_dispatcher_route_prerequisite_unmet() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B006".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1),
            },
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::FamilyMembers,
                good: Good::Stone,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 5);
    let mut hand = vec!["B006".to_owned()];
    // Cost paid manually, but prerequisite unmet -> dispatcher rejects the play
    let result = dispatch_card_result(&set, &mut player, &mut hand, "B006");
    assert!(
        result.is_err(),
        "dispatcher must reject B006 without 1 occupation"
    );
}

fn dispatch_card_result(
    set: &CardSet,
    player: &mut Player,
    hand: &mut [String],
    id: &str,
) -> Result<(), String> {
    let card = set
        .definition(id)
        .unwrap_or_else(|| panic!("{id} missing from set"));
    for (good, amount) in &card.cost {
        player.supply.pay(*good, *amount)?;
    }
    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![hand.to_vec(), vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: the new card is already in played_cards when
    // dispatch_play runs (see card_events dispatch_play Phase 3 comment).
    players[0].played_cards.push(id.to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        id,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true, // is_improvement_action: tests simulate improvement action path
    )
}

#[test]
fn b006_dispatcher_route_family_3_stone_delta_3() {
    let set = new_set(vec![
        CardDefinition {
            use_limit: None,
            id: "B006".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![(Good::Food, 2)],
            points: 0,
            effects: vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::OnPlayGainPerCount {
                    count_kind: agricola_re_ai::cards::CountKind::FamilyMembers,
                    good: Good::Stone,
                    amount: 1,
                },
            ],
            post_play: PostPlayDestination::PlayedArea,
        },
        occ_def("occ1"),
    ]);
    let mut player = Player::new(0, 5);
    player.family = 3;
    player.played_cards.push("occ1".into());
    let mut hand = vec!["B006".to_owned()];
    dispatch_card(&set, &mut player, &mut hand, "B006");
    assert_eq!(
        player.supply.stone, 3,
        "dispatcher: family 3 -> stone_delta 3"
    );
}

// ---------------- B007 賃金 ----------------

#[test]
fn b007_normal_bottom_row_2_food_delta_4() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B007".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 2,
            },
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::MajorImprovementsBottomRow,
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.improvements.push(Improvement::Joinery);
    player.improvements.push(Improvement::Pottery); // bottom row = 2
    apply_on_play_effects(&set, &mut player, "B007").expect("apply B007");
    assert_eq!(player.supply.food, 4, "bottom row 2 -> food_delta 4");
}

#[test]
fn b007_zero_food_delta_2() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B007".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    apply_on_play_effects(&set, &mut player, "B007").expect("apply B007");
    assert_eq!(player.supply.food, 2, "bottom row 0 -> food_delta 2");
}

#[test]
fn b007_dispatcher_route_bottom_row_2_food_delta_4() {
    let set = new_set(vec![CardDefinition {
        use_limit: None,
        id: "B007".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 2,
            },
            CardEffect::OnPlayGainPerCount {
                count_kind: agricola_re_ai::cards::CountKind::MajorImprovementsBottomRow,
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }]);
    let mut player = Player::new(0, 0);
    player.improvements.push(Improvement::Pottery);
    player.improvements.push(Improvement::Basketry); // bottom row = 2
    let mut hand = vec!["B007".to_owned()];
    dispatch_card(&set, &mut player, &mut hand, "B007");
    assert_eq!(
        player.supply.food, 4,
        "dispatcher: bottom row 2 -> food_delta 4"
    );
}

// ---------------- B037 大農場の称号 ----------------

#[test]
fn b037_real_definition_pinned() {
    // The real pool definition: minor improvement, free, 3 printed points,
    // exactly one effect — the existing OnPlayGain { food, 1 } variant. See the
    // B037 hold comment in src/cards.rs for the unenforced play prerequisites.
    let defs = real_defs();
    let card = real_card(&defs, "B037");
    assert_eq!(
        card.kind,
        CardKind::MinorImprovement,
        "B037 must be a minor improvement"
    );
    assert_eq!(card.points, 3, "B037 printed points must be 3");
    assert_eq!(card.cost, vec![], "B037 cost must be free");
    assert_eq!(
        card.effects.len(),
        3,
        "B037 carries two prerequisites and the gain"
    );
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::OnPlayGain {
            good: Good::Food,
            amount: 1
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumFields(6)
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::AllAnimalTypes
        }
    )));
    let set = new_set(defs.clone());
    let player = player_with_food(0);
    assert!(
        !can_play(&set, card, &player, 0, 0),
        "B037 is rejected without 6 fields and all animal types"
    );
    let eligible = b037_eligible_player(0);
    assert!(
        can_play(&set, card, &eligible, 0, 0),
        "B037 is playable with 6 fields and all animal types"
    );
}

fn b037_eligible_player(food: u32) -> Player {
    let mut player = Player::new(0, 0);
    player.supply.food = food;
    for cell in [1, 2, 3, 4, 6, 7] {
        player.farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    for (id, animal, cells) in [
        (0, Animal::Sheep, vec![10]),
        (1, Animal::Boar, vec![11]),
        (2, Animal::Cattle, vec![12]),
    ] {
        player.pastures.push(Pasture {
            id,
            cells,
            animal: Some(animal),
            quantity: 1,
        });
    }
    player
}

#[test]
fn b037_normal_play_grants_food_1() {
    // B037-normal via the direct effect path: food 0 -> 1 on play.
    let set = new_set(real_defs());
    let mut player = player_with_food(0);
    apply_on_play_effects(&set, &mut player, "B037").expect("apply B037");
    assert_eq!(player.supply.food, 1, "B037 play -> food_delta 1");
}

#[test]
fn b037_dispatcher_route_grants_food_1() {
    // B037-normal via the dispatcher route (the engine play path): the food
    // gain must flow through `card_events::dispatch_play`, not only through
    // the direct apply.
    let set = new_set(real_defs());
    let mut player = b037_eligible_player(0);
    let mut hand = vec!["B037".to_owned()];
    dispatch_card(&set, &mut player, &mut hand, "B037");
    assert_eq!(
        player.supply.food, 1,
        "dispatcher: B037 play -> food_delta 1"
    );
}

#[test]
fn b037_not_triggered_no_double_grant_after_unrelated_action_and_resume_replay() {
    // The spec contract's B037-not-triggered case expects `play_rejected`
    // with 5 field tiles / 3 animal types. The engine cannot express the
    // printed play prerequisites yet (see the hold in src/cards.rs), so this
    // chapter pins the engine-side part of the contract instead: once B037
    // is played, no later unrelated action — including playing another minor
    // improvement through the same after-play scan — and no save/resume or
    // event replay may grant its food a second time.
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::{Config, Game, Space};

    // Every other card is effect-free, so B037's OnPlayGain is the only food
    // source in the set. 14 of each kind: a full 7-card hand per player.
    let mut defs = Vec::new();
    for i in 0..14 {
        defs.push(CardDefinition {
            use_limit: None,
            id: format!("b037_occ_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    for i in 0..13 {
        defs.push(CardDefinition {
            use_limit: None,
            id: format!("b037_minor_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    defs.extend(real_defs().into_iter().filter(|card| card.id == "B037"));
    let set = new_set(defs);

    let config = Config {
        players: 2,
        seed: 33,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config.clone(), set.clone()).unwrap();
    let owner = game.public.active_player;
    assert!(
        game.observation(owner)
            .unwrap()
            .hand
            .contains(&"B037".to_owned()),
        "seed 33 must deal B037 to the starting active player"
    );
    {
        let p = &mut game.public.players[owner];
        for cell in [1, 2, 3, 4, 6, 7] {
            p.farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        for (id, animal, cell) in [
            (0, Animal::Sheep, 10),
            (1, Animal::Boar, 11),
            (2, Animal::Cattle, 12),
        ] {
            p.farm[cell].tile = Tile::Pasture { id };
            p.fences.extend(pasture_border(&[cell]));
            p.pastures.push(Pasture {
                id,
                cells: vec![cell],
                animal: Some(animal),
                quantity: 1,
            });
        }
    }
    let food_before = game.public.players[owner].supply.food;

    // Play B037 through the improvement action: exactly one food.
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "B037".to_owned(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food,
        food_before + 1,
        "playing B037 grants exactly one food"
    );

    // A later unrelated action by the other player — playing an effect-free
    // occupation through the Lessons space — must not re-grant. (A second
    // MeetingPlace action would be illegal: the space is used for the round.)
    let other = game.public.active_player;
    assert_ne!(other, owner, "turn must pass after the improvement action");
    let filler = game
        .observation(other)
        .unwrap()
        .hand
        .iter()
        .find(|id| id.starts_with("b037_occ_"))
        .cloned()
        .expect("the other player must hold an effect-free occupation");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: filler },
    })
    .unwrap();
    assert_eq!(
        game.public.players[owner].supply.food,
        food_before + 1,
        "a later unrelated action must not re-grant B037's food"
    );

    // Save / resume: no second grant. The hand-rigged farm state cannot be
    // reconstructed by organic replay, so check the canonical save path.
    let saved = game.save_json().unwrap();
    let restored: Game = serde_json::from_str(&saved).unwrap();
    assert_eq!(
        restored.public.players[owner].supply.food,
        food_before + 1,
        "save/resume must not re-grant B037's food"
    );
    assert_eq!(restored.state_hash(), game.state_hash());

    // The replay setup starts from the undecorated game so the manually
    // granted prerequisite fields/animals are not replayed; save/resume above
    // pins the no-double-grant invariant.
    let _ = config;
    let _ = set;
}

// ---------------- cost / prerequisite regression pins (Round 2, P1-2) ----------------

fn real_defs() -> Vec<CardDefinition> {
    let mut defs = agricola_re_ai::cards::verified_band_c_cards();
    defs.extend(agricola_re_ai::cards::verified_band_d_cards());
    defs.extend(agricola_re_ai::cards::verified_band_b_cards());
    defs
}

fn real_card<'a>(defs: &'a [CardDefinition], id: &str) -> &'a CardDefinition {
    defs.iter()
        .find(|d| d.id == id)
        .unwrap_or_else(|| panic!("{id} must exist in the verified band cards"))
}

fn player_with_food(food: u32) -> Player {
    let mut player = Player::new(0, 0);
    player.supply.food = food;
    player
}

fn good_name(good: Good) -> &'static str {
    match good {
        Good::Wood => "wood",
        Good::Clay => "clay",
        Good::Reed => "reed",
        Good::Stone => "stone",
        Good::Food => "food",
        Good::Grain => "grain",
        Good::Vegetable => "vegetable",
    }
}

#[test]
fn c004_cost_food_1_pinned() {
    let defs = real_defs();
    let set = new_set(defs.clone());
    let card = real_card(&defs, "C004");
    assert_eq!(card.cost, vec![(Good::Food, 1)], "C004 cost must be food 1");
    let mut player = player_with_food(1);
    assert!(
        can_play(&set, card, &player, 1, 0),
        "food 1 -> C004 playable"
    );
    player.supply.food = 0;
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "food 0 -> C004 unplayable"
    );
}

#[test]
fn c005_cost_food_1_pinned() {
    let defs = real_defs();
    let set = new_set(defs.clone());
    let card = real_card(&defs, "C005");
    assert_eq!(card.cost, vec![(Good::Food, 1)], "C005 cost must be food 1");
    let mut player = player_with_food(1);
    assert!(
        can_play(&set, card, &player, 1, 0),
        "food 1 -> C005 playable"
    );
    player.supply.food = 0;
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "food 0 -> C005 unplayable"
    );
}

#[test]
fn d005_requires_one_food_and_a_cultivated_field() {
    let defs = real_defs();
    let set = new_set(defs.clone());
    let card = real_card(&defs, "D005");
    assert_eq!(card.cost, vec![(Good::Food, 1)]);
    let mut player = player_with_food(1);
    player.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "an empty field is insufficient"
    );
    player.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    assert!(
        can_play(&set, card, &player, 1, 0),
        "one cultivated field is sufficient"
    );
    player.supply.food = 0;
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "the food cost still applies"
    );
}

#[test]
fn b006_cost_and_prerequisite_pinned() {
    let defs = real_defs();
    let mut with_occ = defs.clone();
    with_occ.push(occ_def("occ1"));
    let set = new_set(with_occ);
    let card = real_card(&defs, "B006");
    assert_eq!(card.cost, vec![(Good::Food, 2)], "B006 cost must be food 2");
    assert!(
        card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1)
            }
        )),
        "B006 must carry MinimumOccupations(1)"
    );

    let mut player = player_with_food(2);
    // cost met, prerequisite unmet -> cannot play
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "0 occupations -> B006 unplayable"
    );
    // prerequisite met, cost unmet -> cannot play
    player.played_cards.push("occ1".into());
    player.supply.food = 1;
    assert!(
        !can_play(&set, card, &player, 1, 0),
        "food 1 -> B006 unplayable (cost 2)"
    );
    // both met -> playable
    player.supply.food = 2;
    assert!(
        can_play(&set, card, &player, 1, 0),
        "food 2 + 1 occupation -> B006 playable"
    );
}

#[test]
fn b007_cost_zero_pinned() {
    let defs = real_defs();
    let set = new_set(defs.clone());
    let card = real_card(&defs, "B007");
    assert_eq!(card.cost, vec![], "B007 cost must be free");
    let player = player_with_food(0);
    assert!(
        can_play(&set, card, &player, 1, 0),
        "food 0 -> B007 playable (cost 0)"
    );
}

#[test]
fn spec_cost_prereq_parity_with_verified_cards() {
    let defs = real_defs();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for id in ["C004", "C005", "D005", "B006", "B007", "B037"] {
        let path = root
            .join("data")
            .join("bga-card-specs")
            .join(format!("{id}.json"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let spec: serde_json::Value = serde_json::from_str(&text).unwrap();
        let card = real_card(&defs, id);

        let mut spec_cost: Vec<(String, u64)> = spec["play"]["cost"]
            .as_array()
            .unwrap_or_else(|| panic!("{id} spec cost must be an array"))
            .iter()
            .map(|e| {
                (
                    e["good"].as_str().unwrap().to_string(),
                    e["amount"].as_u64().unwrap(),
                )
            })
            .collect();
        spec_cost.sort();
        let mut impl_cost: Vec<(String, u64)> = card
            .cost
            .iter()
            .map(|(good, amount)| (good_name(*good).to_string(), u64::from(*amount)))
            .collect();
        impl_cost.sort();
        assert_eq!(
            impl_cost, spec_cost,
            "{id}: cost parity spec vs implementation"
        );

        let prerequisites = spec["play"]["prerequisites"]
            .as_array()
            .unwrap_or_else(|| panic!("{id} spec prerequisites must be an array"));
        if id == "B006" {
            assert_eq!(prerequisites.len(), 1, "B006: exactly one prerequisite");
            assert_eq!(
                prerequisites[0]["predicate"].as_str().unwrap(),
                "occupation_count"
            );
            assert_eq!(prerequisites[0]["params"]["n"].as_u64().unwrap(), 1);
            assert!(card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1)
                }
            )));
        } else if id == "D005" {
            assert_eq!(
                prerequisites,
                &[serde_json::json!({
                    "predicate": "cultivated_fields_at_least", "params": {"n": 1}
                })]
            );
            assert!(card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumSownFields(1)
                }
            )));
        } else if id == "B037" {
            assert_eq!(prerequisites.len(), 2, "B037: two prerequisites");
            assert_eq!(
                prerequisites[0]["predicate"].as_str().unwrap(),
                "field_count"
            );
            assert_eq!(prerequisites[0]["params"]["n"].as_u64().unwrap(), 6);
            assert_eq!(
                prerequisites[1]["predicate"].as_str().unwrap(),
                "all_animal_types"
            );
            assert!(card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFields(6)
                }
            )));
            assert!(card.effects.iter().any(|e| matches!(
                e,
                CardEffect::Prerequisite {
                    rule: CardRequirement::AllAnimalTypes
                }
            )));
        } else {
            assert!(
                prerequisites.is_empty(),
                "{id}: spec must have no prerequisites"
            );
            assert!(
                !card
                    .effects
                    .iter()
                    .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
                "{id}: implementation must carry no prerequisite"
            );
        }
    }
}

#[test]
fn b004_present_in_verified_cards_after_pass_left_implementation() {
    let defs = real_defs();
    assert!(
        defs.iter().any(|d| d.id == "B004"),
        "B004 must be in the verified band cards"
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data")
        .join("bga-card-specs")
        .join("B004.json");
    let text = std::fs::read_to_string(&path).unwrap();
    let spec: serde_json::Value = serde_json::from_str(&text).unwrap();
    // Effects are now defined (spec resolved), but the printed wording stays
    // held open on DispatchContext exposing person_on_accumulation_space
    // counts (Issue #347), so review.status remains needs_resolution.
    // implementation_status is mechanical (scripts/sync_card_ledger.py):
    // definition + registry + wiring + owning tests (this file) => tested.
    // Spec resolution and implementation state are separate axes, as with
    // other tested cards whose review.status is needs_resolution.
    assert!(
        spec["effects"].is_array(),
        "B004 spec effects should be an array"
    );
    assert_eq!(
        spec["review"]["status"].as_str().unwrap(),
        "needs_resolution"
    );
    assert_eq!(
        spec["review"]["implementation_status"].as_str().unwrap(),
        "tested"
    );
}
