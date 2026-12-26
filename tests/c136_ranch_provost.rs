//! Tests for C136 牧場長 (Ranch Provost): the on-play unstarted-rounds wood
//! table and the all-seats single-pasture capacity end bonus.
//!
//! C136 is a free occupation with 0 printed points, playable at 3+ players
//! only (Consul Dirigens number range, eligible_2 = no). On play, the printed
//! wood table is the shared `OnPlayUnstartedRoundsWoodAndFence` bureaucrat
//! vocabulary with the tiers 3/6/9+ -> 2/3/4 wood over complete unstarted
//! rounds (`14 - round`, non-cumulative single tier; 0-2 unstarted rounds
//! grant nothing) and zero free fence spaces, matching the identically worded
//! sibling D135/D136. At final scoring, as long as C136 is in play, every
//! player tied for the highest single-pasture livestock capacity (the
//! capacity of ONE fenced pasture, not the sum over pastures and not the
//! animals standing in them) gains 3 bonus points, holder or not; that rule
//! compares the whole player table, so it is resolved by the all-player
//! vocabulary `AllPlayerEndGameBonus(AllPlayerScoreBonusRule::MostPastureCapacity(3))`
//! and wired into `score::standings_with_cards`.
//!
//! Covers registry reachability, vocabulary shape, prerequisite gating, the
//! dispatcher route (`card_events::dispatch_play`) for every printed tier plus
//! between-tier and off-table counts, and the six BGA test contracts
//! (`data/bga-card-tests/C136.json`): C136-normal / C136-early-play /
//! C136-late-play / C136-scoring-highest-capacity /
//! C136-scoring-non-holder-leader / C136-scoring-no-card-in-play.

use agricola_re_ai::card_events::dispatch_play;
use agricola_re_ai::cards::{
    end_game_bonus, verified_band_c_cards, AllPlayerScoreBonusRule, CardDefinition, CardEffect,
    CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::model::{Animal, Good, Player};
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

fn c136_card() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C136")
        .expect("C136 must be defined in verified_band_c_cards")
}

fn c136_set() -> CardSet {
    CardSet {
        definitions: vec![
            c136_card(),
            occ_def("occ1"),
            occ_def("occ2"),
            occ_def("occ3"),
        ],
    }
}

fn player() -> Player {
    Player::new(0, 0)
}

/// Build a player whose single pasture covers `cells` cells with `stables`
/// stables marked on its first cells.
fn player_with_pasture(index: usize, pasture_id: u8, cells: usize, stables: u32) -> Player {
    let mut p = Player::new(index, 0);
    let pasture = agricola_re_ai::model::Pasture {
        id: pasture_id,
        cells: (0..cells).collect(),
        animal: Some(Animal::Sheep),
        quantity: 0,
    };
    for cell in pasture.cells.iter().take(stables as usize) {
        p.farm[*cell].stable = true;
    }
    p.pastures.push(pasture);
    p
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

fn assert_no_goods(player: &Player) {
    for candidate in ALL_GOODS {
        assert_eq!(
            player.supply.get(candidate),
            0,
            "non-matching remaining rounds must not grant {candidate:?}"
        );
    }
}

fn dispatch_c136(set: &CardSet, player: &mut Player, round: u8) {
    let card = set.definition("C136").expect("C136 missing from test set");
    for (good, amount) in &card.cost {
        player
            .supply
            .pay(*good, *amount)
            .unwrap_or_else(|error| panic!("pay C136 cost: {error}"));
    }

    let mut cards = agricola_re_ai::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["C136".to_owned()], vec![], vec![]],
        ..Default::default()
    };
    let mut players = vec![player.clone(), Player::new(1, 0), Player::new(2, 0)];
    // Caller-side zone move: dispatch_play runs after the new card has entered
    // the player's played area, matching the production play path.
    players[0].played_cards.push("C136".to_owned());
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        0,
        "C136",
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
    .unwrap_or_else(|error| panic!("dispatch_play C136: {error}"));
    assert!(pending.is_none(), "C136 must not create a pending decision");
    *player = players[0].clone();
}

