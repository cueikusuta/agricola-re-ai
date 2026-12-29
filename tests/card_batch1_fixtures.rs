//! E2E fixtures for the batch-1 browser acceptance tests
//! (`tests/e2e/card-batch1-web.test.cjs`).
//!
//! Each fixture is a real engine save written by the production constructors;
//! the browser test loads it through `/api/load` and performs the card play and
//! trigger through the rendered UI. The test only does work when
//! `AGRICOLA_BATCH1_FIXTURE_DIR` is set so the normal Rust test run stays a
//! no-op.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use agricola_re_ai::cards::{card_set_for_game, CardDefinition, CardKind, PostPlayDestination};
use agricola_re_ai::model::{Config, Game, Good, Improvement, RoundCard, Space, Tile};

const FIXTURE_OCC: &str = "FIXTURE_OCC";
const FIXTURE_OCC2: &str = "FIXTURE_OCC2";

fn playable(players: usize, seed: u64, featured: &[&str]) -> Game {
    let mut set = card_set_for_game(players, true);
    for id in [FIXTURE_OCC, FIXTURE_OCC2] {
        if set.definitions.iter().any(|card| card.id == id) {
            continue;
        }
        set.definitions.push(CardDefinition {
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
            use_limit: None,
        });
    }
    let mut hands = vec![Vec::new(); players];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let is_kind = |id: &str| {
            set.definition(id)
                .map(|card| card.kind == kind)
                .unwrap_or(false)
        };
        let chosen: Vec<String> = featured
            .iter()
            .filter(|id| is_kind(id))
            .map(|id| (*id).to_owned())
            .collect();
        let mut rest: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !chosen.iter().any(|id| id == &card.id))
            .map(|card| card.id.clone())
            .collect();
        hands[0].extend(chosen);
        let mut next = 0;
        for seat in 0..players {
            while hands[seat].iter().filter(|id| is_kind(id)).count() < 7 {
                hands[seat].push(rest[next].clone());
                next += 1;
            }
        }
    }
    let config = Config {
        players,
        seed,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
        .expect("fixture game must construct");
    game.public.start_player = 0;
    game.public.active_player = 0;
    game.public.work_quota = (0..players)
        .map(|seat| if seat == 0 { 2 } else { 0 })
        .collect();
    game.public.workers_placed = vec![0; players];
    game
}

fn mark_played(game: &mut Game, id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|card| card != id);
    }
    game.cards.undealt.retain(|card| card != id);
    if !game.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == id)
    {
        game.public.players[0].played_cards.push(id.to_owned());
    }
}

fn set_revealed(game: &mut Game, wanted: &[RoundCard]) {
    let mut revealed = wanted.to_vec();
    let mut deck: Vec<RoundCard> = Vec::new();
    for card in game.hidden_round_deck.drain(..) {
        if !wanted.contains(&card) {
            deck.push(card);
        }
    }
    for old in game.public.revealed.drain(..) {
        if !wanted.contains(&old) && !deck.contains(&old) {
            deck.push(old);
        }
    }
    while revealed.len() + deck.len() < 14 {
        let missing = RoundCard::ALL
            .into_iter()
            .find(|card| !revealed.contains(card) && !deck.contains(card))
            .expect("round deck holds 14 distinct cards");
        deck.push(missing);
    }
    game.public.revealed = revealed;
    game.hidden_round_deck = deck;
    game.public.round = game.public.revealed.len() as u8;
}

fn set_supply(game: &mut Game, pairs: &[(Good, u32)]) {
    let supply = &mut game.public.players[0].supply;
    supply.wood = 0;
    supply.clay = 0;
    supply.reed = 0;
    supply.stone = 0;
    supply.grain = 0;
    supply.vegetable = 0;
    supply.food = 0;
    for (good, amount) in pairs {
        supply.set(*good, *amount);
    }
}

fn write_fixture(dir: &Path, name: &str, game: &Game) {
    fs::write(
        dir.join(format!("{name}.json")),
        game.save_json().expect("fixture save"),
    )
    .expect("fixture written");
}

