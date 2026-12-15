//! A006 納屋 (Storage Barn) contract tests.
//!
//! Cross-checked sources:
//! - data/bga-card-base-ledger.csv row A006 (card_text 照合起点):
//!   「大きい進歩の井戸、家具製作所、製陶所、カゴ製作所のいずれかがあれば、
//!   すぐに石材、木材、レンガ、葦の対応する1つをそれぞれ得る。このカードは
//!   あなたの前に置かず、左隣のプレイヤーの手札に入れる。」
//! - data/bga-card-specs/A006.json (implementation_status "tested")
//! - data/bga-card-tests/A006.json:
//!   A006-normal: owned ["well", "pottery"] -> +1 stone +1 clay
//!   A006-zero:   owned []                 -> gains nothing
//!
//! Printed-text semantics: on play, the owner gains 1 of the good paired
//! with each paired major improvement already built — Well→stone,
//! Joinery→wood, Pottery→clay, Basketmaker's Workshop→reed. Every owned
//! pair grants exactly one of its good; improvements outside the four
//! pairs (fireplaces, ovens) grant nothing. Mandatory (spec
//! `optional: false`, no 「〜してもよい」 phrasing). The card is not placed
//! in front of the owner: after play it enters the LEFT NEIGHBOUR's hand
//! (spec `post_play.destination = "left_neighbor_hand"`).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::card_pool::Eligibility;
use agricola_re_ai::card_zones::validate_card_partition;
use agricola_re_ai::cards::{
    apply_on_play_effects, can_play, play as play_card, CardDefinition, CardEffect, CardKind,
    CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Improvement, Player};
use agricola_re_ai::registry::build_default_registry;

fn a006_def() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A006".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGainPerMatchingImprovement {
            pairs: vec![
                (Improvement::Well, Good::Stone),
                (Improvement::Joinery, Good::Wood),
                (Improvement::Pottery, Good::Clay),
                (Improvement::Basketry, Good::Reed),
            ],
        }],
        post_play: PostPlayDestination::LeftNeighborHand,
    }
}

fn set_with_a006() -> CardSet {
    CardSet {
        definitions: vec![a006_def()],
    }
}

fn player_with(improvements: &[Improvement]) -> Player {
    let mut p = Player::new(0, 0);
    p.improvements.extend_from_slice(improvements);
    p
}

/// Two-player dispatch of a played A006 (already moved into played_cards,
/// the state dispatch_play expects — see its Phase 3 comment). Returns the
/// owner after play, the owner's hand and the left neighbour's hand.
fn dispatch_a006(set: &CardSet, player: &Player) -> (Player, Vec<String>, Vec<String>) {
    try_dispatch_a006(set, player).expect("A006 play must dispatch cleanly")
}

fn try_dispatch_a006(
    set: &CardSet,
    player: &Player,
) -> Result<(Player, Vec<String>, Vec<String>), String> {
    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    players[0].played_cards.push("A006".to_owned());
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "A006",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &std::collections::BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )?;
    Ok((
        players[0].clone(),
        cards.hands[0].clone(),
        cards.hands[1].clone(),
    ))
}

#[test]
fn a006_projection_and_dispatch_agree_for_all_ownership_combinations() {
    let set = set_with_a006();
    let majors = [
        Improvement::Well,
        Improvement::Joinery,
        Improvement::Pottery,
        Improvement::Basketry,
    ];
    for mask in 0..16 {
        let owned: Vec<_> = majors
            .iter()
            .enumerate()
            .filter_map(|(i, &major)| (mask & (1 << i) != 0).then_some(major))
            .collect();
        let mut projected = player_with(&owned);
        projected.supply.wood = 2;
        let (actual, _, _) = dispatch_a006(&set, &projected);
        apply_on_play_effects(&set, &mut projected, "A006").unwrap();
        assert_eq!(actual.supply, projected.supply, "mask {mask}");
    }
}

#[test]
fn a006_overflow_preserves_each_entry_points_diagnostic() {
    let set = set_with_a006();
    let mut player = player_with(&[Improvement::Well]);
    player.supply.stone = u32::MAX;
    assert_eq!(
        try_dispatch_a006(&set, &player).unwrap_err(),
        "resource overflow"
    );
    assert_eq!(
        apply_on_play_effects(&set, &mut player, "A006").unwrap_err(),
        "card resource overflow"
    );
    assert_eq!(player.supply.stone, u32::MAX);
}

#[test]
fn a006_registered_as_free_zero_point_minor_improvement() {
    let registry = build_default_registry().unwrap();
    let card_id = registry.card_id("A006").unwrap();
    let card = registry.get(card_id).unwrap();
    assert_eq!(card.cost, vec![], "A006 must be free");
    assert_eq!(card.points, 0, "A006 carries no printed points");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(
        !card
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
        "A006 must carry no prerequisite"
    );
    assert!(
        !card
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::PostPlayPassLeft)),
        "the hand pass lives in post_play"
    );
}