#[test]
fn c136_reachable_via_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("C136").expect("C136 must have a CardId");
    let card = registry.get(card_id).expect("C136 must be retrievable");
    assert_eq!(card.external_id, "C136");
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
fn c136_band_definition_matches_printed_table() {
    let card = c136_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);

    // 3+ players only (Consul Dirigens number range for C136).
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3)
        })
    ));

    // On-play unstarted-rounds tier table: 3/6/9+ -> 2/3/4 wood, single
    // tier, no free fence spaces.
    let tiers: Vec<(u8, Good, u32)> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good,
                thresholds,
                fence_spaces,
                build_fences_action,
            } => {
                assert_eq!(
                    effect.public_tag(),
                    "on_play_unstarted_rounds_wood_and_fence"
                );
                assert_eq!(*fence_spaces, 0, "C136 prints no free fence spaces");
                assert!(
                    !*build_fences_action,
                    "C136 prints no normal-cost Build Fences action"
                );
                Some(
                    thresholds
                        .iter()
                        .map(|(min_unstarted, amount)| (*min_unstarted, *good, *amount))
                        .collect::<Vec<_>>(),
                )
            }
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(
        tiers,
        vec![(3, Good::Wood, 2), (6, Good::Wood, 3), (9, Good::Wood, 4)]
    );

    // End-scoring rule: all-seats highest single-pasture capacity comparison.
    let bonus_rules: Vec<AllPlayerScoreBonusRule> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::AllPlayerEndGameBonus { rule } => Some(*rule),
            _ => None,
        })
        .collect();
    assert_eq!(bonus_rules.len(), 1);
    assert!(matches!(
        bonus_rules[0],
        AllPlayerScoreBonusRule::MostPastureCapacity(3)
    ));
}

/// C136-normal (`data/bga-card-tests/C136.json`): with 3 complete unstarted
/// rounds (round 11: 14 - 11 = 3) the 3-tier grants 2 wood.
#[test]
fn c136_normal_remaining_rounds_3_gains_2_wood() {
    let set = c136_set();
    let mut p = player();
    dispatch_c136(&set, &mut p, 11);
    assert_only_wood(&p, 2);
}

#[test]
fn c136_dispatcher_remaining_rounds_6_gains_3_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 8 -> unstarted_rounds = 14 - 8 = 6
    dispatch_c136(&set, &mut p, 8);
    assert_only_wood(&p, 3);
}

/// C136-early-play: with 9 complete unstarted rounds (round 5: 14 - 5 = 9)
/// the 9-tier grants 4 wood.
#[test]
fn c136_early_play_remaining_rounds_9_gains_4_wood() {
    let set = c136_set();
    let mut p = player();
    dispatch_c136(&set, &mut p, 5);
    assert_only_wood(&p, 4);
}

/// C136-late-play: 2 complete unstarted rounds are below every printed tier,
/// so no wood is granted.
#[test]
fn c136_late_play_remaining_rounds_2_gains_no_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 12 -> unstarted_rounds = 14 - 12 = 2 (below all tiers)
    dispatch_c136(&set, &mut p, 12);
    assert_no_goods(&p);
}

/// Between tiers: 5 unstarted rounds only satisfy the 3-tier, so the single
/// lower tier grants 2 wood (non-cumulative; the 6-tier needs 6+).
#[test]
fn c136_between_tiers_unstarted_rounds_5_grants_lower_tier() {
    let set = c136_set();
    let mut p = player();
    // Round 9 -> unstarted_rounds = 14 - 9 = 5 (>= 3, < 6)
    dispatch_c136(&set, &mut p, 9);
    assert_only_wood(&p, 2);
}

/// The table is threshold-based like the sibling D135/D136: playing C136 in
/// round 1 (13 unstarted rounds) still only fires the highest 9-tier
/// (4 wood), never more.
#[test]
fn c136_top_tier_unstarted_rounds_13_grants_4_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 1 -> unstarted_rounds = 14 - 1 = 13 (>= 9)
    dispatch_c136(&set, &mut p, 1);
    assert_only_wood(&p, 4);
}

/// C136-scoring-highest-capacity: players 2 and 3 tie for the highest
/// single-pasture capacity (10), so each gets 3 bonus points while players 1
/// and 4 (8 and 5) get none. Only player 2 holds C136: the co-winning
/// non-holder still scores.
#[test]
fn c136_scoring_highest_capacity_ties_share_three_points() {
    let set = c136_set();
    // Single-pasture capacities: 2 cells = 4, ..., 5 cells = 10.
    let mut players = vec![
        player_with_pasture(0, 0, 4, 0), // capacity 8
        player_with_pasture(1, 0, 5, 0), // capacity 10, holds C136
        player_with_pasture(2, 0, 5, 0), // capacity 10 (tie, no C136)
        player_with_pasture(3, 0, 2, 0), // capacity 4
    ];
    players[1].played_cards.push("C136".to_owned());
    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&players, 0), &set).unwrap();
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 3, 3, 0]);
}

