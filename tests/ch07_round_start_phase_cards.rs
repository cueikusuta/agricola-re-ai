//! Tests for ch07 第2章 the round-start / preparation-phase /
//! work-phase-start trigger cards:
//!
//! - A076 わら粘土 (Cob) — work-phase-start optional exchange
//! - A096 受注生産職人 (Task Artisan) — on-play wood + preparation-phase
//!   stone-space reveal
//! - B070 新規購入 (New Purchase) — crop purchase before harvest rounds
//! - B089 馬手 (Groom) — on-play wood + stone-house round-start stable
//! - B110 路面舗装工 (Pavior) — preparation-phase-end stone stock gain
//! - B116 岸辺の林業者 (Shoreforester) — on-play wood + Reed Bank reed
//! - C103 青果商 (Green Grocer) — round-start chosen exchange
//! - E102 獲得者 (Acquirer) — round-start family-food purchase
//!
//! Every test drives the REAL engine round transition (`Game::start_round`),
//! so the new `EventKind::RoundStart` handler wiring and the new
//! `EventKind::WorkPhaseStart` dispatch site are both exercised end to end.
//!
//! Spec authorities: data/bga-card-specs/<ID>.json (review.status =
//! bga_checked for all eight; needs_resolution cards of the same trigger
//! family — C123/C157/C159/D048/E126/E168 — are deliberately NOT implemented
//! here, see docs/round-start-phase-chapter.md).

use agricola_re_ai::cards::{
    card_set_for_game, verified_round_start_phase_cards, CardDefinition, CardEffect, CardKind,
};
use agricola_re_ai::model::{Config, Game, Good, House, RoundCard, Space};
use agricola_re_ai::pending::PendingResolution;

fn chapter_cards() -> Vec<CardDefinition> {
    verified_round_start_phase_cards()
}

fn card(id: &str) -> CardDefinition {
    chapter_cards()
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id} must be a chapter card"))
}

/// A 2-player game whose registry-backed set contains the chapter cards.
fn game_2p(seed: u64) -> Game {
    Game::with_cards(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("ch07 game setup")
}

/// Put `id` into `player`'s played area, mirroring a resolved play without
/// running the whole play chain (ch06 test pattern).
fn own(game: &mut Game, player: usize, id: &str) {
    game.public.players[player]
        .played_cards
        .push(id.to_string());
}

/// Put one unique card into the played area and remove it from the card
/// partition so a save/load round trip passes the production card invariant.
fn own_exclusive(game: &mut Game, player: usize, id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|card| card != id);
    }
    game.cards.undealt.retain(|card| card != id);
    own(game, player, id);
}

/// Advance the round counter until `round` is reached, driving the real
/// `start_round` (which opens the preparation phase and dispatches the
/// round-start and work-phase-start triggers).
/// Drive one real round start and resolve the resumable round-boundary
/// offers with their deterministic headless defaults (B070 crop purchases,
/// B089 stone-house stable), keeping the pre-interactive legacy behavior.
fn start_round_resolving(game: &mut Game) {
    game.start_round().expect("start_round");
    while let Some(pending) = game.pending().cloned() {
        let offer = pending
            .context
            .get("offer")
            .cloned()
            .expect("round-boundary offer context");
        let card = offer["card_id"].as_str().unwrap_or_default();
        let resolution = match card {
            "B070" => serde_json::json!({"choice": "accept_exchange"}),
            "B089" => serde_json::json!({
                "choice": "build_stone_house_stable",
                "cell": offer["kind"]["cells"][0],
            }),
            "B081" => serde_json::json!({
                "choice": "accept_accumulation_take",
                "space": offer["kind"]["options"][0]["space"],
            }),
            _ => serde_json::json!({"choice": "decline"}),
        };
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: resolution,
        })
        .expect("resolve the round-start default");
    }
}

fn advance_to(game: &mut Game, round: u8) {
    while game.public.round < round {
        start_round_resolving(game);
    }
}

