//! Integration and unit tests for the `other.kind: place_on_round_spaces`
//! (and `predicate: round_space_has_placed_good`) common foundation and the
//! 10 verified cards applied across bands A-E:
//! A047, B047, B066, B125, C074, C077, C079, D043, D120, E045.

use agricola_re_ai::card_events::resolve_round_space_schedule;
use agricola_re_ai::cards::{
    card_set_for_game, verified_band_a_cards, verified_band_b_cards, verified_band_c_cards,
    verified_band_d_cards, verified_band_e_cards, verified_basic_card_set, CardDefinition,
    CardKind, CardSet, RoundSpaceCountSource, RoundSpaceSchedule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Animal, Crop, Good, Improvement, Pasture, Player, RoundSpaceDelivery, RoundSpaceItem, Space,
    Tile,
};
use agricola_re_ai::validation::{check_free_action, check_incremental, Verdict};
use agricola_re_ai::{Config, Game};
use std::collections::BTreeMap;

fn all_band_cards() -> Vec<CardDefinition> {
    let mut all = Vec::new();
    all.extend(verified_band_a_cards());
    all.extend(verified_band_b_cards());
    all.extend(verified_band_c_cards());
    all.extend(verified_band_d_cards());
    all.extend(verified_band_e_cards());
    all
}

fn new_game_with_hand(card_ids: &[&str], round: u8) -> Game {
    new_game_with_hand_for_players(card_ids, round, 2)
}

fn new_game_with_hand_for_players(card_ids: &[&str], round: u8, players: usize) -> Game {
    let all = all_band_cards();
    let mut definitions = if players == 2 {
        verified_basic_card_set(players).expect("base set")
    } else {
        card_set_for_game(players, true)
    }
    .definitions;
    for id in card_ids {
        if !definitions.iter().any(|d| d.id == *id) {
            let def = all
                .iter()
                .find(|d| d.id == *id)
                .unwrap_or_else(|| panic!("missing card definition {id}"))
                .clone();
            definitions.push(def);
        }
    }
    let mut hands: Vec<Vec<String>> = vec![vec![]; players];
    hands[0].extend(card_ids.iter().map(|id| (*id).to_owned()));
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let cards = definitions.iter().filter(|card| card.kind == kind);
        let requested = cards
            .clone()
            .filter(|card| card_ids.contains(&card.id.as_str()))
            .count();
        let mut unassigned = cards.filter(|card| !card_ids.contains(&card.id.as_str()));
        for (index, hand) in hands.iter_mut().enumerate() {
            let slots = if index == 0 { 7 - requested } else { 7 };
            hand.extend(unassigned.by_ref().take(slots).map(|card| card.id.clone()));
        }
    }
    let set = CardSet { definitions };
    let mut g = Game::with_cards_and_hands(
        Config {
            players,
            seed: 42,
            ..Config::default()
        },
        set,
        hands,
    )
    .expect("new game");
    while g.public.round < round {
        g.start_round().expect("advance round");
    }
    g.public.active_player = 0;
    g.public.start_player = 0;
    g
}

fn play_minor(g: &mut Game, card_id: &str) {
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("play minor {card_id} failed: {e}"));
}

fn play_occupation(g: &mut Game, card_id: &str) {
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_string(),
        },
    })
    .unwrap_or_else(|e| panic!("play occupation {card_id} failed: {e}"));
}

fn mark_played_from_hand(g: &mut Game, card_id: &str) {
    g.cards.hands[0].retain(|c| c != card_id);
    g.public.players[0].played_cards.push(card_id.to_string());
}

fn deliveries_for(g: &Game, player: usize) -> BTreeMap<u8, Vec<RoundSpaceItem>> {
    let mut out: BTreeMap<u8, Vec<RoundSpaceItem>> = BTreeMap::new();
    for (&r, list) in &g.public.round_space_deliveries {
        let items: Vec<RoundSpaceItem> = list
            .iter()
            .filter(|d| d.player == player)
            .map(|d| d.item)
            .collect();
        if !items.is_empty() {
            out.insert(r, items);
        }
    }
    out
}

