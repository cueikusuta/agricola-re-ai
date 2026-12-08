//! A-deck cards verified in one batch: A030 パン焼き天板 (Baking Sheet),
//! A031 担保 (Debt Security) and A033 新しい土地 (Big Country).
//!
//! Each card is checked against its printed text and
//! `data/bga-card-specs/{A030,A031,A033}.json`.
//!
//! * A030 — prerequisite 「小麦畑がない」 (no grain fields at all). Each time the
//!   owner performs a real Bake Bread action they MAY exchange exactly 1 grain
//!   for 2 food and 1 bonus point. Declining pays and grants nothing.
//! * A031 — cost 2 food, no prerequisite. At end-game scoring the owner gains
//!   points equal to the smaller of their major-improvement count and their
//!   unused farmyard-space count.
//! * A033 — prerequisite `farmyard_all_used`. On play, gain 1 bonus point and
//!   2 food for each complete round still to play (`15 - round`).
//!
//! Everything is driven through the production dispatch / resolution / scoring
//! paths, so the assertions cover what actually mutates the state rather than
//! the shape of the definition.

use agricola_re_ai::card_events::{dispatch_after_harvest_bake, dispatch_play};
use agricola_re_ai::cards::{
    can_play, end_game_bonus, verified_band_a_cards, CardEffect, CardKind, CardRequirement,
    CardSet, ScoreBonusRule,
};
use agricola_re_ai::model::{Config, Crop, Game, Good, Improvement, Player, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::build_default_registry;
use agricola_re_ai::score::{score, score_with_cards};
use serde_json::json;

/// A player whose farmyard is completely full, so A033's `farmyard_all_used`
/// prerequisite holds. The cells hold plain plowed fields with no crop, which
/// keeps them clear of A030's "no grain fields" rule.
fn full_farmyard_player() -> Player {
    let mut player = Player::new(0, 0);
    for cell in &mut player.farm {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    player
}

/// The two cards under test, plus fillers so a game can be built from the set.
fn target_set() -> CardSet {
    let mut definitions = verified_band_a_cards();
    definitions.retain(|card| card.id == "A030" || card.id == "A033");
    CardSet { definitions }
}

fn dispatch_bake(
    set: &CardSet,
    round: u8,
    grain: u32,
    pause_permitted: bool,
) -> (
    Transition,
    Option<agricola_re_ai::pending::PendingDecision>,
    Vec<Player>,
) {
    let mut cards = Default::default();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A030".to_owned());
    players[0].supply.set(Good::Grain, grain);
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    let transition = dispatch_after_harvest_bake(
        set,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &std::collections::BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        pause_permitted,
    )
    .expect("dispatch_after_harvest_bake must succeed");
    (transition, pending, players)
}

// ---------------------------------------------------------------------------
// Definition / registration shape
// ---------------------------------------------------------------------------

#[test]
fn a030_and_a033_are_registered_with_the_printed_shape() {
    let registry = build_default_registry().expect("default registry builds");
    for id in ["A030", "A033"] {
        let card_id = registry
            .card_id(id)
            .unwrap_or_else(|| panic!("{id} must be registered"));
        let card = registry
            .get(card_id)
            .expect("registered card is retrievable");
        assert_eq!(card.external_id, id);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![], "{id} is printed with no cost");
        assert_eq!(card.points, 0, "{id} is printed with 0 points");
    }
}

#[test]
fn a030_carries_the_wheat_field_prerequisite_and_the_exchange() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let card = set.definition("A030").expect("A030 definition");
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::CropFieldsLess {
                crop: Crop::Grain,
                number: 1,
            },
        })
    ));
    assert!(matches!(
        card.effects.get(1),
        Some(CardEffect::AfterBakeBreadOptionalExchange {
            grain_paid: 1,
            food_gained: 2,
            points_gained: 1,
        })
    ));
}

#[test]
fn a033_carries_the_full_farmyard_prerequisite_and_the_scaling_gain() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let card = set.definition("A033").expect("A033 definition");
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::Prerequisite {
            rule: CardRequirement::FarmyardAllUsed,
        })
    ));
    assert!(matches!(
        card.effects.get(1),
        Some(CardEffect::OnPlayGainPerRemainingRound {
            points_per_round: 1,
            food_per_round: 2,
        })
    ));
}

// ---------------------------------------------------------------------------
// A030 — prerequisite (spec A030-not-triggered / wiki 「小麦畑がない」)
// ---------------------------------------------------------------------------