#[test]
fn definitions_match_the_checked_specs() {
    let cards = chapter_cards();
    let ids: Vec<&str> = cards.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["A076", "A096", "B070", "B089", "B110", "B116", "C103", "E102"],
        "the chapter carries exactly the eight bga_checked cards"
    );

    // Identity, cost and points from the spec JSONs.
    let a076 = card("A076");
    assert_eq!(a076.kind, CardKind::MinorImprovement);
    assert_eq!(a076.cost, vec![(Good::Food, 1)]);
    assert_eq!(a076.points, 0);
    for id in ["A096", "B089", "B110", "B116", "C103", "E102"] {
        let definition = card(id);
        assert_eq!(
            definition.kind,
            CardKind::Occupation,
            "{id} is an occupation"
        );
        assert!(definition.cost.is_empty(), "{id} has no play cost");
        assert_eq!(definition.points, 0, "{id} prints 0 points");
    }
    let b070 = card("B070");
    assert_eq!(b070.kind, CardKind::MinorImprovement);
    assert!(b070.cost.is_empty());

    // Effect shapes.
    assert!(matches!(
        &a076.effects[..],
        [CardEffect::WorkPhaseStartOptionalExchange { .. }]
    ));
    assert!(matches!(
        &card("A096").effects[..],
        [
            CardEffect::OnPlayGain { .. },
            CardEffect::StartRoundGainIfStoneSpaceRevealed { .. }
        ]
    ));
    assert!(matches!(
        &card("B070").effects[..],
        [CardEffect::StartRoundBuyCropsIfHarvestRound { .. }]
    ));
    assert!(matches!(
        &card("B089").effects[..],
        [
            CardEffect::OnPlayGain { .. },
            CardEffect::StartRoundBuildStableIfStoneHouse { .. }
        ]
    ));
    assert!(matches!(
        &card("B110").effects[..],
        [CardEffect::StartRoundGainIfStoneStock { .. }]
    ));
    assert!(matches!(
        &card("B116").effects[..],
        [
            CardEffect::OnPlayGain { .. },
            CardEffect::StartRoundGainIfReedBedReceivedReed { .. }
        ]
    ));
    assert!(matches!(
        &card("C103").effects[..],
        [CardEffect::StartRoundChooseExchange { .. }]
    ));
    assert!(matches!(
        &card("E102").effects[..],
        [CardEffect::StartRoundBuyGoodForFamilyFood { .. }]
    ));
}

/// A076 わら粘土: at the start of each work phase, while the owner holds at
/// least 1 clay, exactly 1 grain becomes 2 clay + 1 food. The exchange fires
/// once per round (not once per dispatch site, and not on the round-start
/// dispatch alone).
#[test]
fn a076_exchanges_grain_for_clay_and_food_at_work_phase_start() {
    let mut game = game_2p(42);
    own(&mut game, 0, "A076");

    // Round 2: 1 clay + 1 grain in stock -> the exchange applies exactly once.
    game.public.players[0].supply.clay = 1;
    game.public.players[0].supply.grain = 1;
    let (food_before, clay_before) = (
        game.public.players[0].supply.food,
        game.public.players[0].supply.clay,
    );
    game.start_round().expect("advance to round 2");
    let pending = game
        .pending()
        .cloned()
        .expect("A076 offers its optional work-phase-start exchange");
    game.resolve_pending_and_resume(agricola_re_ai::pending::PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": true}),
    })
    .expect("confirm A076");
    assert_eq!(pending.player, 0);
    assert_eq!(game.public.players[0].supply.grain, 0, "the grain is paid");
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before + 2,
        "2 clay gained"
    );
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "1 food gained"
    );

    // Round 3: no grain left, so nothing is exchanged even though clay stands.
    game.start_round().expect("advance to round 3");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(
        game.public.players[0].supply.clay,
        clay_before + 2,
        "nothing is exchanged without grain"
    );
    assert_eq!(game.public.players[0].supply.food, food_before + 1);

    // Round 4: another grain with clay present -> exactly one more exchange.
    game.public.players[0].supply.grain = 1;
    game.start_round().expect("advance to round 4");
    assert!(
        game.pending().is_some(),
        "A076 offers the exchange again in round 4"
    );
    game.resolve_pending_and_resume(agricola_re_ai::pending::PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": true}),
    })
    .expect("confirm A076");
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.clay, clay_before + 4);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);

    // Round 5: clay but no grain -> nothing happens either.
    game.public.players[0].supply.grain = 0;
    game.start_round().expect("advance to round 5");
    assert_eq!(game.public.players[0].supply.clay, clay_before + 4);
    assert_eq!(game.public.players[0].supply.food, food_before + 2);
    assert!(game.pending.is_none(), "A076 applies inline, no pause");
}

/// A096 受注生産職人: whenever a NEW stone accumulation space (Western or
/// Eastern Quarry round card) is revealed in a preparation phase, the owner
/// gains 1 wood. A round that reveals another card grants nothing.
#[test]
fn a096_grants_wood_when_a_stone_quarry_is_revealed() {
    let mut game = game_2p(42);
    own(&mut game, 0, "A096");

    // Arrange the round deck so round 2 reveals a stone quarry.
    game.hidden_round_deck.push(RoundCard::WesternQuarry);
    let wood_before = game.public.players[0].supply.wood;
    game.start_round().expect("advance to round 2");
    assert_eq!(
        game.public.revealed.last().copied(),
        Some(RoundCard::WesternQuarry),
        "round 2 reveals the Western Quarry"
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 1,
        "the new stone accumulation space grants 1 wood"
    );

    // A non-stone reveal grants nothing.
    game.hidden_round_deck.push(RoundCard::Fencing);
    let wood_now = game.public.players[0].supply.wood;
    game.start_round().expect("advance to round 3");
    assert_eq!(
        game.public.players[0].supply.wood, wood_now,
        "a fence round grants no wood"
    );

    // The Eastern Quarry also qualifies.
    game.hidden_round_deck.push(RoundCard::EasternQuarry);
    game.start_round().expect("advance to round 4");
    assert_eq!(game.public.players[0].supply.wood, wood_now + 1);
}