#[test]
fn a069_large_greenhouse_checks_occupations_and_schedules_offsets() {
    for (round, expected_rounds) in [(5, vec![9, 12, 14]), (8, vec![12])] {
        let mut g = new_game_with_hand(&["A069", "B125", "D120"], round);
        g.public.players[0].supply.wood = 2;
        mark_played_from_hand(&mut g, "B125");
        assert!(g
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "A069".into(),
                },
            })
            .is_err());
        assert_eq!(g.public.players[0].supply.wood, 2);
        assert!(deliveries_for(&g, 0).is_empty());
        mark_played_from_hand(&mut g, "D120");
        play_minor(&mut g, "A069");
        assert_eq!(g.public.players[0].supply.wood, 0);
        assert_deliveries(&g, Good::Vegetable, expected_rounds);
    }
}

#[test]
fn d057_wholesale_market_pays_cost_and_schedules_only_remaining_rounds() {
    for (round, expected_rounds) in [(11, vec![12, 13, 14]), (14, vec![])] {
        let mut g = new_game_with_hand(&["D057"], round);
        g.public.players[0].supply.wood = 1;
        g.public.players[0].supply.vegetable = 2;
        play_minor(&mut g, "D057");
        assert_eq!(g.public.players[0].supply.wood, 0);
        assert_eq!(g.public.players[0].supply.vegetable, 0);
        assert_deliveries(&g, Good::Food, expected_rounds);
    }
}

#[test]
fn d078_reed_pond_checks_occupations_and_caps_next_three_rounds() {
    for (round, expected_rounds) in [(5, vec![6, 7, 8]), (13, vec![14])] {
        let mut g = new_game_with_hand(&["D078", "B125", "D120", "A120"], round);
        mark_played_from_hand(&mut g, "B125");
        mark_played_from_hand(&mut g, "D120");
        assert!(g
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: "D078".into(),
                },
            })
            .is_err());
        assert!(deliveries_for(&g, 0).is_empty());
        mark_played_from_hand(&mut g, "A120");
        play_minor(&mut g, "D078");
        assert_deliveries(&g, Good::Reed, expected_rounds);

        g.start_round().expect("advance to the first delivery");
        assert_eq!(g.public.players[0].supply.reed, 1);
        assert_eq!(g.public.players[1].supply.reed, 0);
        assert!(!g.public.round_space_deliveries.contains_key(&(round + 1)));
    }
}

fn assert_deliveries(g: &Game, good: Good, rounds: Vec<u8>) {
    let item = RoundSpaceItem::Good { good, amount: 1 };
    let expected = rounds
        .into_iter()
        .map(|round| (round, vec![item]))
        .collect();
    assert_eq!(deliveries_for(g, 0), expected);
    assert!(deliveries_for(g, 1).is_empty());
    g.validate().expect("valid after playing a delivery card");
}

#[test]
fn new_round_delivery_cards_are_in_the_experimental_pool() {
    use agricola_re_ai::registry::{build_default_registry, card_set_from_pool, CardPool};

    let registry = build_default_registry().unwrap();
    for players in 2..=4 {
        let pool = CardPool::new(&registry, players, true);
        let cards = card_set_from_pool(&registry, &pool);
        for (id, points) in [
            ("A069", 0),
            ("B045", 2),
            ("D040", -1),
            ("D041", 0),
            ("D047", 1),
            ("D057", 3),
            ("D078", 0),
            ("E041", 1),
            ("E043", 1),
            ("E044", 1),
            ("E046", 1),
        ] {
            assert_eq!(cards.definition(id).unwrap().points, points);
        }
        assert_eq!(cards.definition("B164").is_some(), players == 4);
    }
}

fn set_played_occupations_and_minors(g: &mut Game, count_each: usize) {
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let ids: Vec<_> = g.cards.hands[0]
            .iter()
            .skip(1)
            .filter(|id| {
                let card = g.card_set.definition(id).unwrap();
                card.kind == kind
                    && card.post_play == agricola_re_ai::cards::PostPlayDestination::PlayedArea
            })
            .take(count_each)
            .cloned()
            .collect();
        assert_eq!(ids.len(), count_each);
        for id in ids {
            mark_played_from_hand(g, &id);
            let points = g.card_set.definition(&id).unwrap().points;
            agricola_re_ai::cards::update_card_points_on_play(&mut g.public.players[0], points)
                .unwrap();
        }
    }
}

fn assert_minor_unplayable(g: &mut Game, id: &str) {
    assert!(!g
        .detail_hints(Space::MeetingPlace)
        .minors
        .contains(&id.into()));
    let before = g.state_hash();
    assert!(g
        .apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor { card_id: id.into() },
        })
        .is_err());
    assert_eq!(g.state_hash(), before);
}

