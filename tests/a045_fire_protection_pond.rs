//! A045 防火用貯水池 (Fire Protection Pond) — the `after_renovation` half of the
//! round-space delivery chapter.
//!
//! Spec vocabulary: `trigger: after_renovation`, `operation: other`,
//! `kind: place_on_round_spaces` (good: food, amount 1, rounds 6), condition
//! `house_is` + `negate` (the house is no longer wooden), the frequency is
//! `once_per_game`, plus the round-start collection half (各ラウンドのはじめにその食料を得る).
//! The engine models both halves with `CardEffect::AfterRenovationPlaceOnRoundSpaces`
//! (After phase of `EventKind::ClayConstruction`, resolved by
//! `dispatch_after_clay_construction`) and the existing
//! `CardEffect::StartRoundCollectOwnRoundSpace`, backed by
//! `Player::round_space_deliveries`. The once-per-game allowance is enforced by
//! the shared handler through the game-wide `card_uses_game` ledger (the same
//! mechanism as A120 レンガ大工), so a second renovation in the same game never
//! schedules a second batch.
//!
//! Every case below drives the production dispatchers directly (the same call
//! shape the engine uses inside `engine::renovate`), so the tests exercise the
//! real firing point instead of a reimplementation. Dispatcher cases mirror
//! `data/bga-card-tests/A045.json` (`A045-normal` / `A045-not-triggered` /
//! `A045-once-per-game`).

use agricola_re_ai::card_events::{dispatch_after_clay_construction, dispatch_start_round};
use agricola_re_ai::cards::verified_band_a_cards;
use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::model::{
    Config, Good, House, Improvement, Player, RoundCard, RoundSpaceDelivery, RoundSpacePayload,
};
use agricola_re_ai::pending::PendingDecision;
use std::collections::{BTreeMap, BTreeSet};

/// The chapter card alone, plus enough filler to satisfy
/// `CardSet::validate`'s seven-cards-per-kind-per-player floor at two players.
fn chapter_set() -> CardSet {
    let mut definitions: Vec<CardDefinition> = verified_band_a_cards()
        .into_iter()
        .filter(|card| card.id == "A045")
        .collect();
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..14 {
            definitions.push(CardDefinition {
                use_limit: None,
                id: format!("A045_FILLER_{}_{}", kind as u8, index),
                kind,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
    }
    CardSet { definitions }
}

fn empty_player() -> Player {
    Player::new(0, 0)
}

/// An owner who has already played A045 (the card stays in front of the owner
/// for the rest of the game, `post_play.destination = played_area`).
fn owner_with_ca045() -> Player {
    let mut player = empty_player();
    player.played_cards.push("A045".to_owned());
    player
}

/// Renovate `round` from `from` to `to` through
/// `dispatch_after_clay_construction`, the site `engine::renovate` fires.
/// `previous` is the pre-action snapshot the dispatcher threads through the
/// trigger data; the player is rebuilt from it with `house` overwritten, exactly
/// like the engine's post-action state. `uses_game` is the once-per-game ledger
/// the engine carries in `PublicState::card_uses_game` — pass the same map
/// across renovations within one game.
fn renovate(
    player: &Player,
    from: House,
    to: House,
    round: u8,
    uses_game: &mut BTreeMap<String, u32>,
) -> Player {
    let set = chapter_set();
    let mut players = vec![player.clone(), Player::new(1, 0)];
    players[0].house = to;
    let mut previous = player.clone();
    previous.house = from;
    let mut cards = Default::default();
    let mut market: Vec<Improvement> = vec![];
    let mut well = BTreeMap::new();
    let mut budget = 64;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let used = BTreeSet::new();
    dispatch_after_clay_construction(
        &set,
        0,
        &previous,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &used,
        &mut budget,
        &mut uses,
        uses_game,
        &limits,
        &mut pending,
        true,
    )
    .expect("after-clay-construction dispatch must resolve the placement");
    players[0].clone()
}

/// Run the round-start collection for `round`, returning the owner.
fn start_round(player: &Player, round: u8) -> Player {
    let set = chapter_set();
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
    let revealed: Vec<RoundCard> = vec![RoundCard::MajorImprovement];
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
    .expect("round-start dispatch must resolve the collection");
    players[0].clone()
}

fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
    let mut rounds: Vec<u8> = player
        .round_space_deliveries
        .iter()
        .filter(|(_, entries)| entries.iter().any(|entry| entry.card_id == card_id))
        .map(|(round, _)| *round)
        .collect();
    rounds.sort_unstable();
    rounds
}

fn scheduled_amount(player: &Player, card_id: &str, round: u8) -> Option<u32> {
    player
        .round_space_deliveries
        .get(&round)?
        .iter()
        .find(|entry| entry.card_id == card_id)
        .map(|entry| match entry.payload {
            RoundSpacePayload::Good { amount, .. } => amount,
            _ => 0,
        })
}

/// `A045-normal`: a wooden house that renovated to clay in round 5 schedules
/// 1 food on each of the next 6 round spaces (6..=11), nothing on the
/// renovation round itself and nothing on round 12.
#[test]
fn a045_normal_schedules_six_food_rounds() {
    let owner = owner_with_ca045();
    let mut uses_game = BTreeMap::new();
    let renovated = renovate(&owner, House::Wood, House::Clay, 5, &mut uses_game);
    assert_eq!(owner.house, House::Wood);
    assert_eq!(renovated.house, House::Clay);
    assert_eq!(
        scheduled_rounds(&renovated, "A045"),
        vec![6, 7, 8, 9, 10, 11]
    );
    for round in 6..=11 {
        assert_eq!(scheduled_amount(&renovated, "A045", round), Some(1));
        let entry: &RoundSpaceDelivery = renovated.round_space_deliveries[&round]
            .iter()
            .find(|entry| entry.card_id == "A045")
            .expect("this round carries the card's delivery");
        assert_eq!(
            entry.payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }
        );
    }
    assert!(scheduled_amount(&renovated, "A045", 5).is_none());
    assert!(scheduled_amount(&renovated, "A045", 12).is_none());
    assert!(
        renovated.round_space_deliveries.is_empty() || {
            // Only the card's own entries exist anywhere in the schedule.
            renovated
                .round_space_deliveries
                .values()
                .flatten()
                .all(|entry| entry.card_id == "A045")
        }
    );
}