/// B070 新規購入: before each round that ends with a harvest, buy up to 1
/// grain (2 food) and 1 vegetable (4 food); non-harvest rounds grant nothing.
#[test]
fn b070_buys_crops_before_harvest_rounds_only() {
    let mut game = game_2p(42);
    own(&mut game, 0, "B070");

    // Round 2 is not a harvest round: nothing happens.
    game.public.players[0].supply.food = 6;
    start_round_resolving(&mut game);
    assert_eq!(game.public.players[0].supply.food, 6);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.vegetable, 0);

    // Drive to round 4, the first harvest round.
    advance_to(&mut game, 4);
    assert_eq!(game.public.players[0].supply.grain, 1, "2 food -> 1 grain");
    assert_eq!(
        game.public.players[0].supply.vegetable, 1,
        "4 food -> 1 vegetable"
    );
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "both offers are paid"
    );

    // Round 5 is not a harvest round.
    game.public.players[0].supply.food = 6;
    start_round_resolving(&mut game);
    assert_eq!(game.public.players[0].supply.food, 6);
    assert_eq!(game.public.players[0].supply.grain, 1);
    assert_eq!(game.public.players[0].supply.vegetable, 1);

    // Round 7 (harvest): with 6 food both offers are affordable again. The
    // card's bound is "at most 1 of each crop KIND per round", not once per
    // game, so a second grain and a second vegetable are bought and all 6
    // food is spent.
    advance_to(&mut game, 7);
    assert_eq!(
        game.public.players[0].supply.grain, 2,
        "one grain per harvest round"
    );
    assert_eq!(
        game.public.players[0].supply.vegetable, 2,
        "one vegetable per harvest round"
    );
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "both offers are paid"
    );

    // Round 8 (non-harvest) with 6 food: no purchase at all.
    game.public.players[0].supply.food = 6;
    start_round_resolving(&mut game);
    assert_eq!(
        game.public.players[0].supply.food, 6,
        "no purchase off a harvest round"
    );
    assert_eq!(game.public.players[0].supply.grain, 2);
    assert_eq!(game.public.players[0].supply.vegetable, 2);
}

/// B089 馬手: once the owner lives in a stone house, each round start builds
/// exactly 1 stable for 1 wood (when a legal site exists); a wooden house
/// grants no build.
#[test]
fn b089_builds_one_stable_per_round_in_a_stone_house() {
    let mut game = game_2p(42);
    own(&mut game, 0, "B089");

    // Wooden house: no stable build even with wood available.
    game.public.players[0].house = House::Wood;
    game.public.players[0].supply.wood = 3;
    start_round_resolving(&mut game);
    assert_eq!(game.public.players[0].occupied_stables(), 0);
    assert_eq!(game.public.players[0].supply.wood, 3);

    // Stone house with 3 wood: one stable is built for 1 wood.
    game.public.players[0].house = House::Stone;
    start_round_resolving(&mut game);
    assert_eq!(
        game.public.players[0].occupied_stables(),
        1,
        "exactly 1 stable"
    );
    assert_eq!(game.public.players[0].supply.wood, 2, "1 wood paid");

    // Next round another stable (the farm has sites), then the wood runs out.
    start_round_resolving(&mut game);
    assert_eq!(game.public.players[0].occupied_stables(), 2);
    assert_eq!(game.public.players[0].supply.wood, 1);
    start_round_resolving(&mut game);
    assert_eq!(game.public.players[0].occupied_stables(), 3);
    assert_eq!(game.public.players[0].supply.wood, 0);
    start_round_resolving(&mut game);
    assert_eq!(
        game.public.players[0].occupied_stables(),
        3,
        "no wood, no stable"
    );
}

