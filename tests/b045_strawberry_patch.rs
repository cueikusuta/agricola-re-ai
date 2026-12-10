//! B045 Strawberry Patch: vegetable-field prerequisite and next-three-round food.
//!
//! The card text is recorded in the base ledger and reduced in
//! `data/bga-card-specs/B045.json`. These tests exercise the B045 definition,
//! the play-time prerequisite/cost path, and the production card dispatchers.

use agricola_re_ai::card_events::{dispatch_play, dispatch_start_round};
use agricola_re_ai::card_pool::{Eligibility, ReviewStatus};
use agricola_re_ai::cards::{
    self, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::model::{Crop, Good, Improvement, Player, RoundCard, RoundSpacePayload, Tile};
use agricola_re_ai::pending::PendingDecision;
use agricola_re_ai::registry::{build_default_registry, CardPool};
use std::collections::{BTreeMap, BTreeSet};

fn b045_set() -> CardSet {
    let card = cards::verified_band_b_cards()
        .into_iter()
        .find(|card| card.id == "B045")
        .expect("B045 is in the B-deck definitions");
    CardSet {
        definitions: vec![card],
    }
}

fn player_with_vegetable_fields(count: usize) -> Player {
    let mut player = Player::new(0, 0);
    let mut planted = 0;
    for cell in &mut player.farm {
        if planted == count {
            break;
        }
        if cell.tile == Tile::Empty {
            cell.tile = Tile::Field {
                crop: Some(Crop::Vegetable),
                remaining: 1,
            };
            planted += 1;
        }
    }
    assert_eq!(planted, count, "test fixture needs enough empty farm cells");
    player
}

fn play_b045_dispatch(player: &Player, round: u8) -> Result<Player, String> {
    let set = b045_set();
    let mut players = vec![player.clone(), Player::new(1, 0)];
    players[0].played_cards.push("B045".to_owned());
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();

    dispatch_play(
        &set,
        0,
        "B045",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &used,
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )?;
    Ok(players[0].clone())
}

fn collect_b045_at_round(player: &Player, round: u8) -> Player {
    let set = b045_set();
    let mut players = vec![player.clone(), Player::new(1, 0)];
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    let revealed = vec![RoundCard::MajorImprovement];

    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        round,
        &used,
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &revealed,
    )
    .expect("round-start dispatch must collect B045's delivery");
    players[0].clone()
}

fn scheduled_b045_rounds(player: &Player) -> Vec<u8> {
    player
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == "B045"))
        .map(|(round, _)| *round)
        .collect()
}

fn scheduled_b045_food(player: &Player, round: u8) -> Option<u32> {
    player
        .round_space_deliveries
        .get(&round)?
        .iter()
        .find(|entry| entry.card_id == "B045")
        .and_then(|entry| match entry.payload {
            RoundSpacePayload::Good {
                good: Good::Food,
                amount,
            } => Some(amount),
            _ => None,
        })
}

#[test]
fn b045_definition_and_player_count_eligibility_match_the_contract() {
    let set = b045_set();
    let card = set.definition("B045").expect("B045 definition");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 2);
    assert_eq!(card.use_limit, None);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.effects.len(), 3);
    assert_eq!(
        card.effects[0],
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumFieldsWithCrop {
                crop: Crop::Vegetable,
                number: 2,
            },
        }
    );
    match &card.effects[1] {
        CardEffect::OnPlayPlaceOnRoundSpaces {
            targets,
            payloads,
            action,
            from_supply,
        } => {
            assert_eq!(targets, &RoundSpaceTargets::Offsets(vec![1, 2, 3]));
            assert_eq!(
                payloads,
                &vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }]
            );
            assert!(action.is_none());
            assert!(!*from_supply);
        }
        other => panic!("B045 must place food on round spaces, got {other:?}"),
    }
    assert_eq!(card.effects[2], CardEffect::StartRoundCollectOwnRoundSpace);

    // B045 is eligible at 2/3/4 players, but remains unverified: experimental
    // pools may use the implementation while official pools stay fail-closed.
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("B045").expect("B045 registry id");
    let review = registry.review(card_id).expect("B045 review metadata");
    assert_eq!(review.review_status, ReviewStatus::Unverified);
    assert_eq!(review.eligible_at_2, Eligibility::Yes);
    assert_eq!(review.eligible_at_3, Eligibility::Yes);
    assert_eq!(review.eligible_at_4, Eligibility::Yes);
    for players in 2..=4 {
        assert!(CardPool::new(&registry, players, true).contains(card_id));
        assert!(!CardPool::new(&registry, players, false).contains(card_id));
    }
}

