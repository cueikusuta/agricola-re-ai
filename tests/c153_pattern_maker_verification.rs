//! C153 原型製作者 (Pattern Maker) — canonical Web-path acceptance evidence.
//!
//! Spec (`data/bga-card-specs/C153.json`, `bga_checked`, `decision_owner: owner`):
//!   Each time another player renovates, you MAY exchange exactly 2 wood for
//!   1 grain, 1 food and 1 bonus point.
//!
//! The word "may" makes this an owner-owned optional choice, exactly like A037
//! 大枠のこぎり (`PendingKind::RenovationExchange`, Web view
//! `a037_renovation_exchange`). C153 instead resolves through the V01
//! renovation reaction (`src/renovation_reaction_ops.rs` ->
//! `c153_exchange_on_other_renovation`), which pays 2 wood on affordability
//! alone, without creating any pending decision. These tests pin that P1 gap
//! on the canonical `Game::apply` / `apply_with_decisions` path, with a clean
//! 4-player card set that contains C153 and no other effect-bearing cards, and
//! verify save -> load -> event replay byte equality.

use agricola_re_ai::cards::{
    all_per_card_definitions, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, House, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

const C153: &str = "C153";

#[derive(Clone, Copy)]
enum Goal {
    /// Seat 1 renovates while the owner (seat 0) holds C153 and 2+ wood.
    OtherSeatRenovation,
    /// Seat 0 renovates its own house.
    OwnerRenovation,
}

/// A clean 4-player CardSet: C153 plus inert fillers only, so no unrelated
/// card effect can pay, charge, or pause the observed renovation.
fn c153_set(players: usize) -> CardSet {
    let c153 = all_per_card_definitions()
        .into_iter()
        .find(|card| card.id == C153)
        .expect("C153 is registered by the generated per-card collection");
    let mut definitions = vec![c153];
    for index in 0..7 * players {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("C153_TEST_OCC_{index}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("C153_TEST_MIN_{index}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    CardSet { definitions }
}

fn c153_game() -> Game {
    let players = 4;
    let set = c153_set(players);
    let mut hands = vec![vec![]; players];
    hands[0].push(C153.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != C153)
            .collect();
        deck.sort_by(|a, b| a.id.cmp(&b.id));
        let mut deck = deck.into_iter();
        for hand in hands.iter_mut() {
            let fixed = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            hand.extend(deck.by_ref().take(7 - fixed).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 7,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .expect("4-player game with C153 in seat 0's hand")
}

fn rooms_of(player: &agricola_re_ai::model::Player) -> u32 {
    player
        .farm
        .iter()
        .filter(|cell| cell.tile == Tile::Room)
        .count() as u32
}

fn play_c153(g: &mut Game) {
    assert_eq!(g.public.active_player, 0);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: C153.to_owned(),
        },
    })
    .expect("C153 is played through the canonical Lessons action");
    assert!(g.public.players[0].played_cards.iter().any(|id| id == C153));
}

fn fill(g: &mut Game, goal: Goal) {
    let seat = g.public.active_player;
    let legal = g.legal_spaces();
    let supply = &g.public.players[seat].supply;
    let mut priority: Vec<Space> = Vec::new();
    if seat == 0 {
        match goal {
            Goal::OtherSeatRenovation => {
                if supply.get(Good::Wood) < 6 {
                    priority.extend([Space::Forest, Space::Copse, Space::Grove]);
                }
            }
            Goal::OwnerRenovation => {
                if supply.get(Good::Clay) < rooms_of(&g.public.players[0]) {
                    priority.extend([Space::ClayPit, Space::Hollow]);
                }
                if supply.get(Good::Reed) < 1 {
                    priority.push(Space::ReedBank);
                }
                if supply.get(Good::Wood) < 6 {
                    priority.extend([Space::Forest, Space::Copse, Space::Grove]);
                }
            }
        }
    } else if seat == 1 && matches!(goal, Goal::OtherSeatRenovation) {
        if supply.get(Good::Clay) < 2 {
            priority.extend([Space::ClayPit, Space::Hollow]);
        }
        if supply.get(Good::Reed) < 1 {
            priority.push(Space::ReedBank);
        }
    }
    if supply.get(Good::Food) < 6 {
        priority.extend([Space::DayLaborer, Space::Fishing]);
    }
    priority.extend([
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::GrainSeeds,
        Space::TravelingPlayers,
    ]);
    let space = priority
        .into_iter()
        .find(|space| legal.contains(space))
        .expect("a legal filler space exists");
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("filler work action");
}

fn drive_until(g: &mut Game, goal: Goal, ready: impl Fn(&Game) -> bool) {
    for _ in 0..600 {
        if ready(g) {
            return;
        }
        assert!(!g.public.finished, "game finished before the target state");
        fill(g, goal);
    }
    panic!("target state was never reached");
}

/// Resolve any incidental non-C153 pause with its headless default, asserting
/// that the printed optional exchange never appears as an owner decision.
fn finish_renovation(g: &mut Game, action: Action) {
    let mut transition = g.apply_with_decisions(action).expect("renovation action");
    for _ in 0..16 {
        match transition {
            Transition::Completed => break,
            Transition::Paused(pending) => {
                assert!(
                    !matches!(pending.kind, PendingKind::RenovationExchange { .. }),
                    "C153's printed optional exchange must not create an owner decision"
                );
                let resolution = if matches!(pending.kind, PendingKind::Renovate { .. }) {
                    Some(PendingResolution::Renovate { confirmed: true })
                } else {
                    pending.kind.default_resolution()
                }
                .expect("incidental pending is resolvable");
                transition = g.resolve_pending_and_resume(resolution).unwrap();
            }
        }
    }
    assert!(g.pending().is_none(), "no pending decision for the owner");
}

fn check_replay(g: &Game) -> Game {
    let save = g.save_json().expect("save_json");
    let restored = Game::load_json(&save).expect("load_json replays every logged event");
    assert_eq!(restored.save_json().expect("save_json after load"), save);
    restored
}

#[test]
fn printed_may_is_resolved_without_any_owner_decision_4p() {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OtherSeatRenovation,
        |g| {
            g.public.active_player == 1
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[1].supply.get(Good::Clay) >= 2
                && g.public.players[1].supply.get(Good::Reed) >= 1
                && g.public.players[0].supply.get(Good::Wood) >= 2
        },
    );

    let owner_before = g.public.players[0].supply.clone();
    let bonus_before = g.public.players[0].bonus_points;
    let bystander_before = g.public.players[2].supply.clone();
    let actor_clay_before = g.public.players[1].supply.get(Good::Clay);
    let actor_reed_before = g.public.players[1].supply.get(Good::Reed);

    finish_renovation(
        &mut g,
        Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        },
    );

    assert_eq!(g.public.players[1].house, House::Clay, "actor renovated");
    let owner = &g.public.players[0];
    assert_eq!(
        owner.supply.get(Good::Wood),
        owner_before.get(Good::Wood) - 2,
        "the owner paid 2 wood with no decision offered"
    );
    assert_eq!(owner.supply.get(Good::Grain), owner_before.get(Good::Grain) + 1);
    assert_eq!(owner.supply.get(Good::Food), owner_before.get(Good::Food) + 1);
    assert_eq!(owner.bonus_points, bonus_before + 1);
    assert_eq!(
        g.public.players[2].supply, bystander_before,
        "non-owner, non-renovator seat is untouched"
    );
    assert_eq!(
        g.public.players[1].supply.get(Good::Clay),
        actor_clay_before - 2,
        "the actor paid its own 2 clay"
    );
    assert_eq!(
        g.public.players[1].supply.get(Good::Reed),
        actor_reed_before - 1,
        "the actor paid its own reed"
    );
    check_replay(&g);
}

