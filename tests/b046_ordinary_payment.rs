//! B046 must charge one whole alternative in every ordinary play channel.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::legal_action_api::dry_run_work_action;
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy};

const CARD: &str = "B046";
const GROWTH: [Space; 2] = [Space::FamilyGrowthWithRoom, Space::ModestFamilyGrowth];

fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat, "acting seat");
    assert!(
        game.legal_spaces().contains(&space),
        "{space:?} unavailable"
    );
    game.apply(Action { space, detail }).unwrap();
}

fn place(game: &mut Game, seat: usize, space: Space) {
    work(game, seat, space, Detail::None);
}

fn before_payment(space: Space, fund_wood: bool) -> Game {
    let set = card_set_for_game(2, true);
    assert!(set.definition(CARD).is_some(), "ordinary two-player pool");
    let mut hands = vec![vec![CARD.to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(cards.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 80,
            additional_action_space_enabled: space == Space::ModestFamilyGrowth,
        },
        set,
        hands,
        1,
    )
    .unwrap();
    for _ in 1..=2 {
        place(&mut game, 1, Space::Fishing);
        place(&mut game, 0, Space::Forest);
        place(&mut game, 1, Space::DayLaborer);
        place(&mut game, 0, Space::ReedBank);
    }
    place(&mut game, 1, Space::Fishing);
    work(
        &mut game,
        0,
        Space::FarmExpansion,
        Detail::Build {
            rooms: vec![10],
            stables: vec![],
        },
    );
    place(&mut game, 1, Space::DayLaborer);
    place(&mut game, 0, Space::ClayPit);
    place(&mut game, 1, Space::Fishing);
    place(
        &mut game,
        0,
        if fund_wood {
            Space::Forest
        } else {
            Space::GrainSeeds
        },
    );
    place(&mut game, 1, Space::DayLaborer);
    place(&mut game, 0, Space::ClayPit);
    assert_eq!(game.public.round, 5);

    while game.public.round <= 7 {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        if seat == 0 && legal.contains(&space) {
            assert!(!game.will_harvest_after_work());
            let stock = &game.public.players[0].supply;
            assert_eq!(stock.wood >= 3, fund_wood, "{space:?} available");
            assert!(stock.clay >= 2);
            return game;
        }
        let fillers: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[Space::Forest, Space::ReedBank, Space::MeetingPlace]
        };
        let filler = *fillers
            .iter()
            .find(|candidate| legal.contains(candidate))
            .expect("legal setup placement");
        place(&mut game, seat, filler);
    }
    panic!("{space:?} should be available by round 7");
}

fn paid(option: usize) -> Detail {
    Detail::PlayMinorChoice {
        card_id: CARD.into(),
        option,
    }
}

fn assert_paid(before: &Game, after: &Game, space: Space, option: usize) {
    let original = &before.public.players[0];
    let owner = &after.public.players[0];
    let draws = [
        (Good::Wood, if option == 0 { 3 } else { 0 }),
        (Good::Clay, if option == 1 { 2 } else { 0 }),
    ];
    for (good, amount) in draws {
        assert_eq!(owner.supply.get(good), original.supply.get(good) - amount);
    }
    assert_eq!(
        owner.family,
        original.family + u8::from(GROWTH.contains(&space))
    );
    assert_eq!(owner.card_points, original.card_points + 1);
    assert_eq!(
        owner
            .played_cards
            .iter()
            .filter(|id| id.as_str() == CARD)
            .count(),
        1
    );

    let deliveries: Vec<_> = owner
        .round_space_deliveries
        .iter()
        .flat_map(|(&round, entries)| {
            entries
                .iter()
                .filter(|entry| entry.card_id == CARD)
                .map(move |entry| (round, entry.payload))
        })
        .collect();
    let expected = [Good::Food, Good::Food, Good::Food, Good::Food, Good::Stone]
        .into_iter()
        .enumerate()
        .map(|(index, good)| {
            (
                before.public.round + index as u8 + 1,
                RoundSpacePayload::Good { good, amount: 1 },
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(deliveries, expected);
}

#[test]
fn b046_ordinary_spaces_charge_only_the_explicit_branch_and_replay() {
    for space in [
        Space::MeetingPlace,
        Space::MajorImprovement,
        Space::FamilyGrowthWithRoom,
        Space::ModestFamilyGrowth,
    ] {
        let original = before_payment(space, true);
        let bytes = original.save_json().unwrap();
        let no_choice = if GROWTH.contains(&space) {
            Detail::GrowWithMinor {
                card_id: CARD.into(),
            }
        } else {
            Detail::PlayMinor {
                card_id: CARD.into(),
            }
        };
        for bad in [no_choice, paid(2)] {
            let mut rejected = Game::load_json(&bytes).unwrap();
            assert!(rejected.apply(Action { space, detail: bad }).is_err());
            assert_eq!(rejected.save_json().unwrap(), bytes);
        }
        for option in 0..2 {
            let mut played = Game::load_json(&bytes).unwrap();
            work(&mut played, 0, space, paid(option));
            assert_paid(&original, &played, space, option);
            let loaded = Game::load_json(&played.save_json().unwrap()).unwrap();
            assert_paid(&original, &loaded, space, option);
            assert_eq!(loaded.state_hash(), played.state_hash());
            let replayed = Game::replay_with_setup_and_start_player(
                played.config.clone(),
                (*played.card_set).clone(),
                played.log.initial_hands.clone(),
                played.log.initial_start_player_override,
                &played.log.events,
            )
            .unwrap();
            assert_paid(&original, &replayed, space, option);
            assert_eq!(replayed.state_hash(), played.state_hash());
        }
    }
}

#[test]
fn b046_normal_growth_policy_forwards_the_payable_option_without_bonus_inputs() {
    for space in GROWTH {
        for (fund_wood, option) in [(true, 0), (false, 1)] {
            let game = before_payment(space, fund_wood);
            let mut observation = game.observation(0).unwrap();
            // Isolate ordinary hand competition (not prices, rewards or policy values).
            observation.hand.retain(|id| id == CARD);
            let action = CardChoiceDetails.produce(&observation, space).unwrap();
            assert_eq!(
                action.detail,
                paid(option),
                "{space:?} with unmodified B046"
            );
            let validated = dry_run_work_action(&game, &action);
            assert!(validated.legal, "{validated:?}");

            if !fund_wood {
                let mut rejected = game.clone();
                let before = rejected.save_json().unwrap();
                assert!(rejected
                    .apply(Action {
                        space,
                        detail: paid(0),
                    })
                    .is_err());
                assert_eq!(rejected.save_json().unwrap(), before);
            }
            let mut played = game.clone();
            played.apply(action).unwrap();
            assert_paid(&game, &played, space, option);
        }
    }
}