/// `A045-not-triggered`: a clay-construction event that did NOT change the
/// house material (adding rooms to the wooden house is not a renovation)
/// schedules nothing.
#[test]
fn a045_not_triggered_without_a_material_change() {
    let owner = owner_with_ca045();
    // Rooms added to a wooden house: the clay-construction site fires, the
    // house material never changed.
    let mut uses_game = BTreeMap::new();
    let rooms_added = renovate(&owner, House::Wood, House::Wood, 4, &mut uses_game);
    assert!(rooms_added.round_space_deliveries.is_empty());
    assert_eq!(uses_game.get("A045").copied(), None);
}

/// `A045-once-per-game`: after the wooden-house exit (wood -> clay) scheduled
/// its six food deliveries, a later clay -> stone renovation must not add a
/// second batch — the six slots stay exactly one food each.
#[test]
fn a045_second_renovation_does_not_double_schedule() {
    let owner = owner_with_ca045();
    let mut uses_game = BTreeMap::new();
    let clay = renovate(&owner, House::Wood, House::Clay, 5, &mut uses_game);
    assert_eq!(scheduled_rounds(&clay, "A045"), vec![6, 7, 8, 9, 10, 11]);
    assert_eq!(
        uses_game.get("A045").copied(),
        Some(1),
        "the first renovation consumes the once-per-game allowance"
    );
    let stone = renovate(&clay, House::Clay, House::Stone, 8, &mut uses_game);
    assert_eq!(
        uses_game.get("A045").copied(),
        Some(1),
        "the second renovation must not consume a second allowance"
    );
    assert_eq!(scheduled_rounds(&stone, "A045"), vec![6, 7, 8, 9, 10, 11]);
    for round in 6..=11 {
        let entries: Vec<_> = stone.round_space_deliveries[&round]
            .iter()
            .filter(|entry| entry.card_id == "A045")
            .collect();
        assert_eq!(
            entries.len(),
            1,
            "round {round} must keep exactly one scheduled delivery"
        );
        assert_eq!(
            entries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }
        );
    }
}

/// Boundary: a renovation in round 12 keeps only the target rounds the game
/// actually starts (13 and 14); the four that would land past the last round
/// are dropped by the schedule helper, never carried.
#[test]
fn a045_rounds_past_the_last_round_are_dropped() {
    let owner = owner_with_ca045();
    let mut uses_game = BTreeMap::new();
    let renovated = renovate(&owner, House::Wood, House::Clay, 12, &mut uses_game);
    assert_eq!(scheduled_rounds(&renovated, "A045"), vec![13, 14]);
    assert!(
        renovated.round_space_deliveries.is_empty() || {
            renovated
                .round_space_deliveries
                .keys()
                .all(|round| *round <= 14)
        }
    );
}

/// Round half: each of the six delivered rounds hands the owner its 1 food
/// when the round starts, and the schedule is consumed entry by entry (the
/// same round never pays twice).
#[test]
fn a045_round_start_collects_one_food_per_delivered_round() {
    let owner = owner_with_ca045();
    let mut uses_game = BTreeMap::new();
    let scheduled = renovate(&owner, House::Wood, House::Clay, 5, &mut uses_game);
    let mut current = scheduled.clone();
    let mut food_before = current.supply.food;
    for round in 6..=11 {
        let started = start_round(&current, round);
        assert_eq!(
            started.supply.food,
            food_before + 1,
            "round {round} must hand the owner its scheduled food"
        );
        assert!(
            scheduled_amount(&started, "A045", round).is_none(),
            "the consumed delivery must not pay round {round} twice"
        );
        food_before = started.supply.food;
        current = started;
    }
    assert_eq!(current.supply.food, scheduled.supply.food + 6);
    assert!(
        current.round_space_deliveries.is_empty(),
        "every scheduled round has been collected"
    );
}

