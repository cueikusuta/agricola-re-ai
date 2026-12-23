//! A142 紐編み (Cordmaker) / A147 家畜追い (Animal Dealer) / A160 リュート奏者
//! (Lutenist): activation-condition parity between the printed card text and
//! the implementation (Issue #2345 — 1/2 split of the old #2258 audit, PR
//! #812 rebuild part 4; judged at base 29c65c810 plus this change).
//!
//! Printed texts are the ledger `card_text` column
//! (data/bga-card-base-ledger.csv, Consul Dirigens rules source):
//! - A142: いずれかのプレイヤー（あなたも含む）が累積スペース「葦原」から葦2以上を取る
//!   たびに、あなたは小麦1を得る。または、食料2を払って野菜1を購入する。このどちらかを
//!   選べる。
//! - A147: 累積スペース「羊市場」「猪市場」「牛市場」のいずれかを使うたびに、食料1を
//!   支払えば同じ種類の家畜がもう1頭手に入る。
//! - A160: ほかのプレイヤーが累積スペース「小劇場」を使うたびに、食料1と木材1を得る。
//!   その後すぐに食料2で野菜1（だけ）を購入できる。
//!
//! Parity decisions pinned by these cases:
//! - A142 fires for ANY player including the owner. The engine's Reed Bank
//!   action removes the whole pile (`engine.rs` accumulation take-all), so
//!   "pile before >= 2" is exactly "2+ reed taken". The printed choice is
//!   resolved with the deterministic dispatch policy: buy the vegetable when
//!   2 food is affordable, otherwise take the free grain.
//! - A147 fires only for the OWNER's own use of one of the three animal
//!   markets (the printed subject has no ほかのプレイヤー clause, unlike A160),
//!   as an optional 1-food purchase of one more animal of that market's
//!   species; the payment only happens when the decision is resolved.
//! - A160 fires only when ANOTHER player uses 小劇場 = Space::TravelingPlayers
//!   (docs/bga-card-effect-vocabulary.md:511): grants 1 food + 1 wood, then
//!   buys 1 vegetable for 2 food when affordable (the A142 policy precedent).
//!   The interrupt was defined but never dispatched before this HEAD; the
//!   engine-level case pins the new wiring end to end.

use agricola_re_ai::card_events::dispatch_after_worker_with_board_context;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_basic_card_set, CardEffect, CardKind,
    CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, Player, Space};
use agricola_re_ai::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;
use agricola_re_ai::pending::{PendingKind, Transition};
use agricola_re_ai::{Config, Game};
use std::collections::{BTreeMap, BTreeSet};

fn target_card_set() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards()
            .into_iter()
            .filter(|card| matches!(card.id.as_str(), "A142" | "A147" | "A160"))
            .collect(),
    }
}

/// Run one post-worker dispatch for `actor`'s placement at `space` in a
/// two-seat game where `owner` has played `card_id` and owns `owner_food`.
/// Returns the players after the dispatch plus the paused decision, if the
/// dispatch produced one.
fn dispatch_for(
    card_id: &str,
    owner: usize,
    actor: usize,
    space: Space,
    reed_before: Option<u32>,
    owner_food: u32,
) -> (Vec<Player>, Option<PendingKind>) {
    let set = target_card_set();
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[owner].played_cards.push(card_id.to_string());
    players[owner].supply.set(Good::Food, owner_food);

    let previous_accumulations =
        reed_before.map(|count| BTreeMap::from([(Space::ReedBank, count)]));
    let mut cards = agricola_re_ai::cards::CardState::default();
    let mut improvement_market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut event_budget = 64u32;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let used_by_player = vec![BTreeSet::new(), BTreeSet::new()];
    let player_count = players.len();

    let transition = dispatch_after_worker_with_board_context(
        &set,
        actor,
        space,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        1,
        0,
        &used_spaces,
        &used_by_player,
        player_count,
        false,
        &mut accumulations,
        &animal_accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
        &mut well_food_schedule,
        None,
        previous_accumulations.as_ref(),
        None,
        0,
        Vec::new(),
    )
    .expect("the dispatch must stay legal");

    let paused = match transition {
        Transition::Paused(decision) => Some(decision.kind),
        Transition::Completed => None,
    };
    (players, paused)
}

#[test]
fn a142_a147_a160_definitions_carry_the_printed_trigger_effects() {
    let set = target_card_set();
    let effect_of = |id: &str| {
        set.definition(id)
            .unwrap_or_else(|| panic!("{id} definition"))
            .effects
            .clone()
    };
    assert_eq!(
        effect_of("A142"),
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A142CordMaker,
        }]
    );
    assert_eq!(
        effect_of("A147"),
        vec![CardEffect::AfterAnimalMarketOptionalBuySameAnimal { food_cost: 1 }]
    );
    assert_eq!(
        effect_of("A160"),
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::A160LutePlayer,
        }]
    );
    for id in ["A142", "A147", "A160"] {
        let card = set.definition(id).unwrap();
        assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
    }
}

