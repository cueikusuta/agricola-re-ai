// Private component proof. The per-game test definition reuses the current
// fixed bonus effect; it is not a proposed production definition.
use crate::card_events::award_animal_acquisition_bonuses;
use crate::cards::{CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination};
use crate::model::{pasture_border, Animal, Good, Pasture, Player, Tile};
use crate::player_targeting::player_count_threshold;

const THRESHOLDS: &[(usize, u32)] = &[(1, 9), (2, 8), (3, 7), (4, 6), (5, 5), (6, 5)];

fn definition(n: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B035".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::AfterAnimalAcquisitionBonusPoints {
            animal: Animal::Sheep,
            threshold: player_count_threshold(THRESHOLDS, n).unwrap(),
            points: 2,
            food: 0,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn with_sheep(p: &mut Player, count: u32) {
    let cells = vec![0, 1, 2, 3, 4];
    let mut pasture = Pasture {
        id: 1,
        cells: cells.clone(),
        animal: Some(Animal::Sheep),
        quantity: count,
    };
    pasture.cells.sort_unstable();
    for &i in &cells {
        p.farm[i].tile = Tile::Pasture { id: 1 };
    }
    p.fences = pasture_border(&cells).into_iter().collect();
    p.pastures.push(pasture);
}

#[test]
fn b035_table_and_once_only_existing_bonus_ledger() {
    assert_eq!(
        (1..=6)
            .map(|n| player_count_threshold(THRESHOLDS, n).unwrap())
            .collect::<Vec<_>>(),
        vec![9, 8, 7, 6, 5, 5]
    );
    for &(n, threshold) in THRESHOLDS {
        let set = CardSet {
            definitions: vec![definition(n)],
        };
        let mut p = Player::new(0, 2);
        p.played_cards.push("B035".into());
        with_sheep(&mut p, threshold - 1);
        award_animal_acquisition_bonuses(&set, &mut p).unwrap();
        assert_eq!(p.animal_acquisition_bonus_points, 0);
        p.pastures[0].quantity += 1;
        award_animal_acquisition_bonuses(&set, &mut p).unwrap();
        assert_eq!(p.animal_acquisition_bonus_points, 2);
        p.pastures[0].quantity -= 1;
        award_animal_acquisition_bonuses(&set, &mut p).unwrap();
        p.pastures[0].quantity += 1;
        award_animal_acquisition_bonuses(&set, &mut p).unwrap();
        assert_eq!(p.animal_acquisition_bonus_points, 2);
    }
}

use crate::cards::{card_set_for_game, verified_exchange_cards};
use crate::engine::{Action, AnimalPlan, Detail};
use crate::model::{Config, Game, Space};
fn game(seed: u64) -> Game {
    let cfg = Config {
        players: 4,
        seed,
        additional_action_space_enabled: true,
    };
    let mut cards = card_set_for_game(4, true);
    cards.definitions.retain(|c| c.id != "D009");
    cards.definitions.push(definition(4));
    cards.definitions.push(
        verified_exchange_cards()
            .into_iter()
            .find(|c| c.id == "D009")
            .unwrap(),
    );
    let mut hands = Game::with_cards(cfg.clone(), cards.clone())
        .unwrap()
        .cards
        .hands;
    for id in ["B035", "D009"] {
        if hands[0].iter().any(|s| s == id) {
            continue;
        }
        let pos = hands[0]
            .iter()
            .position(|s| {
                !["B035", "D009"].contains(&s.as_str())
                    && cards.definition(s).unwrap().kind == CardKind::MinorImprovement
            })
            .unwrap();
        let displaced = std::mem::replace(&mut hands[0][pos], id.into());
        for h in &mut hands[1..] {
            if let Some(p) = h.iter().position(|s| s == id) {
                h[p] = displaced;
                break;
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(cfg, cards, hands, 0).unwrap()
}
fn step(g: &mut Game, space: Space, detail: Detail) {
    g.apply(Action { space, detail }).unwrap_or_else(|e| {
        panic!(
            "R{} seat {} {space:?}: {e}",
            g.public.round, g.public.active_player
        )
    });
}
fn plain(g: &mut Game, space: Space) {
    step(g, space, Detail::None);
}
fn pacify(g: &mut Game) {
    use Space::*;
    let spaces = [DayLaborer, ReedBank, GrainSeeds, ClayPit, Fishing, Forest];
    let legal = g.legal_spaces();
    let chosen = spaces.into_iter().find(|s| legal.contains(s)).or_else(|| {
        [Lessons, ExtraLessons, MeetingPlace].into_iter().find(|s| {
            legal.contains(s)
                && g.clone()
                    .apply(Action {
                        space: *s,
                        detail: Detail::None,
                    })
                    .is_ok()
        })
    });
    if let Some(s) = chosen {
        plain(g, s);
        return;
    }
    for s in legal {
        if !matches!(s, SheepMarket | Fencing | Forest | MeetingPlace)
            && g.clone()
                .apply(Action {
                    space: s,
                    detail: Detail::None,
                })
                .is_ok()
        {
            plain(g, s);
            return;
        }
    }
    panic!("no inert action")
}
fn to_owner(g: &mut Game, r: u8) {
    while g.public.round < r || g.public.active_player != 0 {
        pacify(g)
    }
    assert_eq!(g.public.round, r);
}
fn buy(g: &mut Game, id: &str) {
    step(
        g,
        Space::MeetingPlace,
        Detail::PlayMinor { card_id: id.into() },
    );
}
fn sheep(g: &mut Game, n: u32) {
    let qty = g.public.animal_accumulations[&Space::SheepMarket];
    let p = g.public.players[0].pastures[0].id;
    assert!(qty >= n, "R{}: qty={qty} requested={n}", g.public.round);
    step(
        g,
        Space::SheepMarket,
        Detail::Animals(AnimalPlan {
            to_pastures: vec![(p, n)],
            ..AnimalPlan::discard_all(Animal::Sheep, qty - n)
        }),
    );
}
fn replay(g: &Game) {
    let save = g.save_json().unwrap();
    let r = Game::load_json(&save).unwrap();
    assert_eq!(r.state_hash(), g.state_hash());
    assert_eq!(r.log.events, g.log.events);
}
fn start(buy_early: bool) -> Game {
    let mut g = game(0);
    for round in 1..=3 {
        to_owner(&mut g, round);
        plain(&mut g, Space::Forest);
        to_owner(&mut g, round);
        if round == 1 && buy_early {
            buy(&mut g, "B035");
        }
        if round == 3 {
            step(
                &mut g,
                Space::Fencing,
                Detail::Fence {
                    pastures: vec![vec![2, 3, 7, 8]],
                },
            );
        }
    }
    to_owner(&mut g, 6);
    assert_eq!(g.public.animal_accumulations[&Space::SheepMarket], 5);
    g
}
fn count(g: &Game) -> u32 {
    g.public.players[0].animal_count(Animal::Sheep)
}
fn points(g: &Game) -> i32 {
    g.public.players[0].animal_acquisition_bonus_points
}
#[test]
fn b035_actual_market_replay() {
    let mut g = start(true);
    to_owner(&mut g, 7);
    sheep(&mut g, 6);
    assert_eq!(count(&g), 6);
    assert_eq!(points(&g), 2);
    replay(&g);
    to_owner(&mut g, 8);
    buy(&mut g, "D009");
    assert!(count(&g) < 6);
    assert_eq!(points(&g), 2);
    replay(&g);
    to_owner(&mut g, 12);
    let qty = 6 - count(&g);
    sheep(&mut g, qty);
    assert_eq!(count(&g), 6);
    assert_eq!(points(&g), 2);
    replay(&g);
}
#[test]
fn b035_actual_breeding_replay() {
    let mut g = start(true);
    sheep(&mut g, 5);
    assert_eq!(points(&g), 0);
    to_owner(&mut g, 8);
    assert_eq!(count(&g), 6);
    assert_eq!(points(&g), 2);
    replay(&g);
}
#[test]
fn b035_actual_purchase_already_met_uses_existing_path() {
    let mut g = start(false);
    to_owner(&mut g, 7);
    sheep(&mut g, 6);
    assert_eq!(points(&g), 0);
    while g.public.active_player != 0 {
        pacify(&mut g)
    }
    buy(&mut g, "B035");
    assert!(count(&g) >= 6);
    assert_eq!(
        points(&g),
        2,
        "existing dispatch awards at ordinary purchase"
    );
    replay(&g);
}
