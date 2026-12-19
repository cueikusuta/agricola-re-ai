//! Partial #2312: normal main-pile collections only; no registration.
//! A paid test card exercises the marker loader and definite trigger.
//! Other receipt sources are deliberately excluded from this candidate.
use agricola_re_ai::card_stack::{CardStackKey, CardStackMode, CardStackToken};
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

const ID: &str = "Z2312";
const MATERIALS: [Good; 4] = [Good::Wood, Good::Clay, Good::Reed, Good::Stone];
fn paid_hub_setup() -> (Game, CardStackKey) {
    let materials = MATERIALS;
    let mut cards = card_set_for_game(4, true);
    assert!(cards.definition("C081").is_none());
    cards.definitions.push(CardDefinition {
        id: ID.into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Clay, 1)],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumGood {
                    good: Good::Reed,
                    amount: 1,
                },
            },
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumGood {
                    good: Good::Stone,
                    amount: 1,
                },
            },
            CardEffect::CardMultisetLoad {
                goods: materials.into_iter().map(|good| (good, 2)).collect(),
                on_base_take: vec![
                    (Good::Wood, 5),
                    (Good::Clay, 4),
                    (Good::Reed, 3),
                    (Good::Stone, 3),
                ],
            },
        ],
    });
    let mut hands = vec![vec![ID.into()], vec![], vec![], Vec::<String>::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut definitions = cards
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != ID);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if kind == CardKind::MinorImprovement && seat == 0 {
                6
            } else {
                7
            };
            hand.extend(definitions.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            ..Config::default()
        },
        cards,
        hands,
        0,
    )
    .unwrap();
    let buy = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor { card_id: ID.into() },
    };
    let before = game.save_json().unwrap();
    assert!(game.apply(buy.clone()).is_err());
    assert_eq!(game.save_json().unwrap(), before);

    for space in [
        Space::Forest,
        Space::Fishing,
        Space::DayLaborer,
        Space::Grove,
        Space::ClayPit,
        Space::Hollow,
        Space::ReedBank,
        Space::TravelingPlayers,
    ] {
        game.apply(work(space)).unwrap();
    }
    assert!(game.public.players[0].supply.wood >= 1);
    assert!(game.public.players[0].supply.clay >= 1);
    let before = game.save_json().unwrap();
    assert!(!game
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|card| card == ID));
    assert!(game.apply(buy.clone()).is_err());
    assert_eq!(game.save_json().unwrap(), before);
    for space in [
        Space::ResourceMarket,
        Space::Fishing,
        Space::DayLaborer,
        Space::Grove,
    ] {
        game.apply(work(space)).unwrap();
    }
    let before = game.public.players[0].supply.clone();
    assert!(before.reed >= 1 && before.stone >= 1);
    assert!(game
        .detail_hints(Space::MeetingPlace)
        .minors
        .iter()
        .any(|card| card == ID));
    game.apply(buy).unwrap();
    let key = CardStackKey {
        player: 0,
        card_id: ID.into(),
    };
    let pile = game.public.card_stacks.get(&key).unwrap();
    assert_eq!(pile.mode, CardStackMode::Multiset);
    for good in materials {
        assert_eq!(pile.count(&CardStackToken::Good(good)), 2);
        let payment = u32::from(matches!(good, Good::Wood | Good::Clay));
        assert_eq!(
            game.public.players[0].supply.get(good),
            before.get(good) - payment
        );
    }
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    (game, key)
}

#[test]
fn c081_normal_purchase_and_owner_other_player_wood_depletion() {
    let (mut game, key) = paid_hub_setup();
    let wood_token = CardStackToken::Good(Good::Wood);
    let wood_pile = |game: &Game| {
        game.public
            .card_stacks
            .get(&key)
            .unwrap()
            .count(&wood_token)
    };
    let before_wood = game.public.players[0].supply.wood;
    assert_eq!(game.public.accumulations[&Space::Forest], 3);
    game.apply(work(Space::Forest)).unwrap(); // opponent takes only 3
    assert_eq!(wood_pile(&game), 2);
    assert_eq!(game.public.players[0].supply.wood, before_wood);
    for (round, actor, markers_after) in [(4, 0, 1), (6, 1, 0), (8, 1, 0)] {
        while game.public.round < round || game.public.active_player != actor {
            assert!(game.public.round <= round);
            let available = game.available_spaces();
            let space = [
                Space::Fishing,
                Space::DayLaborer,
                Space::ClayPit,
                Space::ReedBank,
                Space::Grove,
                Space::Hollow,
                Space::TravelingPlayers,
                Space::ResourceMarket,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .unwrap();
            game.apply(work(space)).unwrap();
        }
        assert_eq!(game.public.accumulations[&Space::Forest], 6);
        let previous_wood = game.public.players[0].supply.wood;
        let previous_markers = wood_pile(&game);
        game.apply(work(Space::Forest)).unwrap();
        assert_eq!(wood_pile(&game), markers_after);
        assert_eq!(
            game.public.players[0].supply.wood,
            previous_wood + if actor == 0 { 6 } else { 0 } + previous_markers - markers_after
        );
    }
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

#[test]
fn c081_exact_threshold_in_all_four_normal_accumulations() {
    let (mut game, key) = paid_hub_setup();
    let targets = [
        (Space::Copse, Good::Wood, 5),
        (Space::ClayPit, Good::Clay, 4),
        (Space::ReedBank, Good::Reed, 3),
        (Space::WesternQuarry, Good::Stone, 3),
    ];
    let mut done = [false; 4];
    while done.contains(&false) {
        assert!(game.public.round <= 9, "exact natural pile not reached");
        let available = game.available_spaces();
        if let Some((i, (space, good, count))) =
            targets
                .iter()
                .copied()
                .enumerate()
                .find(|(i, (space, _, count))| {
                    !done[*i]
                        && available.contains(space)
                        && game.public.accumulations.get(space) == Some(count)
                })
        {
            let card_before: Vec<_> = MATERIALS
                .into_iter()
                .map(|g| {
                    game.public
                        .card_stacks
                        .get(&key)
                        .unwrap()
                        .count(&CardStackToken::Good(g))
                })
                .collect();
            let actor = game.public.active_player;
            let owner_before = game.public.players[0].supply.get(good);
            let actor_before = game.public.players[actor].supply.get(good);
            game.apply(work(space)).unwrap();
            assert_eq!(
                game.public.players[0].supply.get(good),
                owner_before + 1 + if actor == 0 { count } else { 0 }
            );
            if actor != 0 {
                assert_eq!(
                    game.public.players[actor].supply.get(good),
                    actor_before + count
                );
            }
            for (offset, g) in MATERIALS.into_iter().enumerate() {
                let markers = game
                    .public
                    .card_stacks
                    .get(&key)
                    .unwrap()
                    .count(&CardStackToken::Good(g));
                assert_eq!(markers, card_before[offset] - u32::from(g == good));
            }
            done[i] = true;
        } else {
            let space = [
                Space::Forest,
                Space::Grove,
                Space::Hollow,
                Space::Fishing,
                Space::DayLaborer,
                Space::TravelingPlayers,
                Space::ResourceMarket,
                Space::GrainSeeds,
                Space::MeetingPlace,
            ]
            .into_iter()
            .find(|space| available.contains(space))
            .unwrap();
            game.apply(work(space)).unwrap();
        }
    }
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}