#[test]
fn a006_no_player_count_restriction() {
    let registry = build_default_registry().unwrap();
    let card_id = registry.card_id("A006").unwrap();
    let card = registry.get(card_id).unwrap();
    for players in 2..=4 {
        assert_eq!(
            card.review.eligibility_at(players),
            Some(Eligibility::Yes),
            "A006 is eligible at {players} players"
        );
    }
    assert_eq!(card.review.eligibility_at(1), None);
    assert_eq!(card.review.eligibility_at(5), None);
}

#[test]
fn a006_normal_owned_pairs_each_pay_one_good() {
    // data/bga-card-tests/A006.json "A006-normal": owned ["well", "pottery"].
    let set = set_with_a006();
    let mut p = player_with(&[Improvement::Well, Improvement::Pottery]);
    p.supply.food = 3;
    let result = apply_on_play_effects(&set, &mut p, "A006");
    assert_eq!(result, Ok(()), "the mandatory on-play effect resolves");
    assert_eq!(p.supply.stone, 1, "Well pair pays 1 stone");
    assert_eq!(p.supply.wood, 0, "no Joinery owned");
    assert_eq!(p.supply.clay, 1, "Pottery pair pays 1 clay");
    assert_eq!(p.supply.reed, 0, "no Basketry owned");
    assert_eq!(p.supply.food, 3, "the effect never spends food");
}

#[test]
fn a006_zero_majors_pay_nothing() {
    // data/bga-card-tests/A006.json "A006-zero": owned [].
    let set = set_with_a006();
    let mut p = player_with(&[]);
    p.supply.food = 3;
    let result = apply_on_play_effects(&set, &mut p, "A006");
    assert_eq!(result, Ok(()), "the effect resolves even with no gains");
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.supply.clay, 0);
    assert_eq!(p.supply.reed, 0);
    assert_eq!(p.supply.food, 3, "the effect never spends food");
}

#[test]
fn a006_dispatcher_route_matches_projection() {
    // Same card as A006-normal, through the play dispatcher.
    let set = set_with_a006();
    let player = player_with(&[Improvement::Well, Improvement::Pottery]);
    let (after, _own_hand, _left) = dispatch_a006(&set, &player);
    assert_eq!(after.supply.stone, 1, "Well pair pays via dispatch");
    assert_eq!(after.supply.clay, 1, "Pottery pair pays via dispatch");
    assert_eq!(after.supply.wood, 0, "no Joinery owned");
    assert_eq!(after.supply.reed, 0, "no Basketry owned");
}

#[test]
fn a006_joinery_pair_pays_wood() {
    let set = set_with_a006();
    let player = player_with(&[Improvement::Joinery]);
    let (after, _own_hand, _left) = dispatch_a006(&set, &player);
    assert_eq!(after.supply.wood, 1, "Joinery pair pays 1 wood");
    assert_eq!(after.supply.stone, 0, "no Well owned");
    assert_eq!(after.supply.clay, 0, "no Pottery owned");
    assert_eq!(after.supply.reed, 0, "no Basketry owned");
}

#[test]
fn a006_basketry_pair_pays_reed() {
    let set = set_with_a006();
    let player = player_with(&[Improvement::Basketry]);
    let (after, _own_hand, _left) = dispatch_a006(&set, &player);
    assert_eq!(after.supply.reed, 1, "Basketry pair pays 1 reed");
    assert_eq!(after.supply.stone, 0, "no Well owned");
    assert_eq!(after.supply.wood, 0, "no Joinery owned");
    assert_eq!(after.supply.clay, 0, "no Pottery owned");
}

#[test]
fn a006_nonmatching_improvements_grant_nothing() {
    // Fireplaces/hearths/ovens are major improvements but outside the four
    // printed pairs, so they must grant nothing.
    let set = set_with_a006();
    let player = player_with(&[
        Improvement::Fireplace2,
        Improvement::Fireplace3,
        Improvement::Hearth4,
        Improvement::Hearth5,
        Improvement::ClayOven,
        Improvement::StoneOven,
    ]);
    let (after, _own_hand, _left) = dispatch_a006(&set, &player);
    assert_eq!(after.supply.stone, 0);
    assert_eq!(after.supply.wood, 0);
    assert_eq!(after.supply.clay, 0);
    assert_eq!(after.supply.reed, 0);
}

#[test]
fn a006_free_with_no_prerequisite_and_zero_points() {
    let set = set_with_a006();
    let card = set.definition("A006").expect("A006 definition");
    let mut p = Player::new(0, 0);
    let mut hand = vec!["A006".to_owned()];
    assert!(can_play(&set, card, &p, 1, 0), "no prerequisite needed");
    let result = play_card(
        &set,
        &mut hand,
        &mut p,
        "A006",
        CardKind::MinorImprovement,
        1,
        0,
    );
    assert_eq!(result, Ok(()), "A006 plays without paying food");
    assert!(hand.is_empty(), "A006 leaves the owner's hand");
    assert_eq!(p.supply.food, 0, "A006 is free");
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.card_points, 0, "A006 carries no printed points");
}