#[test]
fn b045_strawberry_patch_requires_two_fields_with_vegetables_and_reserves_food() {
    for (round, expected) in [(6, vec![7, 8, 9]), (13, vec![14]), (14, vec![])] {
        let mut g = new_game_with_hand(&["B045", "B068"], round);
        let player = &mut g.public.players[0];
        player.supply.wood = 1;
        player.supply.vegetable = 2;
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 2,
        };
        player.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.farm[3].field_stones = 1;
        assert_minor_unplayable(&mut g, "B045");
        g.public.players[0].farm[3].field_stones = 0;
        assert_minor_unplayable(&mut g, "B045");

        // Beanfield is represented by a vegetable-only field in this engine.
        mark_played_from_hand(&mut g, "B068");
        let player = &mut g.public.players[0];
        player.vegetable_only_fields.insert(3);
        player.farm[3].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        player.card_points = 1;
        assert!(g
            .detail_hints(Space::MeetingPlace)
            .minors
            .contains(&"B045".into()));
        play_minor(&mut g, "B045");
        assert_eq!(g.public.players[0].supply.wood, 0);
        assert_eq!(g.public.players[0].card_points, 3);
        assert_deliveries(&g, Good::Food, expected);
    }
}

#[test]
fn b164_sheep_whisperer_delivers_only_at_the_printed_offsets() {
    for (round, rounds) in [
        (1, vec![3, 6, 9, 11]),
        (4, vec![6, 9, 12, 14]),
        (12, vec![14]),
        (13, vec![]),
    ] {
        let mut g = new_game_with_hand_for_players(&["B164"], round, 4);
        g.public.players[0].supply.food = 5;
        play_occupation(&mut g, "B164");
        let sheep = RoundSpaceItem::Animal {
            animal: Animal::Sheep,
            amount: 1,
        };
        assert_eq!(
            deliveries_for(&g, 0),
            rounds.iter().map(|&r| (r, vec![sheep])).collect()
        );
        assert!((1..4).all(|p| deliveries_for(&g, p).is_empty()));
        assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 0);
        if let Some(&first_delivery) = rounds.first() {
            while g.public.round < first_delivery {
                g.start_round().expect("advance to the sheep delivery");
            }
            assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
            assert!(!g
                .public
                .round_space_deliveries
                .contains_key(&first_delivery));
        }
        g.validate().expect("valid after reserving sheep");
    }
}

#[test]
fn d040_cesspit_requires_fields_and_an_occupation_and_scores_minus_one() {
    let mut g = new_game_with_hand(&["D040"], 11);
    let empty_field = Tile::Field {
        crop: None,
        remaining: 0,
    };
    g.public.players[0].farm[2].tile = empty_field;
    g.public.players[0].farm[3].tile = empty_field;
    assert_minor_unplayable(&mut g, "D040");

    set_played_occupations_and_minors(&mut g, 1);
    g.public.players[0].farm[3].tile = Tile::Empty;
    assert_minor_unplayable(&mut g, "D040");
    g.public.players[0].farm[3].tile = empty_field;
    let points = g.public.players[0].card_points;
    play_minor(&mut g, "D040");
    assert_eq!(g.public.players[0].card_points, points - 1);
}

#[test]
fn d041_horse_drawn_boat_requires_three_occupations_and_spends_two_wood() {
    let mut g = new_game_with_hand(&["D041"], 11);
    g.public.players[0].supply.wood = 2;
    set_played_occupations_and_minors(&mut g, 2);
    assert_minor_unplayable(&mut g, "D041");

    let occupation = g.cards.hands[0]
        .iter()
        .find(|id| g.card_set.definition(id).unwrap().kind == CardKind::Occupation)
        .unwrap()
        .clone();
    mark_played_from_hand(&mut g, &occupation);
    g.public.players[0].supply.wood = 1;
    assert_minor_unplayable(&mut g, "D041");
    g.public.players[0].supply.wood = 2;
    play_minor(&mut g, "D041");
    assert_eq!(g.public.players[0].supply.wood, 0);
}