// ---------------------------------------------------------------------------
// A142: いずれかのプレイヤー（あなたも含む）が「葦原」から葦2以上を取るたび
// ---------------------------------------------------------------------------

#[test]
fn a142_fires_when_another_player_takes_at_least_two_reed() {
    let (players, pending) = dispatch_for("A142", 0, 1, Space::ReedBank, Some(2), 0);
    assert!(pending.is_none());
    assert_eq!(players[0].supply.get(Good::Grain), 1);
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].supply.get(Good::Vegetable), 0);
}

#[test]
fn a142_fires_when_the_owner_takes_the_reed_themselves() {
    // あなたも含む: the owner's own Reed Bank take triggers the card too.
    let (players, pending) = dispatch_for("A142", 0, 0, Space::ReedBank, Some(2), 0);
    assert!(pending.is_none());
    assert_eq!(players[0].supply.get(Good::Grain), 1);
}

#[test]
fn a142_buys_the_vegetable_when_two_food_is_affordable() {
    let (players, pending) = dispatch_for("A142", 0, 1, Space::ReedBank, Some(3), 2);
    assert!(pending.is_none());
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].supply.get(Good::Vegetable), 1);
    assert_eq!(players[0].supply.get(Good::Grain), 0);
}

#[test]
fn a142_stays_silent_below_two_reed_or_outside_the_reed_bank() {
    for (space, reed_before) in [
        (Space::ReedBank, Some(1)),
        (Space::Forest, Some(3)),
        (Space::ReedBank, None),
    ] {
        let (players, pending) = dispatch_for("A142", 0, 1, space, reed_before, 1);
        assert!(pending.is_none(), "{space:?} must not pause");
        assert_eq!(players[0].supply.get(Good::Grain), 0, "{space:?}");
        assert_eq!(players[0].supply.get(Good::Vegetable), 0, "{space:?}");
        assert_eq!(players[0].supply.get(Good::Food), 1, "{space:?}");
    }
}

/// Build a real game where seat 0 holds `card_id` in its occupation hand
/// (seven cards per seat per kind, the hand shape the engine validates).
/// The interrupt occupations stay out of the deal pools
/// (`has_unwired_gameplay_effect` keeps the whole OtherPlayerInterruptCard
/// family out of `CardPool`), so — like the in-crate A147 case — the target
/// definition replaces one occupation in an otherwise standard set instead of
/// being forced into the pool.
fn game_with_target_occupation(card_id: &str, seed: u64) -> Game {
    let (players, mut set) = if card_id == "A160" {
        (4usize, card_set_for_game(4, true))
    } else {
        (
            2usize,
            verified_basic_card_set(2).expect("built-in two-player pool"),
        )
    };
    let target = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == card_id)
        .unwrap_or_else(|| panic!("{card_id} definition"));
    let replace_idx = set
        .definitions
        .iter()
        .position(|card| card.kind == CardKind::Occupation && card.id != card_id)
        .expect("an occupation to replace with the target card");
    set.definitions[replace_idx] = target;
    let mut hands = vec![Vec::new(); players];
    for (kind, forced) in [
        (CardKind::Occupation, Some(card_id.to_string())),
        (CardKind::MinorImprovement, None),
    ] {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|card| card.id.clone())
            .collect();
        if let Some(id) = forced {
            let i = ids
                .iter()
                .position(|c| c == &id)
                .unwrap_or_else(|| panic!("{card_id} must be in the {players}p set"));
            ids.swap(i, 0);
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend_from_slice(&ids[7 * seat..7 * (seat + 1)]);
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .expect("game with the target occupation in seat 0's hand")
}

#[test]
fn a142_engine_owner_gains_when_another_player_takes_a_pile_of_two() {
    let mut game = game_with_target_occupation("A142", 142);
    let apply = |game: &mut Game, space: Space, detail: Detail| {
        game.apply(Action { space, detail })
            .unwrap_or_else(|error| panic!("R{}: {error}", game.public.round));
    };
    apply(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A142".into(),
        },
    );
    assert_eq!(game.public.active_player, 1);
    // The whole pile stands at the Reed Bank before seat 1 places there; the
    // engine's take-all rule makes "pile >= 2" equal "2+ reed taken".
    game.public.accumulations.insert(Space::ReedBank, 2);
    game.public.players[0].supply.set(Good::Food, 0);
    apply(&mut game, Space::ReedBank, Detail::None);
    assert_eq!(game.public.players[0].supply.get(Good::Grain), 1);
    assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
    assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 0);
}

// ---------------------------------------------------------------------------
// A147: 「羊市場」「猪市場」「牛市場」のいずれかを使うたび（所有者自身の使用）
// ---------------------------------------------------------------------------