#[test]
fn b045_legal_play_pays_wood_and_requires_two_vegetable_fields() {
    let set = b045_set();
    let card = set.definition("B045").expect("B045 definition");
    let mut player = player_with_vegetable_fields(2);
    player.supply.wood = 1;
    assert!(cards::can_play(&set, card, &player, 3, 0));

    let mut hand = vec!["B045".to_owned()];
    cards::play(
        &set,
        &mut hand,
        &mut player,
        "B045",
        CardKind::MinorImprovement,
        3,
        0,
    )
    .expect("two vegetable fields and one wood allow B045");
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.card_points, 2);
    assert!(player.played_cards.iter().any(|id| id == "B045"));

    // A grain field and a stone-marked empty field are not vegetable fields.
    // This also keeps B045's play check consistent with its dispatch-time
    // prerequisite without changing the older, shared MinimumCropFields cards.
    let mut short = player_with_vegetable_fields(1);
    short.supply.wood = 1;
    let grain_field = short
        .farm
        .iter_mut()
        .find(|cell| cell.tile == Tile::Empty)
        .expect("one empty cell for the grain-field fixture");
    grain_field.tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    let stone_field = short
        .farm
        .iter_mut()
        .find(|cell| cell.tile == Tile::Empty)
        .expect("one empty cell for the stone-field fixture");
    stone_field.tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    stone_field.field_stones = 1;
    assert!(!cards::can_play(&set, card, &short, 3, 0));
    assert!(
        play_b045_dispatch(&short, 3).is_err(),
        "dispatch must reject a failed vegetable-field prerequisite"
    );

    let mut no_wood = player_with_vegetable_fields(2);
    assert!(!cards::can_play(&set, card, &no_wood, 3, 0));
    let mut hand = vec!["B045".to_owned()];
    let no_wood_play = cards::play(
        &set,
        &mut hand,
        &mut no_wood,
        "B045",
        CardKind::MinorImprovement,
        3,
        0,
    );
    assert!(no_wood_play.is_err());
}

#[test]
fn b045_places_and_collects_one_food_at_each_of_the_next_three_round_starts() {
    let mut player = player_with_vegetable_fields(2);
    let played = play_b045_dispatch(&player, 3).expect("B045 play dispatch");
    assert_eq!(scheduled_b045_rounds(&played), vec![4, 5, 6]);
    for round in 4..=6 {
        assert_eq!(scheduled_b045_food(&played, round), Some(1));
    }
    assert_eq!(played.supply.food, 0, "play itself grants no food");

    player = collect_b045_at_round(&played, 4);
    assert_eq!(player.supply.food, 1);
    assert_eq!(scheduled_b045_rounds(&player), vec![5, 6]);
    player = collect_b045_at_round(&player, 5);
    assert_eq!(player.supply.food, 2);
    player = collect_b045_at_round(&player, 6);
    assert_eq!(player.supply.food, 3);
    assert!(scheduled_b045_rounds(&player).is_empty());
    assert_eq!(collect_b045_at_round(&player, 7).supply.food, 3);
}

#[test]
fn b045_late_play_keeps_only_round_spaces_that_exist() {
    let player = player_with_vegetable_fields(2);
    let played = play_b045_dispatch(&player, 13).expect("B045 late play dispatch");
    assert_eq!(scheduled_b045_rounds(&played), vec![14]);
    assert_eq!(scheduled_b045_food(&played, 14), Some(1));
    let collected = collect_b045_at_round(&played, 14);
    assert_eq!(collected.supply.food, 1);
    assert!(scheduled_b045_rounds(&collected).is_empty());
}
