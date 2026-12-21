//! Tests for C136 牧場長 (Ranch Provost): the on-play unstarted-rounds wood
//! table and the all-seats single-pasture capacity end bonus.
//!
//! C136 is a free occupation with 0 printed points, playable at 3+ players
//! only (Consul Dirigens number range, eligible_2 = no). On play, the printed
//! table ("if there are still 3/6/9 complete rounds left to play, you
//! immediately get 2/3/4 wood") is the shared C135/D135 bureaucrat vocabulary
//! `OnPlayUnstartedRoundsWoodAndFence` with thresholds 3/6/9 -> 2/3/4 wood:
//! the count is `unstarted_rounds_remaining` = 14 - current round, only the
//! highest met tier applies (non-cumulative), and 0-2 unstarted rounds grant
//! nothing (docs/rule-decisions.md C136/D135, Official Rules p.11, BGA
//! #111957). At final scoring, every player — holder or not — whose best
//! single fenced pasture has the highest livestock capacity gains 3 bonus
//! points through `AllPlayerEndGameBonus(MostPastureCapacity(3))`; the metric
//! is the capacity of ONE fenced pasture (`Player::pasture_capacity`, stables
//! included), never the sum over pastures, and a table without any fenced
//! pasture has no "pasture of highest capacity", so nobody scores.
//!
//! Covers registry reachability, vocabulary shape, prerequisite gating, the
//! dispatcher route (`card_events::dispatch_play`) for every printed tier plus
//! between-tier and off-table rounds, and the four BGA test contracts
//! (`data/bga-card-tests/C136.json`): C136-normal / C136-early-play /
//! C136-late-play / C136-scoring-highest-capacity.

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
            "unstarted-rounds count below the lowest tier must not grant {candidate:?}"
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

    // Shared unstarted-rounds table: the highest met 3/6/9 tier -> 2/3/4 wood,
    // no free fence spaces.
    #[allow(clippy::type_complexity)]
    let tables: Vec<(Vec<(u8, u32)>, Good, u8)> = card
        .effects
        .iter()
        .filter_map(|effect| match effect {
            CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good,
                thresholds,
                fence_spaces,
            } => {
                assert_eq!(
                    effect.public_tag(),
                    "on_play_unstarted_rounds_wood_and_fence"
                );
                Some((thresholds.clone(), *good, *fence_spaces))
            }
            _ => None,
        })
        .collect();
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].0, vec![(3, 2), (6, 3), (9, 4)]);
    assert_eq!(tables[0].1, Good::Wood);
    assert_eq!(tables[0].2, 0);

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

/// C136-normal (`data/bga-card-tests/C136.json`): the lowest tier grants
/// 2 wood at 3 unstarted rounds (round 11 -> 14 - 11 = 3).
#[test]
fn c136_normal_unstarted_rounds_3_gains_2_wood() {
    let set = c136_set();
    let mut p = player();
    dispatch_c136(&set, &mut p, 11);
    assert_only_wood(&p, 2);
}

#[test]
fn c136_dispatcher_unstarted_rounds_6_gains_3_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 8 -> unstarted_rounds = 14 - 8 = 6
    dispatch_c136(&set, &mut p, 8);
    assert_only_wood(&p, 3);
}

/// C136-early-play: the 9-rounds tier grants 4 wood (round 5 -> 14 - 5 = 9
/// unstarted rounds).
#[test]
fn c136_early_play_unstarted_rounds_9_gains_4_wood() {
    let set = c136_set();
    let mut p = player();
    dispatch_c136(&set, &mut p, 5);
    assert_only_wood(&p, 4);
}

/// Threshold semantics: a count above the top tier takes the highest tier
/// only, so 13 unstarted rounds (round 1) grant 4 wood — not 2 + 3 + 4.
#[test]
fn c136_threshold_takes_the_highest_tier_only() {
    let set = c136_set();
    let mut p = player();
    // Round 1 -> unstarted_rounds = 14 - 1 = 13 (>= 9 -> highest tier)
    dispatch_c136(&set, &mut p, 1);
    assert_only_wood(&p, 4);
}