#[test]
fn a030_needs_no_grain_fields() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let card = set.definition("A030").expect("A030 definition");
    let mut player = Player::new(0, 0);
    assert!(can_play(&set, card, &player, 0), "no fields is playable");

    // A plowed but unsown field is not a grain field.
    player.farm[0].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(can_play(&set, card, &player, 0));

    // A growing grain field is exactly what the printed text forbids.
    player.farm[0].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    assert!(
        !can_play(&set, card, &player, 0),
        "a grain field must block A030"
    );

    // A C006 stone field counts as sown, so it blocks the card too.
    player.farm[0].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    player.farm[0].field_stones = 1;
    assert!(
        !can_play(&set, card, &player, 0),
        "a stone field counts as sown"
    );
}

// ---------------------------------------------------------------------------
// A030 — the bake exchange itself
// ---------------------------------------------------------------------------

/// A030-normal: holding 1 grain, the bake pauses on the owner's yes/no and
/// nothing is granted until it resolves.
#[test]
fn a030_bake_offers_the_exchange_and_grants_only_on_accept() {
    let set = target_set();
    let (transition, pending, players) = dispatch_bake(&set, 4, 1, true);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "the owner's bake must pause for the optional exchange"
    );
    let decision = pending.expect("expected a pending decision");
    let PendingKind::Custom {
        source_card,
        payload,
    } = &decision.kind
    else {
        panic!("expected Custom pending, got {decision:?}");
    };
    assert_eq!(source_card, "A030");
    assert_eq!(
        payload.get("confirmed").and_then(|v| v.as_bool()),
        Some(false),
        "the decision starts unconfirmed"
    );
    let ctx = decision
        .context
        .as_object()
        .expect("pending context must be an object");
    assert_eq!(
        ctx.get("type").and_then(|v| v.as_str()),
        Some("after_bake_bread_optional_exchange")
    );
    assert_eq!(ctx.get("grain_paid").and_then(|v| v.as_u64()), Some(1));
    assert_eq!(ctx.get("food_gained").and_then(|v| v.as_u64()), Some(2));
    assert_eq!(ctx.get("points_gained").and_then(|v| v.as_i64()), Some(1));
    // Nothing is exchanged before the decision resolves.
    assert_eq!(players[0].supply.get(Good::Grain), 1);
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].bonus_points, 0);
}

/// A030-normal: accepting pays exactly 1 grain for 2 food + 1 bonus point.
#[test]
fn a030_accepting_pays_one_grain_for_two_food_and_a_point() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 3,
        additional_action_space_enabled: false,
    });
    game.public.players[0].supply.set(Good::Grain, 1);
    // `Game::new` seeds the starting food, so assert on the delta.
    let food_before = game.public.players[0].supply.get(Good::Food);
    let other_food_before = game.public.players[1].supply.get(Good::Food);
    let hash = game.state_hash();
    game.pending = Some(agricola_re_ai::pending::PendingDecision::new(
        0,
        0,
        PendingKind::Custom {
            source_card: "A030".to_owned(),
            payload: json!({ "confirmed": false }),
        },
        hash,
        json!({
            "card": "A030",
            "type": "after_bake_bread_optional_exchange",
            "grain_paid": 1,
            "food_gained": 2,
            "points_gained": 1,
            "owner": 0,
        }),
    ));
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": true }),
    })
    .expect("accepting the exchange must resolve");

    assert!(!game.has_pending(), "the decision is cleared");
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 0);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        food_before + 2,
        "exactly the printed 2 food is gained"
    );
    assert_eq!(
        game.public.players[0].bonus_points, 1,
        "the point lands in bonus_points, never card_points"
    );
    assert_eq!(
        game.public.players[0].card_points, 0,
        "card_points must stay equal to the printed-point sum"
    );
    assert_eq!(
        game.public.players[1].supply.get(Good::Food),
        other_food_before,
        "the exchange never touches another player's food"
    );
}

/// A030: declining settles nothing at all — no partial exchange.
#[test]
fn a030_declining_keeps_the_grain_and_grants_nothing() {
    let mut game = Game::new(Config {
        players: 2,
        seed: 4,
        additional_action_space_enabled: false,
    });
    game.public.players[0].supply.set(Good::Grain, 1);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let hash = game.state_hash();
    game.pending = Some(agricola_re_ai::pending::PendingDecision::new(
        0,
        0,
        PendingKind::Custom {
            source_card: "A030".to_owned(),
            payload: json!({ "confirmed": false }),
        },
        hash,
        json!({
            "card": "A030",
            "type": "after_bake_bread_optional_exchange",
            "grain_paid": 1,
            "food_gained": 2,
            "points_gained": 1,
            "owner": 0,
        }),
    ));
    game.resolve_pending(PendingResolution::Custom {
        payload: json!({ "confirmed": false }),
    })
    .expect("declining must resolve");

    assert!(!game.has_pending());
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        food_before,
        "declining pays and grants nothing"
    );
    assert_eq!(game.public.players[0].bonus_points, 0);
}