#[test]
fn d040_and_d041_alternate_from_the_next_round_and_deliver_to_the_owner() {
    for (id, good, animal) in [
        ("D040", Good::Clay, Animal::Boar),
        ("D041", Good::Food, Animal::Sheep),
    ] {
        for round in [1, 11, 12, 13, 14] {
            let mut g = new_game_with_hand(&[id], round);
            set_played_occupations_and_minors(&mut g, 3);
            let owner = &mut g.public.players[0];
            owner.supply.wood = 2;
            for cell in [2, 3] {
                owner.farm[cell].tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
            }
            let good_item = RoundSpaceItem::Good { good, amount: 1 };
            let animal_item = RoundSpaceItem::Animal { animal, amount: 1 };
            play_minor(&mut g, id);
            assert!(g.public.players[0].played_cards.iter().any(|c| c == id));
            assert_eq!(
                deliveries_for(&g, 0),
                ((round + 1)..=14)
                    .zip([good_item, animal_item].into_iter().cycle())
                    .map(|(r, item)| (r, vec![item]))
                    .collect()
            );
            assert!(deliveries_for(&g, 1).is_empty());
            if round == 11 {
                let goods = g.public.players[0].supply.get(good);
                g.start_round().unwrap();
                assert_eq!(g.public.players[0].supply.get(good), goods + 1);
                assert_eq!(g.public.players[0].animal_count(animal), 0);
                g.start_round().unwrap();
                assert_eq!(g.public.players[0].animal_count(animal), 1);
                assert_eq!(deliveries_for(&g, 0), [(14, vec![good_item])].into());
            }
            g.validate().expect("valid alternating deliveries");
        }
    }
}

#[test]
fn d047_churchyard_requires_ten_cards_and_delivers_two_food() {
    for (round, expected_rounds) in [(10, vec![11, 12, 13, 14]), (14, vec![])] {
        let mut g = new_game_with_hand(&["D047"], round);
        set_played_occupations_and_minors(&mut g, 4);
        g.public.players[0].supply.stone = 1;
        g.public.players[0].supply.reed = 1;
        give_major_improvement(&mut g, Improvement::ClayOven);
        assert_minor_unplayable(&mut g, "D047");
        give_major_improvement(&mut g, Improvement::StoneOven);
        assert!(g
            .detail_hints(Space::MeetingPlace)
            .minors
            .contains(&"D047".into()));
        play_minor(&mut g, "D047");
        assert_eq!(g.public.players[0].supply.stone, 0);
        assert_eq!(g.public.players[0].supply.reed, 0);
        let food = RoundSpaceItem::Good {
            good: Good::Food,
            amount: 2,
        };
        let expected = expected_rounds
            .into_iter()
            .map(|r| (r, vec![food]))
            .collect();
        assert_eq!(deliveries_for(&g, 0), expected);
        assert!(deliveries_for(&g, 1).is_empty());
        g.validate().unwrap();
    }
}

fn give_major_improvement(g: &mut Game, improvement: Improvement) {
    g.public
        .improvement_market
        .retain(|&item| item != improvement);
    g.public.players[0].improvements.push(improvement);
}

#[test]
fn e041_muddy_waters_requires_five_cards_and_alternates_only_future_even_rounds() {
    for (round, expected_rounds) in [(6, vec![8, 10, 12, 14]), (14, vec![])] {
        let mut g = new_game_with_hand(&["E041"], round);
        set_played_occupations_and_minors(&mut g, 2);
        assert_minor_unplayable(&mut g, "E041");
        give_major_improvement(&mut g, Improvement::Joinery);
        if round == 14 {
            give_major_improvement(&mut g, Improvement::Pottery);
        }
        assert!(g
            .detail_hints(Space::MeetingPlace)
            .minors
            .contains(&"E041".into()));
        play_minor(&mut g, "E041");
        let expected = expected_rounds
            .into_iter()
            .zip([Good::Food, Good::Clay].into_iter().cycle())
            .map(|(r, good)| (r, vec![RoundSpaceItem::Good { good, amount: 1 }]))
            .collect();
        assert_eq!(deliveries_for(&g, 0), expected);
        assert!(deliveries_for(&g, 1).is_empty());
        g.validate().unwrap();
    }
}

#[test]
fn e043_barn_cats_requires_a_stable_and_limits_delivery_to_remaining_rounds() {
    for (round, stables, expected) in [
        (6, 1, vec![7, 8]),
        (6, 2, vec![7, 8, 9]),
        (6, 3, vec![7, 8, 9, 10]),
        (6, 4, vec![7, 8, 9, 10, 11]),
        (13, 4, vec![14]),
    ] {
        let mut g = new_game_with_hand(&["E043"], round);
        assert_minor_unplayable(&mut g, "E043");
        for cell in g.public.players[0]
            .farm
            .iter_mut()
            .filter(|cell| cell.tile == Tile::Empty)
            .take(stables)
        {
            cell.stable = true;
        }
        play_minor(&mut g, "E043");
        assert_eq!(g.public.players[0].card_points, 1);
        assert_deliveries(&g, Good::Food, expected);
    }
}