#[test]
fn generate_card_batch1_fixtures() {
    let Ok(dir) = std::env::var("AGRICOLA_BATCH1_FIXTURE_DIR") else {
        return;
    };
    let dir = Path::new(&dir);

    // B048: play for 2 wood, then trigger a wood accumulation space.
    {
        let mut game = playable(4, 4801, &["B048"]);
        mark_played(&mut game, FIXTURE_OCC);
        set_supply(&mut game, &[(Good::Wood, 4), (Good::Stone, 1)]);
        write_fixture(dir, "b048_wood", &game);
    }
    // B048: pay 1 stone, then use the Western Quarry (stone accumulation).
    {
        let mut game = playable(4, 4802, &["B048"]);
        mark_played(&mut game, FIXTURE_OCC);
        set_revealed(&mut game, &[RoundCard::WesternQuarry]);
        game.public.accumulations.insert(Space::WesternQuarry, 1);
        set_supply(&mut game, &[(Good::Stone, 1)]);
        write_fixture(dir, "b048_stone", &game);
    }
    // B055: two played occupations satisfy the prerequisite.
    {
        let mut game = playable(4, 4803, &["B055"]);
        mark_played(&mut game, FIXTURE_OCC);
        mark_played(&mut game, FIXTURE_OCC2);
        set_supply(&mut game, &[]);
        write_fixture(dir, "b055", &game);
    }
    // B124: Fencing is revealed and 4 wood lets the owner fence one pasture.
    {
        let mut game = playable(4, 4804, &[]);
        mark_played(&mut game, "B124");
        set_revealed(&mut game, &[RoundCard::Fencing]);
        set_supply(&mut game, &[(Good::Wood, 4)]);
        write_fixture(dir, "b124", &game);
    }
    // B130: a sown field, 4 wood, 1 food and both sibling spaces available.
    {
        let mut game = playable(4, 4805, &[]);
        mark_played(&mut game, "B130");
        set_revealed(
            &mut game,
            &[RoundCard::GrainUtilization, RoundCard::Fencing],
        );
        game.public.players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        set_supply(
            &mut game,
            &[(Good::Wood, 4), (Good::Food, 2), (Good::Grain, 1)],
        );
        write_fixture(dir, "b130", &game);
    }
    // B162: play then take wood from the Forest and Grove.
    {
        let mut game = playable(4, 4806, &[]);
        mark_played(&mut game, "B162");
        set_supply(&mut game, &[]);
        write_fixture(dir, "b162", &game);
    }
    // C061: a Fireplace is owned and two grain are ready to bake.
    {
        let mut game = playable(4, 4807, &[]);
        mark_played(&mut game, "C061");
        game.public
            .improvement_market
            .retain(|improvement| *improvement != Improvement::Fireplace2);
        game.public.players[0]
            .improvements
            .push(Improvement::Fireplace2);
        set_revealed(&mut game, &[RoundCard::GrainUtilization]);
        set_supply(&mut game, &[(Good::Grain, 2)]);
        write_fixture(dir, "c061", &game);
    }
    // C068: one occupation is already played; another waits in hand.
    {
        let mut game = playable(4, 4808, &["C068", FIXTURE_OCC2]);
        mark_played(&mut game, FIXTURE_OCC);
        set_supply(&mut game, &[(Good::Wood, 2), (Good::Food, 2)]);
        write_fixture(dir, "c068", &game);
    }
    // C120: one food pays for playing the occupation.
    {
        let mut game = playable(4, 4809, &["C120"]);
        set_supply(&mut game, &[(Good::Food, 1)]);
        write_fixture(dir, "c120", &game);
    }
    // D100: five fields reach the 4-point fields maximum before playing D100.
    {
        let mut game = playable(4, 4810, &["D100"]);
        for cell in [1usize, 2, 3, 4, 6] {
            game.public.players[0].farm[cell].tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        set_supply(&mut game, &[]);
        write_fixture(dir, "d100", &game);
    }
    // D108: round 4 with one placement left, so one action opens the harvest.
    {
        let mut game = playable(4, 4811, &[]);
        mark_played(&mut game, "D108");
        set_revealed(
            &mut game,
            &[
                RoundCard::MajorImprovement,
                RoundCard::Fencing,
                RoundCard::GrainUtilization,
                RoundCard::SheepMarket,
            ],
        );
        set_supply(&mut game, &[(Good::Stone, 1), (Good::Food, 6)]);
        game.public.workers_placed[0] = 1;
        game.public.used.insert(Space::DayLaborer);
        game.public.used_by_player = vec![
            BTreeSet::from([Space::DayLaborer]),
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
        ];
        write_fixture(dir, "d108", &game);
    }
    // D146: taking 4 forest wood triggers the extra wood and food.
    {
        let mut game = playable(4, 4812, &[]);
        mark_played(&mut game, "D146");
        game.public.accumulations.insert(Space::Forest, 4);
        set_supply(&mut game, &[]);
        write_fixture(dir, "d146", &game);
    }
    // D165: the owner already occupies Lessons above the Sheep Market.
    {
        let mut game = playable(4, 4813, &[]);
        mark_played(&mut game, "D165");
        set_revealed(&mut game, &[RoundCard::SheepMarket]);
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        game.public.workers_placed[0] = 1;
        game.public.used.insert(Space::Lessons);
        game.public.used_by_player = vec![
            BTreeSet::from([Space::Lessons]),
            BTreeSet::new(),
            BTreeSet::new(),
            BTreeSet::new(),
        ];
        write_fixture(dir, "d165", &game);
    }
    // E045: played in round 5 schedules food on rounds 6, 8, 10, 12, 14.
    {
        let mut game = playable(4, 4814, &["E045"]);
        set_revealed(
            &mut game,
            &[
                RoundCard::MajorImprovement,
                RoundCard::Fencing,
                RoundCard::GrainUtilization,
                RoundCard::SheepMarket,
                RoundCard::FamilyGrowthWithRoom,
            ],
        );
        set_supply(&mut game, &[(Good::Wood, 2)]);
        write_fixture(dir, "e045", &game);
    }
    // E056: round 1 with food on the card; the owner is last in turn order
    // when the next work phase begins (start player 1 in a 4-player game).
    {
        let mut game = playable(4, 4815, &[]);
        mark_played(&mut game, "E056");
        game.public
            .card_accumulations
            .entry(0)
            .or_default()
            .entry("E056".to_owned())
            .or_default()
            .insert(Good::Food, 4);
        game.public.start_player = 1;
        game.public.active_player = 0;
        set_supply(&mut game, &[]);
        write_fixture(dir, "e056", &game);
    }
    // E114: 2 wood builds the first stable (grain).
    {
        let mut game = playable(4, 4816, &[]);
        mark_played(&mut game, "E114");
        set_supply(&mut game, &[(Good::Wood, 2)]);
        write_fixture(dir, "e114", &game);
    }
}