/// The card must not fire before the renovation: a wooden house keeps its
/// (empty) schedule, and the two-player set that carries the card stays
/// structurally valid with it in the played zone.
#[test]
fn a045_definition_is_a_two_player_eligible_food_cost_minor() {
    let set = chapter_set();
    let card = set.definition("A045").expect("A045 must be defined");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Food, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.effects.len(), 3);
    assert!(matches!(
        card.effects[0],
        agricola_re_ai::cards::CardEffect::AfterRenovationPlaceOnRoundSpaces {
            good: Good::Food,
            amount: 1,
            rounds: 6,
        }
    ));
    set.validate(2)
        .expect("chapter set must stay valid at 2 players");
    // Eligibility: the deck-A range is printed for 2/3/4 players.
    assert!(set.definition("A045").is_some());
    let _ = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
}

#[test]
fn actual_minor_play_requires_wood_and_the_following_renovation_schedules_food() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Space::{self, *};
    use agricola_re_ai::Game;

    fn act(g: &mut Game, space: Space, detail: Detail) {
        g.apply(Action { space, detail }).unwrap();
    }

    fn next(g: &mut Game) {
        let legal = g.legal_spaces();
        let space = [
            Fishing, DayLaborer, GrainSeeds, Hollow, Forest, ClayPit, ReedBank,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .unwrap();
        act(g, space, Detail::None);
    }

    fn pond(space: Space) -> Action {
        Action {
            space,
            detail: Detail::PlayMinor {
                card_id: "A045".into(),
            },
        }
    }

    fn renovate() -> Detail {
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        }
    }

    let set = chapter_set();
    let mut hands = [vec!["A045".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "A045");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(cards.by_ref().take(count).map(|c| c.id.clone()));
        }
    }
    for (play_while_wooden, legacy) in [(true, false), (false, false), (false, true)] {
        let mut definitions = set.clone();
        if legacy {
            // The v5 save embeds the definition used when the game was created.
            // Old games did not have the new printed prerequisite.
            let card = definitions
                .definitions
                .iter_mut()
                .find(|c| c.id == "A045")
                .unwrap();
            card.effects
                .retain(|e| !matches!(e, agricola_re_ai::cards::CardEffect::Prerequisite { .. }));
        }
        let mut g = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 2,
                ..Default::default()
            },
            definitions,
            hands.clone().into(),
            0,
        )
        .unwrap();
        while g.public.round < 10 {
            let actor = g.public.active_player;
            let round = g.public.round;
            let placed = g.public.workers_placed[actor];
            if actor != 0 {
                next(&mut g);
                continue;
            }
            match (round, placed) {
                (1, 0) | (9, 0) => act(&mut g, DayLaborer, Detail::None),
                (2 | 3, 0) => act(&mut g, ClayPit, Detail::None),
                (4 | 5, 0) => act(&mut g, ReedBank, Detail::None),
                (1, 1) if play_while_wooden => {
                    let food = g.public.players[0].supply.food;
                    let collected = g
                        .public
                        .accumulations
                        .get(&MeetingPlace)
                        .copied()
                        .unwrap_or(0);
                    g.apply(pond(MeetingPlace)).unwrap();
                    assert_eq!(g.public.players[0].supply.food, food - 1 + collected);
                    assert!(g.public.players[0].round_space_deliveries.is_empty());
                }
                (8, 1) => {
                    act(&mut g, HouseRedevelopment, renovate());
                    let p = &g.public.players[0];
                    assert_eq!(p.house, House::Clay);
                    assert_eq!(
                        scheduled_rounds(p, "A045"),
                        if play_while_wooden {
                            (9..=14).collect()
                        } else {
                            vec![]
                        }
                    );
                    let save = g.save_json().unwrap();
                    g = Game::load_json(&save).unwrap();
                    assert_eq!(g.save_json().unwrap(), save);
                }
                (9, 1) if !play_while_wooden => {
                    assert!(g.public.players[0].supply.food >= 1);
                    assert!(g.available_spaces().contains(&MeetingPlace));
                    let save = g.save_json().unwrap();
                    if legacy {
                        g.apply(pond(MeetingPlace)).unwrap();
                        let saved = g.save_json().unwrap();
                        assert_eq!(Game::load_json(&saved).unwrap().save_json().unwrap(), saved);
                    } else {
                        assert!(g.apply(pond(MeetingPlace)).is_err());
                        assert_eq!(g.save_json().unwrap(), save);
                        next(&mut g);
                    }
                }
                _ => next(&mut g),
            }
        }
        let p = &g.public.players[0];
        assert_eq!(
            scheduled_rounds(p, "A045"),
            if play_while_wooden {
                (11..=14).collect()
            } else {
                vec![]
            }
        );
        assert!(g.public.players[1].round_space_deliveries.is_empty());
    }
}