#[test]
fn a147_offers_one_more_same_animal_after_each_of_the_three_markets() {
    for (space, animal) in [
        (Space::SheepMarket, "sheep"),
        (Space::PigMarket, "boar"),
        (Space::CattleMarket, "cattle"),
    ] {
        let (players, paused) = dispatch_for("A147", 0, 0, space, None, 2);
        let Some(PendingKind::Custom {
            source_card,
            payload,
        }) = paused
        else {
            panic!("{space:?} must pause with the optional purchase");
        };
        assert_eq!(source_card, "A147");
        assert_eq!(payload["type"], "optional_buy_animal");
        assert_eq!(payload["mode"], "same");
        assert_eq!(payload["animal"], animal);
        assert_eq!(payload["food_cost"], 1);
        // 食料1を支払えば: the payment happens only when the decision is
        // resolved, so the dispatch itself must not move the supply.
        assert_eq!(players[0].supply.get(Good::Food), 2);
    }
}

#[test]
fn a147_never_fires_for_another_players_market_use() {
    // The printed subject is the card owner; A160's ほかのプレイヤー clause is
    // deliberately absent, so another seat's market use grants nothing.
    for space in [Space::SheepMarket, Space::PigMarket, Space::CattleMarket] {
        let (players, paused) = dispatch_for("A147", 0, 1, space, None, 2);
        assert!(paused.is_none(), "{space:?} must not pause");
        assert_eq!(players[0].supply.get(Good::Food), 2);
    }
}

#[test]
fn a147_needs_the_one_food_payment_and_ignores_other_spaces() {
    let (players, paused) = dispatch_for("A147", 0, 0, Space::SheepMarket, None, 0);
    assert!(paused.is_none(), "no food means no offer");
    assert_eq!(players[0].supply.get(Good::Food), 0);

    let (players, paused) = dispatch_for("A147", 0, 0, Space::Forest, None, 2);
    assert!(paused.is_none(), "non-market space must not pause");
    assert_eq!(players[0].supply.get(Good::Food), 2);
}

// ---------------------------------------------------------------------------
// A160: ほかのプレイヤーが「小劇場」を使うたび（Space::TravelingPlayers）
// ---------------------------------------------------------------------------

#[test]
fn a160_grants_food_and_wood_when_another_player_uses_the_space() {
    let (players, pending) = dispatch_for("A160", 0, 1, Space::TravelingPlayers, None, 0);
    assert!(pending.is_none(), "the forced gain must not pause");
    assert_eq!(players[0].supply.get(Good::Food), 1);
    assert_eq!(players[0].supply.get(Good::Wood), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 0);
}

#[test]
fn a160_buys_the_vegetable_when_two_food_is_affordable_after_the_gain() {
    // その後すぐに食料2で野菜1（だけ）を購入できる: with 2 food before the
    // forced gain the owner ends at 3 food, pays 2, and holds exactly 1 more
    // vegetable.
    let (players, pending) = dispatch_for("A160", 0, 1, Space::TravelingPlayers, None, 2);
    assert!(pending.is_none());
    assert_eq!(players[0].supply.get(Good::Food), 1);
    assert_eq!(players[0].supply.get(Good::Wood), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 1);
}

#[test]
fn a160_ignores_the_owners_own_use_and_other_spaces() {
    let (players, pending) = dispatch_for("A160", 0, 0, Space::TravelingPlayers, None, 2);
    assert!(pending.is_none());
    assert_eq!(players[0].supply.get(Good::Food), 2);
    assert_eq!(players[0].supply.get(Good::Wood), 0);

    let (players, pending) = dispatch_for("A160", 0, 1, Space::Fishing, None, 0);
    assert!(pending.is_none());
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].supply.get(Good::Wood), 0);
}

#[test]
fn a160_engine_owner_gains_for_another_seat_and_stays_silent_for_the_owner() {
    let mut game = game_with_target_occupation("A160", 160);
    let apply = |game: &mut Game, space: Space, detail: Detail| {
        game.apply(Action { space, detail })
            .unwrap_or_else(|error| panic!("R{}: {error}", game.public.round));
    };
    apply(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A160".into(),
        },
    );
    game.public.players[0].supply.set(Good::Food, 0);
    let food_before = game.public.players[0].supply.get(Good::Food);
    let wood_before = game.public.players[0].supply.get(Good::Wood);
    // Round 1, seat 1 uses 小劇場: the owner gains 1 food + 1 wood and cannot
    // afford the vegetable.
    assert_eq!(game.public.active_player, 1);
    apply(&mut game, Space::TravelingPlayers, Detail::None);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        food_before + 1
    );
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        wood_before + 1
    );
    assert_eq!(game.public.players[0].supply.get(Good::Vegetable), 0);
    // Fill the rest of round 1 (four seats x two family members, so six more
    // placements, each on a distinct single-occupancy space) without touching
    // 小劇場 again.
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
    ] {
        apply(&mut game, space, Detail::None);
    }
    // Round 2, seat 0's own 小劇場 use must NOT fire the card again. The
    // actor still takes the space's own accumulated food pile, so only the
    // wood (granted solely by A160) pins the silence.
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    let pile = game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);
    let food_after_trigger = game.public.players[0].supply.get(Good::Food);
    apply(&mut game, Space::TravelingPlayers, Detail::None);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        food_after_trigger + pile
    );
    assert_eq!(
        game.public.players[0].supply.get(Good::Wood),
        wood_before + 1
    );
}