#[test]
fn owner_own_renovation_does_not_fire_the_exchange_4p() {
    let mut g = c153_game();
    play_c153(&mut g);
    drive_until(
        &mut g,
        Goal::OwnerRenovation,
        |g| {
            g.public.active_player == 0
                && g.legal_spaces().contains(&Space::HouseRedevelopment)
                && g.public.players[0].house == House::Wood
                && g.public.players[0].supply.get(Good::Clay)
                    >= rooms_of(&g.public.players[0])
                && g.public.players[0].supply.get(Good::Reed) >= 1
        },
    );

    let owner_before = g.public.players[0].supply.clone();
    let bonus_before = g.public.players[0].bonus_points;
    finish_renovation(
        &mut g,
        Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        },
    );
    assert_eq!(g.public.players[0].house, House::Clay, "owner renovated");
    let owner_after = &g.public.players[0];
    // A wood -> clay renovation still pays its ordinary per-room clay cost
    // and one reed.  Only the C153 exchange resources must remain unchanged;
    // comparing the whole supply would incorrectly reject those own costs.
    let mut expected_supply = owner_before.clone();
    expected_supply
        .pay(Good::Clay, rooms_of(owner_after))
        .expect("the scenario can pay its own clay cost");
    expected_supply
        .pay(Good::Reed, 1)
        .expect("the scenario can pay its own reed cost");
    assert_eq!(
        owner_after.supply, expected_supply,
        "the owner's own renovation pays only its ordinary costs, not the C153 exchange"
    );
    assert_eq!(owner_after.bonus_points, bonus_before);
    check_replay(&g);
}