/// B110 路面舗装工: each preparation-phase end with 1+ stone in stock gains 1
/// food; in round 14 the printed card grants 1 vegetable instead.
#[test]
fn b110_grants_food_with_stone_and_vegetable_in_round_14() {
    let mut game = game_2p(42);
    own(&mut game, 0, "B110");

    // No stone: nothing.
    game.public.players[0].supply.stone = 0;
    let food = game.public.players[0].supply.food;
    game.start_round().expect("advance to round 2");
    assert_eq!(game.public.players[0].supply.food, food);

    // With stone, every round start pays 1 food.
    game.public.players[0].supply.stone = 2;
    let food = game.public.players[0].supply.food;
    game.start_round().expect("advance to round 3");
    assert_eq!(game.public.players[0].supply.food, food + 1);

    // Round 14: 1 vegetable instead of 1 food.
    advance_to(&mut game, 13);
    let veg = game.public.players[0].supply.vegetable;
    let food = game.public.players[0].supply.food;
    game.public.players[0].supply.stone = 2;
    game.start_round().expect("advance to round 14");
    assert_eq!(
        game.public.players[0].supply.vegetable,
        veg + 1,
        "round 14 pays a vegetable"
    );
    assert_eq!(
        game.public.players[0].supply.food, food,
        "round 14 pays no food"
    );
}

/// B116 岸辺の林業者: each preparation phase in which the Reed Bank was empty
/// and received its reed gains 1 wood; a non-empty bank grants nothing.
#[test]
fn b116_grants_wood_when_the_reed_bank_was_empty() {
    let mut game = game_2p(42);
    own(&mut game, 0, "B116");

    // Stand the Reed Bank empty: this round's refill places exactly 1 reed.
    game.public.accumulations.insert(Space::ReedBank, 0);
    let wood = game.public.players[0].supply.wood;
    game.start_round().expect("advance to round 2");
    assert_eq!(
        game.public.accumulations.get(&Space::ReedBank).copied(),
        Some(1),
        "the preparation phase refilled the empty bank"
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        wood + 1,
        "1 wood gained"
    );

    // A bank that already held reeds does not pay.
    game.public.accumulations.insert(Space::ReedBank, 2);
    let wood = game.public.players[0].supply.wood;
    game.start_round().expect("advance to round 3");
    assert_eq!(
        game.public.players[0].supply.wood, wood,
        "a non-empty bank grants nothing"
    );
}

/// C103 青果商: exactly one exchange per round start, chosen by the owner from
/// the printed options (2 food <-> 1 grain) or declined.
#[test]
fn c103_exchanges_food_and_grain_in_both_directions() {
    let mut game = game_2p(42);
    own(&mut game, 0, "C103");
    let choose = |game: &mut Game, option_index: u64| {
        let pending = game.pending().cloned().expect("C103 offers its exchange");
        assert_eq!(pending.context["type"], "c103_round_start_exchange");
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "accept", "option_index": option_index}),
        })
        .expect("resolve the chosen C103 exchange");
    };

    // 2 food -> 1 grain.
    game.public.players[0].supply.food = 2;
    game.start_round().expect("advance to round 2");
    assert_eq!(game.pending().expect("C103 choice").context["type"], "c103_round_start_exchange");
    assert_eq!(
        game.public.players[0].supply.food, 2,
        "no payment happens before the owner chooses"
    );
    choose(&mut game, 0);
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.grain, 1);

    // 1 grain -> 2 food (the reverse option is next in printed order and the
    // 2-food option is no longer affordable).
    game.start_round().expect("advance to round 3");
    choose(&mut game, 1);
    assert_eq!(game.public.players[0].supply.grain, 0);
    assert_eq!(game.public.players[0].supply.food, 2);

    // Neither side affordable and no animal: no exchange is offered.
    game.public.players[0].supply.food = 0;
    game.public.players[0].supply.grain = 0;
    game.start_round().expect("advance to round 4");
    assert!(game.pending().is_none(), "no affordable option means no choice");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.grain, 0);

    // Cattle 1 -> vegetable 1 is one of the printed animal-side options.
    game.public.players[0].pet = Some(agricola_re_ai::model::Animal::Cattle);
    game.start_round().expect("advance to round 5");
    assert_eq!(
        game.pending().expect("animal option offered").context["type"],
        "c103_round_start_exchange"
    );
    choose(&mut game, 2);
    assert_eq!(game.public.players[0].pet, None);
    assert_eq!(game.public.players[0].supply.vegetable, 1);

    // Declining leaves every supply untouched.
    game.public.players[0].supply.food = 2;
    game.start_round().expect("advance to round 6");
    let pending = game.pending().cloned().expect("C103 choice");
    assert_eq!(pending.context["type"], "c103_round_start_exchange");
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"choice": "decline"}),
    })
    .expect("decline C103");
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.grain, 0);
}

