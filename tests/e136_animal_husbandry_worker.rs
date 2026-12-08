//! Tests for E136 畜産労働者 (Animal Husbandry Worker): on-play unstarted-rounds
//! wood + free 「柵の建設」 action, and the all-player 「most pastures」 end-game
//! bonus.
//!
//! E136 costs nothing and prints 0 VP. On play, 「開始前のラウンドが3/6/9あるなら、
//! すぐにそれぞれ木2/3/4と『柵の建設』のアクションを得る」 (BGA wiki
//! agricola.cloudfree.jp ?p=2617): the highest tier whose `min_unstarted_rounds`
//! is at or below the unstarted count (14 - round) fires — non-cumulative, like
//! the sibling E135/A135 table — granting wood 2/3/4 AND one free pasture fence
//! (the B002 小牧場 mechanism). At end scoring, 「牧場が一番多いプレイヤーは全員
//! ボーナス2点」: every player tied for the most pastures gets 2 points, so the
//! bonus can also land on opponents.
//!
//! Covers registry reachability, vocabulary shape, the dispatcher route
//! (`card_events::dispatch_play`) for the wood/fence halves, and the
//! all-player scoring path (`cards::all_player_end_game_bonuses` /
//! `score::standings_with_cards`).

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    all_player_end_game_bonuses, verified_band_e_cards, verified_basic_card_set,
    AllPlayerScoreBonusRule, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Good, Pasture, Player};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::score::standings_with_cards;
use std::collections::{BTreeMap, BTreeSet};

const ALL_GOODS: [Good; 7] = [
    Good::Wood,
    Good::Clay,
    Good::Reed,
    Good::Stone,
    Good::Food,
    Good::Grain,
    Good::Vegetable,
];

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

fn e136_card() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E136")
        .expect("E136 must be defined in verified_band_e_cards")
}

fn e136_set() -> CardSet {
    CardSet {
        definitions: vec![e136_card(), occ_def("occ1")],
    }
}

fn assert_only_wood(player: &Player, amount: u32) {
    for candidate in ALL_GOODS {
        let expected = if candidate == Good::Wood { amount } else { 0 };
        assert_eq!(
            player.supply.get(candidate),
            expected,
            "expected only wood x{amount}, wrong amount for {candidate:?}"
        );
    }
}

fn dispatch_e136(set: &CardSet, player: &mut Player, round: u8) {
    let mut cards = agricola_re_ai::cards::CardState {
        hands: vec![vec!["E136".to_owned()], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0)];
    // Caller-side zone move: dispatch_play runs after the new card has entered
    // the player's played area, matching the production play path.
    players[0].played_cards.push("E136".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "E136",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .unwrap_or_else(|error| panic!("dispatch_play E136: {error}"));
    assert!(pending.is_none(), "E136 must not create a pending decision");
    *player = players[0].clone();
}

/// Player holding exactly `count` pastures (capacity 2 each, no animals).
fn player_with_pastures(count: usize) -> Player {
    let mut player = Player::new(0, 0);
    for idx in 0..count {
        let cells = vec![2 * idx, 2 * idx + 1];
        for &cell in &cells {
            player.farm[cell].tile = agricola_re_ai::model::Tile::Pasture { id: idx as u8 };
        }
        player.pastures.push(Pasture {
            id: idx as u8,
            cells,
            animal: None,
            quantity: 0,
        });
    }
    player
}

#[test]
fn e136_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("E136").expect("E136 must have a CardId");
    let card = registry.get(card_id).expect("E136 must be retrievable");
    assert_eq!(card.external_id, "E136");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::OnPlayUnstartedRoundsWoodAndFence { .. })));
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::AllPlayerEndGameBonus { .. })));
}

#[test]
fn e136_band_definition_matches_printed_effects() {
    let card = e136_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);

    let mut rows: Vec<(u8, u32)> = Vec::new();
    let mut fence_spaces = None;
    for effect in &card.effects {
        if let CardEffect::OnPlayUnstartedRoundsWoodAndFence {
            good,
            thresholds,
            fence_spaces: spaces,
        } = effect
        {
            assert_eq!(*good, Good::Wood, "the wood table grants wood");
            assert_eq!(
                effect.public_tag(),
                "on_play_unstarted_rounds_wood_and_fence"
            );
            fence_spaces = Some(*spaces);
            rows = thresholds.clone();
        }
    }
    assert_eq!(rows, vec![(3, 2), (6, 3), (9, 4)]);
    assert_eq!(fence_spaces, Some(1));

    let bonuses: Vec<AllPlayerScoreBonusRule> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::AllPlayerEndGameBonus { rule } => Some(*rule),
            _ => None,
        })
        .collect();
    assert_eq!(bonuses.len(), 1);
    assert!(matches!(
        bonuses[0],
        AllPlayerScoreBonusRule::MostPastures(2)
    ));
}

