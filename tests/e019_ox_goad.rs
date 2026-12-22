//! E019 牛突き棒 (Ox Goad) tests.
//!
//! Printed shape (ledger card_text; data/bga-card-specs/E019.json; BGA wiki
//! agricola.cloudfree.jp ?p=2734): minor improvement, cost 1 wood,
//! prerequisite 3 occupations, 1 printed point. "Each time you use the
//! Cattle Market accumulation space, you may afterwards pay 2 food to plow
//! 1 field."
//!
//! The effect rides the shared `CardEffect::PlowField` +
//! `PendingKind::PlowFields` mechanism (same family as A091/B017/E017/E018),
//! so the cost-bearing optional effect default policy (an unpayable cost or
//! a farm without a legal field cell neither fires the effect nor halts the
//! chain) and the plow legality check stay in the one shared place
//! (`handle_plow_field` / `sow_hooks::valid_plow_sites_for_player`).

use agricola_re_ai::card_events::dispatch_after_worker;
use agricola_re_ai::cards::{
    can_play, verified_band_e_cards, CardDefinition, CardEffect, CardKind, CardRequirement,
    PlowFieldTrigger,
};
use agricola_re_ai::model::{Config, Game, Good, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

/// The only card this test file cares about.
const TARGET: &str = "E019";

fn e019_definition() -> CardDefinition {
    verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == TARGET)
        .expect("E019 must be defined in verified_band_e_cards")
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("E019FILL_{}_{}", kind as u8, index),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: agricola_re_ai::cards::PostPlayDestination::PlayedArea,
    }
}

fn game_with_e019() -> Game {
    let registry = build_default_registry().expect("default registry builds");
    let pool = CardPool::new(&registry, 2);
    let mut card_set = card_set_from_pool(&registry, &pool);
    if !card_set.definitions.iter().any(|c| c.id == TARGET) {
        card_set.definitions.push(e019_definition());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let count = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .count();
        for i in count..14 {
            card_set.definitions.push(filler_card(kind, i));
        }
    }
    card_set.validate(2).expect("card set is valid");
    Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        card_set,
    )
    .expect("game builds")
}

/// Move E019 into `owner`'s played area, exactly as a real play would.
fn setup() -> (Game, usize) {
    let mut game = game_with_e019();
    let owner = game.public.active_player;
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == TARGET) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == TARGET) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{TARGET} must exist in the card state");
    game.public.players[owner]
        .played_cards
        .push(TARGET.to_string());
    (game, owner)
}

fn dispatch_aw(
    game: &mut Game,
    player: usize,
    space: Space,
    start_player: usize,
) -> Result<Transition, String> {
    dispatch_after_worker(
        &game.card_set,
        player,
        space,
        None,
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.delayed_well,
        game.public.round,
        start_player,
        &game.public.used,
        &mut game.public.accumulations,
        &game.public.animal_accumulations,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        false,
        &mut game.public.well_food_schedule,
    )
}

fn stamp_and_resolve(game: &mut Game, resolution: PendingResolution) -> Result<Transition, String> {
    let hash = game.state_hash();
    if let Some(pending) = game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
    game.resolve_pending_and_resume(resolution)
}

fn plow_sites(game: &Game) -> Vec<usize> {
    match &game.pending().expect("a pending decision").kind {
        PendingKind::PlowFields { valid_sites, .. } => valid_sites.clone(),
        other => panic!("expected PlowFields, got {other:?}"),
    }
}

fn pending_plow_cost(game: &Game) -> (Good, u32) {
    match &game.pending().expect("a pending decision").kind {
        PendingKind::PlowFields {
            source_card,
            cost: Some((good, amount)),
            ..
        } => {
            assert_eq!(
                source_card, TARGET,
                "the plow decision must be attributed to E019"
            );
            (*good, *amount)
        }
        other => panic!("expected a costed PlowFields, got {other:?}"),
    }
}

fn field_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
        .count()
}

#[test]
fn e019_is_registered_and_carries_the_printed_shape() {
    let registry = build_default_registry().expect("default registry builds");
    let card = registry
        .get_by_external(TARGET)
        .expect("E019 must be reachable through the registry")
        .to_card_definition();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 1);
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3)
            }
        )),
        "printed prerequisite: 3+ occupations"
    );
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::PlowField {
                trigger: PlowFieldTrigger::AfterWorkerSpaces { spaces },
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 2)),
            } if spaces == &vec![Space::CattleMarket]
        )),
        "E019 must use PlowField/AfterWorkerSpaces for the paid plow on the Cattle Market"
    );
    // Band E cards stay out of the A/B two-player preset.
    let preset = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    assert!(
        preset.definition(TARGET).is_none(),
        "E019 must stay out of the A/B two-player preset"
    );
}