/// A030-not-triggered: with no grain there is nothing to trade, so no decision
/// is raised and the bake simply succeeds.
#[test]
fn a030_without_grain_raises_no_decision() {
    let set = target_set();
    let (transition, pending, players) = dispatch_bake(&set, 4, 0, true);
    assert_eq!(transition, Transition::Completed);
    assert!(pending.is_none(), "no grain must not create a decision");
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].bonus_points, 0);
}

/// A030 fires on EVERY Bake Bread action, not only in the round after a
/// harvest: the printed text is 「パンを焼くアクションをするたびに」. Round 6 does
/// not follow a harvest, so this pins that the A063-style adjacency gate is
/// not applied to A030.
#[test]
fn a030_fires_on_any_bake_action_not_only_after_a_harvest() {
    let set = target_set();
    let (transition, pending, players) = dispatch_bake(&set, 6, 1, true);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "a non-harvest-adjacent bake must still offer the exchange"
    );
    assert!(pending.is_some(), "the exchange decision is raised");
    assert_eq!(
        players[0].supply.get(Good::Grain),
        1,
        "nothing is paid before the decision resolves"
    );
    assert_eq!(players[0].bonus_points, 0);
}

/// A030: when the dispatch cannot carry a decision (the one-shot `apply`
/// chain), the optional exchange is declined rather than half-applied.
#[test]
fn a030_declines_when_the_dispatch_cannot_pause() {
    let set = target_set();
    let (transition, pending, players) = dispatch_bake(&set, 4, 1, false);
    assert_eq!(transition, Transition::Completed);
    assert!(pending.is_none(), "no decision can be carried here");
    assert_eq!(players[0].supply.get(Good::Grain), 1);
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].bonus_points, 0);
}

/// The A063 harvest-adjacent bake bonus keeps its own round gate: a bake in a
/// round that does not follow a harvest still grants nothing there.
#[test]
fn a063_bake_bonus_stays_harvest_adjacent() {
    let mut definitions = verified_band_a_cards();
    definitions.extend(agricola_re_ai::cards::verified_extra_simple_cards());
    let set = CardSet { definitions };
    let mut cards = Default::default();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A063".to_owned());
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        // Round 6 does not follow a harvest (rounds 4/7/9/11/13/14 are
        // harvest rounds, so only rounds 5/8/10/12/14/15 follow one), so the
        // A063 bonus must stay dormant.
        6,
        &std::collections::BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("bake dispatch");
    assert_eq!(
        players[0].supply.get(Good::Food),
        0,
        "A063 must not pay in a round that does not follow a harvest"
    );
}

// ---------------------------------------------------------------------------
// A033 — prerequisite and scaling gain
// ---------------------------------------------------------------------------

#[test]
fn a033_needs_a_completely_full_farmyard() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let card = set.definition("A033").expect("A033 definition");
    let mut player = Player::new(0, 0);
    assert!(
        !can_play(&set, card, &player, 0),
        "a fresh farmyard is not full"
    );

    // Fill every cell but one. `Player::new` already puts rooms on cells 0
    // and 5, so cell 1 is the one space still free here.
    for cell in &mut player.farm[2..] {
        cell.tile = Tile::Pasture { id: 0 };
    }
    assert!(
        !can_play(&set, card, &player, 0),
        "one free cell is not full"
    );

    // A stable alone also counts as "used".
    player.farm[1].stable = true;
    assert!(
        can_play(&set, card, &player, 0),
        "a stable uses the last free cell"
    );
}

/// A033-normal: 1 point and 2 food per remaining round, driven through the
/// real on-play dispatcher. At round 10 the remaining count is 15 - 10 = 5,
/// i.e. 5 bonus points and 10 food.
#[test]
fn a033_grants_one_point_and_two_food_per_remaining_round() {
    let set = target_set();
    let card = set.definition("A033").expect("A033 definition");
    let cases = [(10u8, 5, 10), (13, 2, 4), (1, 14, 28)];
    for (round, expected_points, expected_food) in cases {
        let mut cards = Default::default();
        let mut players = vec![full_farmyard_player(), Player::new(1, 0)];
        players[0].played_cards.push("A033".to_owned());
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set,
            0,
            "A033",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            round,
            &std::collections::BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap_or_else(|error| panic!("A033 at round {round}: {error}"));
        assert!(pending.is_none(), "A033 never raises a decision");
        assert_eq!(
            players[0].bonus_points, expected_points,
            "bonus points at round {round}"
        );
        assert_eq!(
            players[0].supply.get(Good::Food),
            expected_food,
            "food at round {round}"
        );
        assert_eq!(
            players[0].card_points, 0,
            "card_points must stay equal to the printed-point sum"
        );
        assert_eq!(players[1].bonus_points, 0, "only the owner gains");
        assert_eq!(players[1].supply.get(Good::Food), 0);
    }
    // The definition itself carries the printed per-round rates.
    assert!(matches!(
        card.effects.get(1),
        Some(CardEffect::OnPlayGainPerRemainingRound {
            points_per_round: 1,
            food_per_round: 2,
        })
    ));
}