/// E102 獲得者: at each round start the owner may pay food equal to the
/// family size to buy 1 good; an unaffordable payment spends nothing
/// (PR #490's E102 fix).
#[test]
fn e102_buys_one_good_for_family_food_or_nothing() {
    let mut game = game_2p(42);
    own(&mut game, 0, "E102");

    // At exactly the family cost no food is spent before the owner chooses.
    assert_eq!(game.public.players[0].family, 2);
    game.public.players[0].supply.food = 2;
    game.start_round().expect("advance to round 2");
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].supply.wood, 0);
    let mut decline = game.clone();
    decline
        .resolve_pending_and_resume(acquirer_answer(None))
        .unwrap();
    assert_eq!(decline.public.players[0].supply.food, 2);
    assert_eq!(decline.public.players[0].supply.wood, 0);
    let mut bad = game.clone();
    assert!(bad
        .resolve_pending_and_resume(acquirer_answer(Some("food")))
        .is_err());
    assert_eq!(bad.state_hash(), game.state_hash());
    game.resolve_pending_and_resume(acquirer_answer(Some("wood")))
        .unwrap();
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.wood, 1);

    // Only 1 food for 2 family members: nothing is spent, nothing is bought.
    game.public.players[0].supply.wood = 0;
    game.public.players[0].supply.food = 1;
    game.start_round().expect("advance to round 3");
    assert_eq!(
        game.public.players[0].supply.food, 1,
        "an unaffordable payment spends nothing"
    );
    assert_eq!(game.public.players[0].supply.wood, 0);
}

fn acquirer_answer(purchase: Option<&str>) -> agricola_re_ai::pending::PendingResolution {
    agricola_re_ai::pending::PendingResolution::Custom {
        payload: purchase.map_or_else(
            || serde_json::json!({"choice":"decline"}),
            |purchase| serde_json::json!({"choice":"accept_acquirer_purchase","purchase":purchase}),
        ),
    }
}

#[test]
fn e102_keeps_food_when_the_round_start_purchase_cannot_credit_wood() {
    let mut game = game_2p(42);
    own(&mut game, 0, "E102");
    game.public.players[0].supply.food = 2;
    game.public.players[0].supply.wood = u32::MAX;

    game.start_round()
        .expect("an impossible purchase does not interrupt the next round");
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, 2, "no good was bought");
    assert_eq!(game.public.players[0].supply.wood, u32::MAX);

    assert!(game
        .resolve_pending_and_resume(acquirer_answer(Some("wood")))
        .is_err());
    assert_eq!(game.public.players[0].supply.food, 2);
    game.resolve_pending_and_resume(acquirer_answer(None))
        .unwrap();
    game.public.players[0].supply.wood = u32::MAX - 1;
    game.start_round().expect("next round");
    game.resolve_pending_and_resume(acquirer_answer(Some("wood")))
        .unwrap();
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].supply.wood, u32::MAX);
}

#[test]
fn e102_can_buy_one_animal_but_never_pays_to_discard_it() {
    use agricola_re_ai::model::Animal;
    let mut game = game_2p(42);
    own(&mut game, 0, "E102");
    let owner = &mut game.public.players[0];
    owner.pet = Some(Animal::Sheep);
    owner.supply.food = 3;
    game.start_round().unwrap();
    let before = game.state_hash();
    assert!(game
        .resolve_pending_and_resume(acquirer_answer(Some("cattle")))
        .is_err());
    assert_eq!(game.state_hash(), before);
    assert_eq!(game.public.players[0].supply.food, 3);
    game.resolve_pending_and_resume(acquirer_answer(None))
        .unwrap();

    let owner = &mut game.public.players[0];
    owner.farm[6].stable = true;
    game.start_round().unwrap();
    game.resolve_pending_and_resume(acquirer_answer(Some("cattle")))
        .unwrap();
    assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 1);
    assert_eq!(game.public.players[0].pet, Some(Animal::Sheep));
    assert_eq!(game.public.players[0].supply.food, 1);
}

#[test]
fn e102_real_round_boundary_replays_the_offer_acceptance_and_decline() {
    use agricola_re_ai::engine::{Action, Detail};
    let cards = card_set_for_game(2, true);
    let mut occupations = vec!["E102".to_owned()];
    occupations.extend(
        cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "E102")
            .map(|c| c.id.clone())
            .take(13),
    );
    let minors: Vec<_> = cards
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .take(14)
        .collect();
    let hands = (0..2)
        .map(|seat| {
            occupations[seat * 7..(seat + 1) * 7]
                .iter()
                .chain(&minors[seat * 7..(seat + 1) * 7])
                .cloned()
                .collect()
        })
        .collect();
    let config = Config {
        players: 2,
        seed: 42,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, cards, hands, 0).unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E102".into(),
        },
    })
    .unwrap();
    for space in [Space::ReedBank, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let last_work = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    let mut batch = game.clone();
    batch.apply(last_work.clone()).unwrap();
    game.apply_with_decisions(last_work).unwrap();
    assert_eq!(game.public.round, 2);
    assert!(game.has_pending());
    let offered = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(offered.pending(), game.pending());
    for option in [None, Some("grain"), Some("boar")] {
        let mut chosen = offered.clone();
        chosen
            .resolve_pending_and_resume(acquirer_answer(option))
            .unwrap();
        assert!(!chosen.has_pending());
        let restored = Game::load_json(&chosen.save_json().unwrap()).unwrap();
        assert_eq!(restored.state_hash(), chosen.state_hash());
        assert_eq!(restored.log.events, chosen.log.events);
        if option.is_none() {
            assert_eq!(batch.state_hash(), chosen.state_hash());
            assert_eq!(batch.log.events, chosen.log.events);
        }
    }
}