#[test]
fn a006_spec_json_matches_implementation() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("data").join("bga-card-specs").join("A006.json");
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let spec: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(spec["card_id"], "A006");
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["bga"]["eligibility"]["2"], "yes");
    assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
    assert_eq!(spec["bga"]["eligibility"]["4"], "yes");

    let expected_pairs = [
        ("well", "stone"),
        ("joinery", "wood"),
        ("pottery", "clay"),
        ("basketmakers_workshop", "reed"),
    ];
    assert_eq!(
        spec["effects"][0]["steps"][0]["params"]["kind"],
        "gain_matching_improvement"
    );
    let pairs = spec["effects"][0]["steps"][0]["params"]["pairs"]
        .as_array()
        .expect("A006 spec must carry gain_matching_improvement pairs");
    assert_eq!(pairs.len(), expected_pairs.len(), "pair count parity");
    for (pair, (improvement, good)) in pairs.iter().zip(expected_pairs) {
        assert_eq!(
            pair["improvement"], improvement,
            "pair list must match the Rust implementation"
        );
        assert_eq!(
            pair["good"], good,
            "pair list must match the Rust implementation"
        );
    }

    let card = set_with_a006().definition("A006").unwrap().clone();
    assert_eq!(card.cost, vec![], "cost parity: free");
    assert_eq!(card.points, 0, "points parity: 0");
    assert_eq!(
        card.effects.len(),
        1,
        "A006 carries the pair-gain effect only"
    );
    let impl_pairs = match &card.effects[0] {
        CardEffect::OnPlayGainPerMatchingImprovement { pairs } => pairs,
        _ => panic!("A006 must carry OnPlayGainPerMatchingImprovement"),
    };
    let impl_pairs: Vec<(String, String)> = impl_pairs
        .iter()
        .map(|(improvement, good)| (format!("{improvement:?}"), format!("{good:?}")))
        .collect();
    let expected_impl = vec![
        ("Well".to_owned(), "Stone".to_owned()),
        ("Joinery".to_owned(), "Wood".to_owned()),
        ("Pottery".to_owned(), "Clay".to_owned()),
        ("Basketry".to_owned(), "Reed".to_owned()),
    ];
    assert_eq!(
        impl_pairs, expected_impl,
        "Rust pair order must mirror the spec"
    );
    assert_eq!(
        card.post_play,
        PostPlayDestination::LeftNeighborHand,
        "played A006 passes to the left neighbour's hand"
    );
    assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");
    assert_eq!(spec["effects"][0]["trigger"], "on_play");
    let effect = &spec["effects"][0];
    assert_eq!(effect["optional"], false, "printed effect is mandatory");
}

#[test]
fn a006_passes_to_left_neighbor_hand_after_play() {
    // Canonical move: dispatch_play's post-play block moves the played card
    // from the played area into hands[(player + 1) % n] (Issue #266).
    let set = set_with_a006();
    let player = player_with(&[]);
    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![player, Player::new(1, 0)];
    players[0].played_cards.push("A006".to_owned());
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        &set,
        0,
        "A006",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        &std::collections::BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("A006 play must dispatch cleanly");
    assert!(
        cards.hands[1].contains(&"A006".to_owned()),
        "A006 arrives in the hand"
    );
    assert!(
        !cards.hands[0].contains(&"A006".to_owned()),
        "A006 leaves the owner's hand"
    );
    assert!(
        !players[0].played_cards.contains(&"A006".to_owned()),
        "never placed in front"
    );
    validate_card_partition(&set, &cards, &players).expect("card zones stay partitioned");
    assert_eq!(players[0].card_points, 0, "points stay 0 in the hand");
}

#[test]
fn a006_zero_majors_still_playable_and_pass_left() {
    // A006-zero: 「いずれかがあれば」 conditions the gain, not the play —
    // with no owned pairs the card still resolves (no gains) and passes left.
    let set = set_with_a006();
    let player = player_with(&[]);
    let (after, _own_hand, left) = dispatch_a006(&set, &player);
    assert_eq!(after.supply.stone, 0);
    assert_eq!(after.supply.wood, 0);
    assert_eq!(after.supply.clay, 0);
    assert_eq!(after.supply.reed, 0);
    assert_eq!(left, vec!["A006".to_owned()], "passes left with no gains");
}

#[test]
fn a006_effect_is_mandatory_no_decline() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("data").join("bga-card-specs").join("A006.json");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("してもよい"), "printed effect is mandatory");
}