/// Between-tier counts take the highest met tier: 4 unstarted rounds
/// (round 10) still grant the 3-tier's 2 wood.
#[test]
fn c136_between_tiers_unstarted_rounds_4_gains_2_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 10 -> unstarted_rounds = 14 - 10 = 4 (>= 3, < 6 -> 2 wood)
    dispatch_c136(&set, &mut p, 10);
    assert_only_wood(&p, 2);
}

/// C136-late-play: 2 unstarted rounds are below the printed 3-round threshold,
/// so no wood is granted.
#[test]
fn c136_late_play_unstarted_rounds_2_gains_no_wood() {
    let set = c136_set();
    let mut p = player();
    // Round 12 -> unstarted_rounds = 14 - 12 = 2 (below the lowest tier)
    dispatch_c136(&set, &mut p, 12);
    assert_no_goods(&p);
}

#[test]
fn c136_not_triggered_unstarted_rounds_0_gains_nothing() {
    let set = c136_set();
    let mut p = player();
    // Round 14 -> unstarted_rounds = 14 - 14 = 0 (no tier met)
    dispatch_c136(&set, &mut p, 14);
    assert_no_goods(&p);
}

/// C136-scoring-highest-capacity: players 2 and 3 tie for the highest
/// single-pasture capacity (10), so each gets 3 bonus points while players 1
/// (the C136 holder, capacity 8) and 4 (5) get none. Non-holders can score:
/// the comparison spans all seats.
#[test]
fn c136_scoring_highest_capacity_ties_share_three_points() {
    let set = c136_set();
    // Single-pasture capacities: 2 cells = 4, ..., 5 cells = 10.
    let mut players = vec![
        player_with_pasture(0, 0, 4, 0), // capacity 8, holds C136
        player_with_pasture(1, 0, 5, 0), // capacity 10
        player_with_pasture(2, 0, 5, 0), // capacity 10 (tie)
        player_with_pasture(3, 0, 2, 0), // capacity 4
    ];
    players[0].played_cards.push("C136".to_owned());
    let standings = standings_with_cards(&players, &set);
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 3, 3, 0]);
}

/// The card must be in play for its printed rule to exist: with pastures on
/// the table but no C136 played anywhere, nobody scores.
#[test]
fn c136_scoring_requires_the_card_to_be_in_play() {
    let set = c136_set();
    let players = vec![
        player_with_pasture(0, 0, 5, 0), // capacity 10, no C136 anywhere
        player_with_pasture(1, 0, 2, 0), // capacity 4
    ];
    let standings = standings_with_cards(&players, &set);
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![0, 0]);
}

/// The capacity leader scores even without holding the card, as long as C136
/// is in play somewhere; a holder that is not the leader gets nothing.
#[test]
fn c136_scoring_non_holder_leader_scores() {
    let set = c136_set();
    let mut players = vec![
        player_with_pasture(0, 0, 5, 0), // capacity 10, no C136
        player_with_pasture(1, 0, 2, 0), // capacity 4, holds C136
    ];
    players[1].played_cards.push("C136".to_owned());
    let standings = standings_with_cards(&players, &set);
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![3, 0]);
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
    let standings = standings_with_cards(&[split, single], &set);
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
    let standings = standings_with_cards(&[stabled, plain], &set);
    let bonuses: Vec<i32> = standings
        .scores
        .iter()
        .map(|score| *score.categories.get("card_bonus").unwrap_or(&0))
        .collect();
    assert_eq!(bonuses, vec![3, 0]);
}

/// With no pasture anywhere, nobody "has a pasture of highest capacity", so
/// holders score nothing (printed text requires a pasture to exist).
#[test]
fn c136_scoring_without_pastures_grants_nothing() {
    let set = c136_set();
    let mut players: Vec<Player> = (0..3).map(|index| Player::new(index, 0)).collect();
    for p in &mut players {
        p.played_cards.push("C136".to_owned());
    }
    let standings = standings_with_cards(&players, &set);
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

    assert_eq!(end_game_bonus(&set, &holder), 0);

    let standings = standings_with_cards(&[holder, other], &set);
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