#[test]
fn e102_can_use_well_income_and_cook_a_new_animal_without_housing() {
    use agricola_re_ai::model::{Animal, Improvement};

    for players in 2..=4 {
        for owner in 0..players {
            let config = Config {
                players,
                seed: 42,
                additional_action_space_enabled: false,
            };
            let mut game = Game::with_cards(config, card_set_for_game(players, true)).unwrap();
            for hand in &mut game.cards.hands {
                hand.retain(|id| id != "E102");
            }
            own(&mut game, owner, "E102");
            let player = &mut game.public.players[owner];
            player.supply.food = 1;
            player.pet = Some(Animal::Sheep);
            player
                .improvements
                .extend([Improvement::Well, Improvement::Hearth4]);
            game.public
                .improvement_market
                .retain(|item| !matches!(item, Improvement::Well | Improvement::Hearth4));
            game.delayed_well.insert(2, vec![owner]);
            game.public.well_food_schedule.insert(2, vec![owner]);
            game.start_round().unwrap();
            assert_eq!(
                game.pending().expect("Well food enables E102").player,
                owner
            );
            assert_eq!(game.public.players[owner].supply.food, 2);
            let mut decline = game.clone();
            decline
                .resolve_pending_and_resume(acquirer_answer(None))
                .unwrap();
            assert_eq!(
                decline.public.players[owner].supply.food, 2,
                "no second Well payment"
            );

            assert!(game
                .resolve_pending_and_resume(acquirer_answer(Some("cattle")))
                .is_err());
            assert_eq!(
                game.public.players[owner].supply.food, 2,
                "no charge on rejection"
            );
            game.resolve_pending_and_resume(acquirer_answer(Some("cook_cattle")))
                .unwrap();
            assert_eq!(
                game.public.players[owner].supply.food, 4,
                "one Well food + four cooking food minus two cost"
            );
            assert_eq!(game.public.players[owner].pet, Some(Animal::Sheep));
            assert_eq!(game.public.players[owner].animal_count(Animal::Cattle), 0);
            assert!(!game.public.well_food_schedule.contains_key(&2));
        }
    }
}

#[test]
fn e102_hides_a_cooking_option_that_would_overflow_food() {
    use agricola_re_ai::model::{Animal, Improvement};
    let mut game = game_2p(42);
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != "E102");
    }
    own(&mut game, 0, "E102");
    game.public.players[0].supply.food = u32::MAX;
    game.public.players[0].pet = Some(Animal::Sheep);
    game.public.players[0]
        .improvements
        .push(Improvement::Hearth4);
    game.public
        .improvement_market
        .retain(|&item| item != Improvement::Hearth4);
    game.start_round().unwrap();
    let saved_state = game.state_hash();
    assert!(game
        .resolve_pending_and_resume(acquirer_answer(Some("cook_cattle")))
        .is_err());
    assert_eq!(game.state_hash(), saved_state);
    game.resolve_pending_and_resume(acquirer_answer(Some("cook_sheep")))
        .unwrap();
    assert_eq!(game.public.players[0].supply.food, u32::MAX);
    assert_eq!(game.public.players[0].pet, Some(Animal::Sheep));
}

fn c120_clay(game: &Game) -> u32 {
    game.public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get("C120"))
        .and_then(|goods| goods.get(&Good::Clay))
        .copied()
        .unwrap_or(0)
}