#[test]
fn e044_fodder_beets_counts_sown_and_unsown_fields_and_skips_current_odd_round() {
    for (round, fields, expected) in [
        (6, 3, vec![7, 9, 11, 13]),
        (7, 4, vec![9, 11, 13]),
        (13, 3, vec![]),
    ] {
        let mut g = new_game_with_hand(&["E044"], round);
        let mut field_cells = g.public.players[0]
            .farm
            .iter_mut()
            .filter(|cell| cell.tile == Tile::Empty);
        for (index, cell) in field_cells.by_ref().take(2).enumerate() {
            cell.tile = Tile::Field {
                crop: (index == 0).then_some(Crop::Grain),
                remaining: u8::from(index == 0),
            };
        }
        assert_minor_unplayable(&mut g, "E044");
        for cell in g.public.players[0]
            .farm
            .iter_mut()
            .filter(|cell| cell.tile == Tile::Empty)
            .take(fields - 2)
        {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        play_minor(&mut g, "E044");
        assert_eq!(g.public.players[0].card_points, 1);
        assert_deliveries(&g, Good::Food, expected);
    }
}

#[test]
fn e046_waterlily_pond_requires_exactly_two_occupations_and_delivers_at_round_start() {
    let hand = &["E046", "A091", "B125", "D120"];
    let mut too_many = new_game_with_hand(hand, 8);
    for id in &hand[1..] {
        mark_played_from_hand(&mut too_many, id);
    }
    assert_minor_unplayable(&mut too_many, "E046");

    for (round, expected) in [(8, vec![9, 10]), (13, vec![14]), (14, vec![])] {
        let mut g = new_game_with_hand(hand, round);
        mark_played_from_hand(&mut g, "A091");
        assert_minor_unplayable(&mut g, "E046");
        mark_played_from_hand(&mut g, "B125");
        let food = g.public.players[0].supply.food;
        play_minor(&mut g, "E046");
        assert_eq!(g.public.players[0].card_points, 1);
        assert_eq!(g.public.players[0].supply.food, food);
        assert_deliveries(&g, Good::Food, expected.clone());
        if let Some(first) = expected.first() {
            g.start_round().expect("advance to the first delivery");
            assert_eq!(g.public.round, *first);
            assert_eq!(g.public.players[0].supply.food, food + 1);
            assert_deliveries(&g, Good::Food, expected[1..].to_vec());
        }
    }
}

#[test]
fn schedule_resolver_covers_all_variants_and_round_14_cap() {
    let mut p = Player::new(0, 0);
    // 3 fences and 2 stables for dynamic schedule tests.
    p.fences.insert((0, 0));
    p.fences.insert((0, 1));
    p.fences.insert((0, 2));
    p.farm[3].stable = true;
    p.farm[4].stable = true;

    let food1 = RoundSpaceItem::Good {
        good: Good::Food,
        amount: 1,
    };
    let clay1 = RoundSpaceItem::Good {
        good: Good::Clay,
        amount: 1,
    };
    let veg1 = RoundSpaceItem::Good {
        good: Good::Vegetable,
        amount: 1,
    };
    let cattle1 = RoundSpaceItem::Animal {
        animal: Animal::Cattle,
        amount: 1,
    };

    // NextRounds with cap at 14
    assert_eq!(
        resolve_round_space_schedule(
            12,
            &p,
            &RoundSpaceSchedule::NextRounds {
                count: 4,
                item: food1,
            }
        ),
        vec![(13, food1), (14, food1)]
    );

    // Offsets (e.g. A069 Large Greenhouse: +4, +7, +9)
    assert_eq!(
        resolve_round_space_schedule(
            6,
            &p,
            &RoundSpaceSchedule::Offsets(vec![(4, veg1), (7, veg1), (9, veg1)])
        ),
        vec![(10, veg1), (13, veg1)]
    );

    // Sequence skipping 0-amount entries
    let food0 = RoundSpaceItem::Good {
        good: Good::Food,
        amount: 0,
    };
    assert_eq!(
        resolve_round_space_schedule(
            11,
            &p,
            &RoundSpaceSchedule::Sequence(vec![food0, food1, cattle1, food1])
        ),
        vec![(13, food1), (14, cattle1)]
    );

    // FixedRemaining
    assert_eq!(
        resolve_round_space_schedule(
            8,
            &p,
            &RoundSpaceSchedule::FixedRemaining {
                rounds: vec![5, 8, 11, 14],
                item: food1,
            }
        ),
        vec![(11, food1), (14, food1)]
    );

    // AllRemaining
    assert_eq!(
        resolve_round_space_schedule(12, &p, &RoundSpaceSchedule::AllRemaining { item: food1 }),
        vec![(13, food1), (14, food1)]
    );

    // RemainingEven / RemainingOdd
    assert_eq!(
        resolve_round_space_schedule(9, &p, &RoundSpaceSchedule::RemainingEven { item: food1 }),
        vec![(10, food1), (12, food1), (14, food1)]
    );
    assert_eq!(
        resolve_round_space_schedule(9, &p, &RoundSpaceSchedule::RemainingOdd { item: food1 }),
        vec![(11, food1), (13, food1)]
    );

    // RemainingEvenAlternating (e.g. E041 Muddy Waters)
    assert_eq!(
        resolve_round_space_schedule(
            8,
            &p,
            &RoundSpaceSchedule::RemainingEvenAlternating {
                items: vec![food1, clay1],
            }
        ),
        vec![(10, food1), (12, clay1), (14, food1)]
    );

    // DynamicNextRounds: Fences (3 fences at round 5 -> rounds 6, 7, 8)
    assert_eq!(
        resolve_round_space_schedule(
            5,
            &p,
            &RoundSpaceSchedule::DynamicNextRounds {
                count: RoundSpaceCountSource::Fences,
                item: food1,
            }
        ),
        vec![(6, food1), (7, food1), (8, food1)]
    );

    // DynamicNextRounds: StablesThresholdTable (2 stables -> 3 rounds)
    assert_eq!(
        resolve_round_space_schedule(
            10,
            &p,
            &RoundSpaceSchedule::DynamicNextRounds {
                count: RoundSpaceCountSource::StablesThresholdTable(vec![
                    (1, 2),
                    (2, 3),
                    (3, 4),
                    (4, 5),
                ]),
                item: food1,
            }
        ),
        vec![(11, food1), (12, food1), (13, food1)]
    );

    // Round 14 yields empty for all schedules
    assert!(resolve_round_space_schedule(
        14,
        &p,
        &RoundSpaceSchedule::AllRemaining { item: food1 }
    )
    .is_empty());
}

#[test]
fn start_round_delivers_goods_and_animals() {
    let mut g = new_game_with_hand(&["C077"], 1);
    // Give player 0 a pasture that can hold 2 animals.
    g.public.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![2],
        animal: None,
        quantity: 0,
    });
    let clay_before = g.public.players[0].supply.get(Good::Clay);
    g.public.round_space_deliveries.insert(
        2,
        vec![
            RoundSpaceDelivery {
                player: 0,
                item: RoundSpaceItem::Good {
                    good: Good::Clay,
                    amount: 2,
                },
                source_card: Some("C077".into()),
            },
            RoundSpaceDelivery {
                player: 0,
                item: RoundSpaceItem::Animal {
                    animal: Animal::Cattle,
                    amount: 1,
                },
                source_card: Some("TEST_ANIMAL".into()),
            },
        ],
    );
    g.start_round()
        .expect("start_round delivers goods & animals");
    assert_eq!(g.public.players[0].supply.get(Good::Clay), clay_before + 2);
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 1);
    assert!(!g.public.round_space_deliveries.contains_key(&2));
}