#[test]
fn e019_offers_one_paid_plow_after_a_cattle_market_use() {
    let (mut game, owner) = setup();
    game.public.players[owner].supply.set(Good::Food, 5);
    let before = field_count(&game, owner);

    let transition = dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
    assert!(
        matches!(transition, Transition::Paused(_)),
        "a cattle market use must offer the paid plow"
    );
    assert_eq!(
        pending_plow_cost(&game),
        (Good::Food, 2),
        "the offered plow costs exactly 2 food"
    );
    assert!(!plow_sites(&game).is_empty());

    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: vec![0],
        },
    )
    .unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        field_count(&game, owner),
        before + 1,
        "one extra field plowed"
    );
    assert_eq!(
        game.public.players[owner].supply.get(Good::Food),
        3,
        "the 2 food cost is charged exactly once on acceptance"
    );
}

#[test]
fn e019_decline_pays_nothing_and_plows_nothing() {
    let (mut game, owner) = setup();
    game.public.players[owner].supply.set(Good::Food, 5);
    let before = field_count(&game, owner);

    dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
    assert!(!plow_sites(&game).is_empty());

    let transition = stamp_and_resolve(
        &mut game,
        PendingResolution::PlowFields {
            site_indices: Vec::new(),
        },
    )
    .unwrap();
    assert_eq!(transition, Transition::Completed);
    assert_eq!(
        field_count(&game, owner),
        before,
        "declining plows nothing extra"
    );
    assert_eq!(
        game.public.players[owner].supply.get(Good::Food),
        5,
        "a decline pays no food"
    );
}

#[test]
fn e019_is_silent_when_the_cost_cannot_be_paid() {
    let (mut game, owner) = setup();
    game.public.players[owner].supply.set(Good::Food, 1);
    let before = field_count(&game, owner);

    let transition = dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
    assert_eq!(
        transition,
        Transition::Completed,
        "an unpayable cost neither fires the effect nor halts the chain"
    );
    assert!(game.pending.is_none());
    assert_eq!(field_count(&game, owner), before);
}

#[test]
fn e019_is_silent_when_no_field_can_be_plowed() {
    let (mut game, owner) = setup();
    game.public.players[owner].supply.set(Good::Food, 5);
    // A farm with no empty cell has no legal plow site: fill every empty
    // cell (the two starting rooms stay rooms).
    for cell in game.public.players[owner].farm.iter_mut() {
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    let before = field_count(&game, owner);

    let transition = dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
    assert_eq!(
        transition,
        Transition::Completed,
        "a farm without a legal field cell neither fires the effect nor halts the chain"
    );
    assert!(game.pending.is_none());
    assert_eq!(field_count(&game, owner), before);
    assert_eq!(
        game.public.players[owner].supply.get(Good::Food),
        5,
        "nothing is paid when no field can be plowed"
    );
}

#[test]
fn e019_fires_repeatedly_on_every_use() {
    let (mut game, owner) = setup();
    game.public.players[owner].supply.set(Good::Food, 5);
    for expected_food in [3u32, 1] {
        let before = field_count(&game, owner);
        let transition = dispatch_aw(&mut game, owner, Space::CattleMarket, 0).unwrap();
        assert!(
            matches!(transition, Transition::Paused(_)),
            "every cattle market use must offer the plow again"
        );
        stamp_and_resolve(
            &mut game,
            PendingResolution::PlowFields {
                site_indices: vec![0],
            },
        )
        .unwrap();
        assert_eq!(field_count(&game, owner), before + 1);
        assert_eq!(
            game.public.players[owner].supply.get(Good::Food),
            expected_food
        );
    }
}

#[test]
fn e019_is_silent_on_other_worker_spaces() {
    let (mut game, owner) = setup();
    game.public.players[owner].supply.set(Good::Food, 5);
    for space in [Space::Forest, Space::SheepMarket, Space::PigMarket] {
        let transition = dispatch_aw(&mut game, owner, space, 0).unwrap();
        assert_eq!(transition, Transition::Completed);
        assert!(game.pending.is_none());
    }
    assert_eq!(field_count(&game, owner), 0);
}

#[test]
fn e019_requires_three_occupations_to_play() {
    let set = agricola_re_ai::cards::CardSet {
        definitions: verified_band_e_cards(),
    };
    let card = set.definition(TARGET).unwrap();
    let mut p = agricola_re_ai::model::Player::new(0, 0);
    p.supply.set(Good::Wood, 1);
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .take(3)
        .map(|c| c.id.clone())
        .collect();
    assert!(occupations.len() >= 3, "band E needs occupation fillers");
    // 0/1/2 played occupations: the printed prerequisite refuses the play.
    for count in [0usize, 1, 2] {
        p.played_cards = occupations[..count].to_vec();
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "E019 must need 3 occupations, refused at {count}"
        );
    }
    // 3 played occupations (plus the wood cost) make the play legal.
    p.played_cards = occupations.clone();
    assert!(can_play(&set, card, &p, 1, 0));
    // Without the wood the printed cost still refuses the play.
    p.supply.set(Good::Wood, 0);
    assert!(!can_play(&set, card, &p, 1, 0));
}