#[test]
fn b070_decline_does_not_trigger_c120_but_accept_does() {
    use std::collections::BTreeMap;
    let mut game = game_2p(4242);
    own_exclusive(&mut game, 0, "B070");
    own_exclusive(&mut game, 0, "C120");
    game.public
        .card_accumulations
        .entry(0)
        .or_default()
        .insert("C120".to_owned(), BTreeMap::from([(Good::Clay, 8)]));
    game.public.players[0].supply.food = 10;
    advance_to(&mut game, 3);
    game.start_round().expect("round 4 starts");
    let pending = game.pending().cloned().expect("B070 grain offer");
    let offer = pending.context["offer"].clone();
    assert_eq!(offer["card_id"], "B070");
    assert_eq!(offer["kind"]["receive"]["grain"], 1);
    let mut replayed = game.clone();
    assert_eq!(replayed.pending(), game.pending());

    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"choice": "decline"}),
    })
    .expect("decline grain");
    assert_eq!(c120_clay(&game), 8, "declining does not settle grain");
    assert_eq!(game.public.players[0].supply.clay, 0);
    let pending = game.pending().cloned().expect("B070 vegetable offer");
    let offer = pending.context["offer"].clone();
    assert_eq!(offer["kind"]["receive"]["vegetable"], 1);
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"choice": "decline"}),
    })
    .expect("decline vegetable");

    replayed
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "decline"}),
        })
        .expect("decline grain on the replayed state");
    replayed
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "decline"}),
        })
        .expect("decline vegetable on the replayed state");
    advance_to(&mut replayed, 6);
    replayed.start_round().expect("round 7 starts");
    let pending = replayed.pending().cloned().expect("B070 grain offer");
    assert_eq!(pending.context["offer"]["kind"]["receive"]["grain"], 1);
    replayed
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "accept_exchange"}),
        })
        .expect("accept grain");
    assert_eq!(replayed.public.players[0].supply.grain, 1);
    assert_eq!(replayed.public.players[0].supply.food, 8);
    assert_eq!(
        c120_clay(&replayed),
        7,
        "accepting settles one grain receipt"
    );
    assert_eq!(
        replayed.public.players[0].supply.clay, 1,
        "C120 moves one clay to the supply"
    );
    replayed
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "decline"}),
        })
        .expect("decline vegetable");
    assert!(!replayed.has_pending());
    replayed.validate().expect("B070 state stays valid");
}

#[test]
fn b070_unaffordable_offers_are_not_opened_or_charged() {
    let mut poor = game_2p(4243);
    own(&mut poor, 0, "B070");
    poor.public.players[0].supply.food = 1;
    advance_to(&mut poor, 3);
    poor.start_round().expect("round 4 starts");
    assert!(
        !poor.has_pending(),
        "no crop offer is affordable with 1 food"
    );
    assert_eq!(poor.public.players[0].supply.food, 1);

    let mut tight = game_2p(4244);
    own(&mut tight, 0, "B070");
    tight.public.players[0].supply.food = 4;
    advance_to(&mut tight, 3);
    tight.start_round().expect("round 4 starts");
    tight
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "accept_exchange"}),
        })
        .expect("accept grain");
    tight
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"choice": "accept_exchange"}),
        })
        .expect("the now-unaffordable vegetable purchase is declined");
    assert_eq!(tight.public.players[0].supply.food, 2);
    assert_eq!(tight.public.players[0].supply.grain, 1);
    assert_eq!(tight.public.players[0].supply.vegetable, 0);
    assert!(!tight.has_pending());
}

#[test]
fn b089_owner_chooses_the_stable_site_and_invalid_site_is_rejected_atomically() {
    let mut game = game_2p(4245);
    own_exclusive(&mut game, 0, "B089");
    game.public.players[0].house = House::Stone;
    game.public.players[0].supply.wood = 3;
    game.start_round().expect("B089 round-start offer");
    let pending = game.pending().cloned().expect("B089 offer");
    let offer = pending.context["offer"].clone();
    assert_eq!(offer["card_id"], "B089");
    let cells: Vec<usize> = serde_json::from_value(offer["kind"]["cells"].clone())
        .expect("B089 offers every free stable site");
    assert!(cells.len() >= 2, "B089 must offer several legal sites");
    let chosen = cells[cells.len() - 1];
    let before = game.state_hash();
    let error = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "choice": "build_stone_house_stable",
                "cell": 99,
            }),
        })
        .expect_err("an unoffered site must be rejected");
    assert!(error.contains("offered"), "unexpected error: {error}");
    assert_eq!(game.state_hash(), before);
    assert!(game.has_pending(), "rejection keeps the offer pending");

    let mut accepted = game.clone();
    assert_eq!(accepted.pending(), game.pending());
    accepted
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({
                "choice": "build_stone_house_stable",
                "cell": chosen,
            }),
        })
        .expect("build on the chosen site");
    assert!(accepted.public.players[0].farm[chosen].stable);
    assert!(
        !accepted.public.players[0].farm[cells[0]].stable,
        "the other offered site stays free"
    );
    assert_eq!(accepted.public.players[0].supply.wood, 2);
    accepted.validate().expect("B089 state stays valid");
}