#[test]
fn e136_absent_from_the_two_player_preset() {
    let preset = verified_basic_card_set(2).unwrap();
    assert!(
        preset.definition("E136").is_none(),
        "band E cards stay out of the A/B two-player preset"
    );
}

#[test]
fn e136_dispatcher_round5_unstarted9_grants_4_wood_and_one_free_pasture() {
    let set = e136_set();
    let mut player = Player::new(0, 0);
    // unstarted rounds = 14 - 5 = 9 -> highest tier (9,4)
    dispatch_e136(&set, &mut player, 5);
    assert_only_wood(&player, 4);
    assert_eq!(
        player.pastures.len(),
        1,
        "the triggered tier grants one free pasture fence"
    );
    assert!(player
        .farm
        .iter()
        .any(|cell| matches!(cell.tile, agricola_re_ai::model::Tile::Pasture { .. })));
}

#[test]
fn e136_dispatcher_round8_unstarted6_grants_3_wood_and_one_free_pasture() {
    let set = e136_set();
    let mut player = Player::new(0, 0);
    // unstarted rounds = 14 - 8 = 6 -> highest tier (6,3)
    dispatch_e136(&set, &mut player, 8);
    assert_only_wood(&player, 3);
    assert_eq!(player.pastures.len(), 1);
}

#[test]
fn e136_dispatcher_round11_unstarted3_grants_2_wood_and_one_free_pasture() {
    let set = e136_set();
    let mut player = Player::new(0, 0);
    // unstarted rounds = 14 - 11 = 3 -> highest tier (3,2)
    dispatch_e136(&set, &mut player, 11);
    assert_only_wood(&player, 2);
    assert_eq!(player.pastures.len(), 1);
}

#[test]
fn e136_dispatcher_round12_unstarted2_grants_nothing() {
    let set = e136_set();
    let mut player = Player::new(0, 0);
    // unstarted rounds = 14 - 12 = 2 -> below all thresholds
    dispatch_e136(&set, &mut player, 12);
    for candidate in ALL_GOODS {
        assert_eq!(player.supply.get(candidate), 0, "{candidate:?} must stay 0");
    }
    assert_eq!(player.pastures.len(), 0, "no fence action below all tiers");
}

#[test]
fn e136_on_play_is_non_cumulative() {
    let set = e136_set();
    let mut player = Player::new(0, 0);
    // round 1 -> unstarted 13 -> the (9,4) tier alone, NOT 2+3+4 = 9 wood
    dispatch_e136(&set, &mut player, 1);
    assert_only_wood(&player, 4);
    assert_eq!(
        player.pastures.len(),
        1,
        "non-cumulative: one fence action, not three"
    );
}

#[test]
fn e136_most_pastures_tied_players_all_score() {
    let set = e136_set();
    let mut owner = player_with_pastures(2);
    owner.played_cards.push("E136".to_owned());
    let mut tied = player_with_pastures(2);
    tied.played_cards.push("occ1".to_owned());
    let players = vec![owner, tied, player_with_pastures(1)];
    let bonuses = all_player_end_game_bonuses(&set, &players);
    assert_eq!(
        bonuses,
        vec![2, 2, 0],
        "every player tied for the most pastures (owner and opponent) gets 2"
    );
}

#[test]
fn e136_most_pastures_single_leader_scores_only_leader() {
    let set = e136_set();
    let mut owner = player_with_pastures(1);
    owner.played_cards.push("E136".to_owned());
    let players = vec![owner, player_with_pastures(3)];
    let bonuses = all_player_end_game_bonuses(&set, &players);
    assert_eq!(bonuses, vec![0, 2]);
}

#[test]
fn e136_all_zero_tie_awards_all_players() {
    let set = e136_set();
    let mut owner = Player::new(0, 0);
    owner.played_cards.push("E136".to_owned());
    let players = vec![owner, Player::new(1, 0)];
    let bonuses = all_player_end_game_bonuses(&set, &players);
    assert_eq!(bonuses, vec![2, 2], "an all-zero tie awards all players");
}

#[test]
fn e136_standings_with_cards_folds_the_shared_bonus_into_card_bonus() {
    let set = e136_set();
    let mut owner = player_with_pastures(2);
    owner.played_cards.push("E136".to_owned());
    let other = player_with_pastures(2);
    let standings = standings_with_cards(&[owner, other], &set);
    for score in &standings.scores {
        assert_eq!(
            score.categories.get("card_bonus").copied().unwrap_or(0),
            2,
            "the most-pastures tie lands in card_bonus for both players"
        );
    }
}