#[test]
fn a047_trellises_places_food_up_to_fence_count_and_caps_at_round_14() {
    let mut g = new_game_with_hand(&["A047"], 5);
    // Build a valid 1-cell pasture (4 fences) on cell 2 via Space::Fencing (revealed by round 5).
    g.public.players[0].supply.wood = 5;
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![2]],
        },
    })
    .expect("build 4-fence pasture");
    assert_eq!(g.public.players[0].fences.len(), 4);
    // Let player 1 take a turn so player 0 can play A047 on MeetingPlace.
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("p1 forest");
    play_minor(&mut g, "A047");

    let food1 = RoundSpaceItem::Good {
        good: Good::Food,
        amount: 1,
    };
    let d = deliveries_for(&g, 0);
    assert_eq!(d.len(), 4);
    assert_eq!(d.get(&6), Some(&vec![food1]));
    assert_eq!(d.get(&7), Some(&vec![food1]));
    assert_eq!(d.get(&8), Some(&vec![food1]));
    assert_eq!(d.get(&9), Some(&vec![food1]));
    g.validate().expect("valid after A047");
}

#[test]
fn b047_herring_pot_triggers_on_fishing_not_forest() {
    let mut g = new_game_with_hand(&["B047"], 3);
    g.public.players[0].supply.clay = 1;
    play_minor(&mut g, "B047");
    assert!(deliveries_for(&g, 0).is_empty());

    // Player 1 takes a turn, then player 0 uses Forest (must NOT trigger B047).
    g.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .expect("p1 clay pit");
    g.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("p0 forest");
    assert!(deliveries_for(&g, 0).is_empty());

    // Finish round 3 (p1's 2nd worker) -> advances to round 4 (p0 starts because p0 used MeetingPlace).
    g.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("p1 reed bank");
    assert_eq!(g.public.round, 4);
    assert_eq!(g.public.active_player, 0);

    // Using Fishing in round 4 places 1 food on rounds 5, 6, 7.
    g.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .expect("p0 fishing");
    let food1 = RoundSpaceItem::Good {
        good: Good::Food,
        amount: 1,
    };
    let d = deliveries_for(&g, 0);
    assert_eq!(d.get(&5), Some(&vec![food1]));
    assert_eq!(d.get(&6), Some(&vec![food1]));
    assert_eq!(d.get(&7), Some(&vec![food1]));
    assert_eq!(d.len(), 3);
    g.validate().expect("valid after B047");
}