/// A033-boundary: in the final round the remaining count is 0, so the card
/// grants nothing at all (spec A033-boundary).
#[test]
fn a033_grants_nothing_in_the_final_round() {
    let set = target_set();
    let mut cards = Default::default();
    let mut players = vec![full_farmyard_player(), Player::new(1, 0)];
    players[0].played_cards.push("A033".to_owned());
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        &set,
        0,
        "A033",
        0,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        15,
        &std::collections::BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .expect("dispatch_play A033 at round 15");
    assert_eq!(players[0].bonus_points, 0);
    assert_eq!(players[0].supply.get(Good::Food), 0);
}

// ---------------------------------------------------------------------------
// A031 — end-game bonus: min(major improvements, unused farmyard spaces)
// ---------------------------------------------------------------------------

/// A player whose farmyard leaves exactly `free` spaces empty and stable-free.
fn player_with_free_spaces(free: usize) -> Player {
    let mut player = Player::new(0, 0);
    for cell in &mut player.farm {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    for cell in player.farm.iter_mut().take(free) {
        cell.tile = Tile::Empty;
    }
    player
}

#[test]
fn a031_is_printed_with_its_cost_and_shape() {
    let registry = build_default_registry().expect("default registry builds");
    let card_id = registry.card_id("A031").expect("A031 must be registered");
    let card = registry
        .get(card_id)
        .expect("registered card is retrievable");
    assert_eq!(card.external_id, "A031");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Food, 2)]);
    assert_eq!(card.points, 0);
    assert!(matches!(
        card.effects.first(),
        Some(CardEffect::EndGameBonus {
            rule: ScoreBonusRule::MajorImprovementsOrUnusedSpacesLeast,
        })
    ));
}

/// The smaller operand wins, in both directions, and the bonus is uncapped.
#[test]
fn a031_scores_the_smaller_of_majors_and_unused_spaces() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let card = set.definition("A031").expect("A031 definition");

    // 2 major improvements against 4 unused spaces -> 2.
    let mut player = player_with_free_spaces(4);
    player.played_cards.push(card.id.clone());
    player.improvements = vec![Improvement::Fireplace2, Improvement::Well];
    assert_eq!(end_game_bonus(&set, &player), 2);

    // 5 major improvements against 1 unused space -> 1.
    let mut player = player_with_free_spaces(1);
    player.played_cards.push(card.id.clone());
    player.improvements = vec![
        Improvement::Fireplace2,
        Improvement::Fireplace3,
        Improvement::Hearth4,
        Improvement::Well,
        Improvement::Joinery,
    ];
    assert_eq!(end_game_bonus(&set, &player), 1);

    // No major improvement -> 0 even with a wide-open farmyard.
    let mut player = player_with_free_spaces(10);
    player.played_cards.push(card.id.clone());
    assert_eq!(end_game_bonus(&set, &player), 0);

    // A completely used farmyard -> 0 even with many majors: there is no
    // "unused space" left to score against.
    let mut player = player_with_free_spaces(0);
    player.played_cards.push(card.id.clone());
    player.improvements = vec![Improvement::Fireplace2, Improvement::Well];
    assert_eq!(end_game_bonus(&set, &player), 0);
}

/// A stable on an otherwise empty space uses that space, so it does not count
/// as free — the complement of `farmyard_all_used`.
#[test]
fn a031_a_stable_occupies_a_previously_free_space() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let mut player = player_with_free_spaces(3);
    player.played_cards.push("A031".to_owned());
    player.improvements = vec![Improvement::Fireplace2, Improvement::Well];
    assert_eq!(end_game_bonus(&set, &player), 2);

    // Stable two of the three free spaces; only 1 unused space remains.
    player.farm[0].stable = true;
    player.farm[1].stable = true;
    assert_eq!(end_game_bonus(&set, &player), 1);
}

/// The bonus reaches the real score sheet through `score_with_cards`, and never
/// leaks into the printed-point counter.
#[test]
fn a031_bonus_lands_on_the_end_score_only() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };
    let mut player = player_with_free_spaces(3);
    player.improvements = vec![Improvement::Fireplace2, Improvement::Well];
    player.played_cards.push("A031".to_owned());
    assert_eq!(player.card_points, 0, "A031 is printed with 0 points");

    let plain = score(&player);
    let scored = score_with_cards(&player, &set);
    assert_eq!(
        scored.total - plain.total,
        2,
        "the card adds exactly the min(...) bonus"
    );
}