#[test]
fn b085_offer_is_reached_after_d093_and_the_continuation_keeps_both_choices() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Animal;
    use agricola_re_ai::pending::Transition;
    let mut game = game_2p(4250);
    for hand in &mut game.cards.hands {
        hand.retain(|card| card != "B085" && card != "D093");
    }
    game.cards
        .undealt
        .retain(|card| card != "B085" && card != "D093");
    game.public.start_player = 0;
    game.public.active_player = 0;
    let owner = &mut game.public.players[0];
    for cell in [6usize, 7, 11, 12] {
        owner.farm[cell].tile = agricola_re_ai::model::Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    owner.played_cards.push("B085".to_owned());
    owner.played_cards.push("D093".to_owned());
    owner.pet = Some(Animal::Sheep);
    owner.supply.food = 4;
    owner.supply.wood = 5;
    let site = (0..game.public.players[0].farm.len())
        .find(|&i| {
            ![6, 7, 11, 12].contains(&i)
                && game.public.players[0].farm[i].tile == agricola_re_ai::model::Tile::Empty
        })
        .expect("an empty farm cell for the ordinary stable");
    assert_eq!(
        game.apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("first placement"),
        Transition::Completed
    );
    assert_eq!(
        game.apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("second player placement"),
        Transition::Completed
    );
    let first = game
        .apply_with_decisions(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![site],
            },
        })
        .expect("Build Stables action");
    let Transition::Paused(d093) = first else {
        panic!("D093 must be offered before B085");
    };
    assert!(matches!(
        &d093.kind,
        agricola_re_ai::pending::PendingKind::Custom { source_card, payload }
            if source_card == "D093"
                && payload["type"].as_str() == Some("d093_return_placed_person_home")
    ));
    let mut restored = game.clone();
    assert_eq!(restored.pending(), game.pending());

    let second = restored
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"space": null}),
        })
        .expect("decline D093");
    let Transition::Paused(b085) = second else {
        panic!("B085 must still be offered after D093 resolves");
    };
    assert!(matches!(
        &b085.kind,
        agricola_re_ai::pending::PendingKind::Custom { source_card, payload }
            if source_card == "B085"
                && payload["type"].as_str() == Some("b085_center_stable")
    ));
    assert!(!restored.public.players[0]
        .card_housing_latches
        .contains("B085"));
    assert!(restored
        .public
        .card_uses
        .contains_key("B085:center_stable_offer:0"));
    assert!(!restored
        .public
        .card_uses
        .contains_key("D093:once_per_work_phase:0"));

    let mut accepted = restored.clone();
    assert_eq!(accepted.pending(), restored.pending());
    let done = accepted
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true}),
        })
        .expect("accept B085");
    assert_eq!(done, Transition::Completed);
    let owner = &accepted.public.players[0];
    assert!(owner.card_housing_latches.contains("B085"));
    assert_eq!(owner.stables_removed_from_stock, 1);
    assert_eq!(owner.occupied_stables(), 1, "only the printed farm stable");
    assert_eq!(accepted.public.workers_placed[0], 2);
    assert!(!accepted.has_pending(), "neither offer reopens");
    accepted.validate().expect("B085 state stays valid");
}

#[test]
fn b085_decline_is_final_for_the_action_and_does_not_reopen_on_resume() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::pending::Transition;
    let mut game = game_2p(4251);
    for hand in &mut game.cards.hands {
        hand.retain(|card| card != "B085");
    }
    game.cards.undealt.retain(|card| card != "B085");
    game.public.start_player = 0;
    game.public.active_player = 0;
    let owner = &mut game.public.players[0];
    for cell in [6usize, 7, 11, 12] {
        owner.farm[cell].tile = agricola_re_ai::model::Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    owner.played_cards.push("B085".to_owned());
    owner.supply.wood = 5;
    let site = (0..game.public.players[0].farm.len())
        .find(|&i| {
            ![6, 7, 11, 12].contains(&i)
                && game.public.players[0].farm[i].tile == agricola_re_ai::model::Tile::Empty
        })
        .expect("an empty farm cell for the ordinary stable");
    assert_eq!(
        game.apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("first placement"),
        Transition::Completed
    );
    assert_eq!(
        game.apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("second player placement"),
        Transition::Completed
    );
    let first = game
        .apply_with_decisions(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![site],
            },
        })
        .expect("Build Stables action");
    let Transition::Paused(b085) = first else {
        panic!("B085 must offer the centre stable");
    };
    assert!(matches!(
        &b085.kind,
        agricola_re_ai::pending::PendingKind::Custom { source_card, payload }
            if source_card == "B085"
                && payload["type"].as_str() == Some("b085_center_stable")
    ));
    let done = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .expect("decline B085");
    assert_eq!(done, Transition::Completed);
    let owner = &game.public.players[0];
    assert!(!owner.card_housing_latches.contains("B085"));
    assert_eq!(owner.stables_removed_from_stock, 0);
    assert!(game
        .public
        .card_uses
        .contains_key("B085:center_stable_offer:0"));
    game.validate().expect("declined B085 stays valid");
}