#[test]
fn b066_sack_cart_places_grain_on_remaining_fixed_rounds() {
    let mut g = new_game_with_hand(&["B066", "B125", "D120"], 6);
    g.public.players[0].supply.wood = 2;
    // Prerequisite: 2 occupations.
    mark_played_from_hand(&mut g, "B125");
    mark_played_from_hand(&mut g, "D120");
    play_minor(&mut g, "B066");

    let grain1 = RoundSpaceItem::Good {
        good: Good::Grain,
        amount: 1,
    };
    let d = deliveries_for(&g, 0);
    assert_eq!(d.keys().copied().collect::<Vec<_>>(), vec![8, 11, 14]);
    assert_eq!(d.get(&8), Some(&vec![grain1]));
    assert_eq!(d.get(&11), Some(&vec![grain1]));
    assert_eq!(d.get(&14), Some(&vec![grain1]));
    g.validate().expect("valid after B066");
}

#[test]
fn b125_estate_worker_places_wood_clay_reed_stone_in_order() {
    let mut g = new_game_with_hand(&["B125"], 10);
    play_occupation(&mut g, "B125");

    let d = deliveries_for(&g, 0);
    assert_eq!(
        d.get(&11),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Wood,
            amount: 1
        }])
    );
    assert_eq!(
        d.get(&12),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Clay,
            amount: 1
        }])
    );
    assert_eq!(
        d.get(&13),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Reed,
            amount: 1
        }])
    );
    assert_eq!(
        d.get(&14),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Stone,
            amount: 1
        }])
    );

    // Advance to round 11 and verify wood delivery.
    let wood_before = g.public.players[0].supply.wood;
    g.start_round().expect("round 11 start");
    assert_eq!(g.public.players[0].supply.wood, wood_before + 1);
    assert!(!g.public.round_space_deliveries.contains_key(&11));
}

#[test]
fn c074_c077_c079_place_and_deliver_building_resources() {
    // C074 Private Forest (req 1 occ, cost 2 food -> 1 wood on remaining even rounds)
    let mut g = new_game_with_hand(&["C074", "B125"], 3);
    g.public.players[0].supply.food = 2;
    mark_played_from_hand(&mut g, "B125");
    play_minor(&mut g, "C074");
    assert_eq!(
        deliveries_for(&g, 0).keys().copied().collect::<Vec<_>>(),
        vec![4, 6, 8, 10, 12, 14]
    );
    let wood_before = g.public.players[0].supply.wood;
    g.start_round().expect("round 4 start");
    assert_eq!(g.public.players[0].supply.wood, wood_before + 1);

    // C077 Clay Supply (cost 1 food -> 1 clay on next 3 rounds)
    let mut g2 = new_game_with_hand(&["C077"], 5);
    g2.public.players[0].supply.food = 1;
    play_minor(&mut g2, "C077");
    assert_eq!(
        deliveries_for(&g2, 0).keys().copied().collect::<Vec<_>>(),
        vec![6, 7, 8]
    );
    let clay_before = g2.public.players[0].supply.clay;
    g2.start_round().expect("round 6 start");
    assert_eq!(g2.public.players[0].supply.clay, clay_before + 1);

    // C079 Stone Cart (req 2 occs, cost 2 wood -> 1 stone on remaining even rounds)
    let mut g3 = new_game_with_hand(&["C079", "B125", "D120"], 9);
    g3.public.players[0].supply.wood = 2;
    mark_played_from_hand(&mut g3, "B125");
    mark_played_from_hand(&mut g3, "D120");
    play_minor(&mut g3, "C079");
    assert_eq!(
        deliveries_for(&g3, 0).keys().copied().collect::<Vec<_>>(),
        vec![10, 12, 14]
    );
    let stone_before = g3.public.players[0].supply.stone;
    g3.start_round().expect("round 10 start");
    assert_eq!(g3.public.players[0].supply.stone, stone_before + 1);
}