/// C136-scoring-non-holder-leader: the award is not restricted to card
/// holders. The capacity leader without the card scores 3 while the holder
/// (not the leader) scores nothing.
#[test]
fn c136_scoring_awards_non_holder_leaders() {
    let set = c136_set();
    let mut players = vec![
        player_with_pasture(0, 0, 5, 0), // capacity 10, no C136
        player_with_pasture(1, 0, 2, 0), // capacity 4, holds C136
    ];
    players[1].played_cards.push("C136".to_owned());
    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&players, 0), &set).unwrap();
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![3, 0]);
}

/// C136-scoring-no-card-in-play: without C136 the occupation's end-game bonus
/// does not exist, so even the capacity leader scores nothing.
#[test]
fn c136_scoring_without_card_in_play_nobody_scores() {
    let set = c136_set();
    let players = vec![
        player_with_pasture(0, 0, 5, 0), // capacity 10, no C136
        player_with_pasture(1, 0, 2, 0), // capacity 4, no C136
    ];
    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&players, 0), &set).unwrap();
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 0]);
}

/// The capacity of ONE fenced pasture is compared, not the sum over the
/// player's pastures: two pastures of capacity 4 each (sum 8) lose against a
/// single pasture of capacity 6.
#[test]
fn c136_scoring_counts_one_pasture_not_the_sum() {
    let set = c136_set();
    let mut split = Player::new(0, 0);
    split.pastures.push(agricola_re_ai::model::Pasture {
        id: 0,
        cells: vec![0, 1],
        animal: Some(Animal::Sheep),
        quantity: 0,
    });
    split.pastures.push(agricola_re_ai::model::Pasture {
        id: 1,
        cells: vec![2, 3],
        animal: Some(Animal::Sheep),
        quantity: 0,
    });
    split.played_cards.push("C136".to_owned());
    // C136 is in play once (unique occupation), so only `split` holds it.
    let single = player_with_pasture(1, 0, 3, 0); // capacity 6
    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&[split, single], 0), &set).unwrap();
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 3]);
}

/// Stables double a pasture's capacity: 3 cells with one stable (12) beat
/// 5 cells without stables (10).
#[test]
fn c136_scoring_stables_multiply_the_capacity() {
    let set = c136_set();
    let mut stabled = player_with_pasture(0, 0, 3, 1); // 2*3*2 = 12
    stabled.played_cards.push("C136".to_owned());
    // Only `stabled` holds C136 (unique occupation, evaluated once).
    let plain = player_with_pasture(1, 0, 5, 0); // capacity 10
    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&[stabled, plain], 0), &set).unwrap();
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![3, 0]);
}

/// With no pasture anywhere, nobody is "the player with the most capacity in
/// one fenced pasture" (印刷本文の「持つ」), so holders score nothing.
#[test]
fn c136_scoring_without_pastures_grants_nothing() {
    let set = c136_set();
    let mut players: Vec<Player> = (0..3).map(|index| Player::new(index, 0)).collect();
    for p in &mut players {
        p.played_cards.push("C136".to_owned());
    }
    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&players, 0), &set).unwrap();
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 0, 0]);
}

/// The single-player projection cannot compare tables, so it returns 0 for
/// the all-player rule; the whole-table comparison in `standings_with_cards`
/// is what awards the 3 points (documents the split, not a scoring bug).
/// C136 is a unique occupation, so only the holder's copy is in play and the
/// shared all-player rule is evaluated exactly once.
#[test]
fn c136_per_player_projection_returns_zero_for_cross_player_rule() {
    let set = c136_set();
    let mut holder = player_with_pasture(0, 0, 5, 0); // capacity 10
    holder.played_cards.push("C136".to_owned());
    let other = player_with_pasture(1, 0, 2, 0); // capacity 4, holds nothing

    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&holder, 0)), 0);

    let standings = standings_with_cards(&agricola_re_ai::score::ScoringInput::with_uniform_hand_len(&[holder, other], 0), &set).unwrap();
    assert_eq!(
        *standings.scores[0]
            .categories
            .get("card_bonus")
            .unwrap_or(&0),
        3
    );
    assert_eq!(
        *standings.scores[1]
            .categories
            .get("card_bonus")
            .unwrap_or(&0),
        0
    );
}