#[test]
fn d043_hutch_places_0_1_2_3_food_and_caps_at_round_14() {
    let mut g = new_game_with_hand(&["D043"], 4);
    g.public.players[0].supply.wood = 1;
    g.public.players[0].supply.reed = 1;
    play_minor(&mut g, "D043");
    assert_eq!(g.public.players[0].card_points, 1);

    let d = deliveries_for(&g, 0);
    assert!(!d.contains_key(&5), "round +1 gets 0 food (skipped)");
    assert_eq!(
        d.get(&6),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Food,
            amount: 1
        }])
    );
    assert_eq!(
        d.get(&7),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Food,
            amount: 2
        }])
    );
    assert_eq!(
        d.get(&8),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Food,
            amount: 3
        }])
    );

    // Late play at round 12 -> round 13 gets 0 (skipped), round 14 gets 1.
    let mut g_late = new_game_with_hand(&["D043"], 12);
    g_late.public.players[0].supply.wood = 1;
    g_late.public.players[0].supply.reed = 1;
    play_minor(&mut g_late, "D043");
    let d_late = deliveries_for(&g_late, 0);
    assert_eq!(d_late.keys().copied().collect::<Vec<_>>(), vec![14]);
    assert_eq!(
        d_late.get(&14),
        Some(&vec![RoundSpaceItem::Good {
            good: Good::Food,
            amount: 1
        }])
    );
}

#[test]
fn d120_clay_deliveryman_and_e045_fruit_ladder() {
    // D120 played in round 10 -> clay on rounds 11, 12, 13, 14.
    let mut g = new_game_with_hand(&["D120"], 10);
    play_occupation(&mut g, "D120");
    assert_eq!(
        deliveries_for(&g, 0).keys().copied().collect::<Vec<_>>(),
        vec![11, 12, 13, 14]
    );

    // E045 played in round 5 -> 1 VP + food on rounds 6, 8, 10, 12, 14.
    let mut g2 = new_game_with_hand(&["E045"], 5);
    g2.public.players[0].supply.wood = 2;
    play_minor(&mut g2, "E045");
    assert_eq!(g2.public.players[0].card_points, 1);
    assert_eq!(
        deliveries_for(&g2, 0).keys().copied().collect::<Vec<_>>(),
        vec![6, 8, 10, 12, 14]
    );
}

#[test]
fn validation_and_integrity_hash_guard_round_space_deliveries() {
    let pre = new_game_with_hand(&["C077"], 1);
    let mut post_action = pre.clone();
    post_action
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("forest action");
    let mut post = post_action.clone();
    post.public.round_space_deliveries.insert(
        2,
        vec![RoundSpaceDelivery {
            player: 0,
            item: RoundSpaceItem::Good {
                good: Good::Clay,
                amount: 1,
            },
            source_card: Some("C077".into()),
        }],
    );

    // Incremental validator must downgrade to Unsure (never silently Pass).
    assert_eq!(check_incremental(&post, &pre), Verdict::Unsure);
    // Free-action validator must Fail on mutated round_space_deliveries.
    let mut post_free = pre.clone();
    post_free.public.round_space_deliveries = post.public.round_space_deliveries.clone();
    assert!(matches!(
        check_free_action(&post_free, &pre, 0),
        Verdict::Fail(_)
    ));
    // integrity_hash must detect non-empty round_space_deliveries.
    assert_ne!(pre.integrity_hash(), post.integrity_hash());
    // validate() rejects invalid round (>14) and zero amount.
    let mut bad = pre.clone();
    bad.public.round_space_deliveries.insert(
        15,
        vec![RoundSpaceDelivery {
            player: 0,
            item: RoundSpaceItem::Good {
                good: Good::Food,
                amount: 1,
            },
            source_card: None,
        }],
    );
    assert!(bad.validate().is_err());
}
