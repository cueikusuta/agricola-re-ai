//! B044's printed wood/clay choice is also required on ordinary growth.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::legal_action_api::dry_run_work_action;
use agricola_re_ai::model::{Config, Game, Good, RoundSpacePayload, Space};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy};

fn work(game: &mut Game, seat: usize, space: Space, detail: Detail) {
    assert_eq!(game.public.active_player, seat);
    assert!(
        game.legal_spaces().contains(&space),
        "{space:?} is unavailable"
    );
    game.apply(Action { space, detail }).unwrap();
}

fn place(game: &mut Game, seat: usize, space: Space) {
    work(game, seat, space, Detail::None);
}

fn before_growth(space: Space) -> Game {
    let set = card_set_for_game(2, true);
    assert!(set.definition("B044").is_some());
    let mut hands = vec![vec!["B044".to_owned()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "B044");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let pinned = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(cards.by_ref().take(7 - pinned).map(|card| card.id.clone()));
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
    place(&mut game, 0, Space::ClayPit);
    place(&mut game, 1, Space::DayLaborer);
    place(&mut game, 0, Space::GrainSeeds);
    assert_eq!(game.public.round, 5);

    while game.public.round <= 7 {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        if seat == 0 && legal.contains(&space) {
            assert!(!game.will_harvest_after_work());
            return game;
        }
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[Space::MeetingPlace, Space::Forest, Space::ReedBank]
        };
        let filler = *preferred
            .iter()
            .find(|candidate| legal.contains(candidate))
            .expect("legal setup placement");
        place(&mut game, seat, filler);
    }
    panic!("growth should be available by round 7");
}

#[test]
fn b044_growth_requires_and_charges_the_selected_material_before_scheduling() {
    for space in [Space::FamilyGrowthWithRoom, Space::ModestFamilyGrowth] {
        let original = before_growth(space);
        let owner = &original.public.players[0];
        assert!(owner.supply.wood >= 1 && owner.supply.clay >= 1);
        let saved = original.save_json().unwrap();

        for detail in [
            Detail::GrowWithMinor {
                card_id: "B044".into(),
            },
            Detail::PlayMinorChoice {
                card_id: "B044".into(),
                option: 2,
            },
        ] {
            let mut rejected = Game::load_json(&saved).unwrap();
            assert!(rejected.apply(Action { space, detail }).is_err());
            assert_eq!(rejected.save_json().unwrap(), saved);
        }
        for (option, material) in [(0, Good::Wood), (1, Good::Clay)] {
            let mut paid = Game::load_json(&saved).unwrap();
            work(
                &mut paid,
                0,
                space,
                Detail::PlayMinorChoice {
                    card_id: "B044".into(),
                    option,
                },
            );
            let after = &paid.public.players[0];
            assert_eq!(after.family, owner.family + 1);
            assert!(after.played_cards.iter().any(|id| id == "B044"));
            for good in [Good::Wood, Good::Clay] {
                assert_eq!(
                    after.supply.get(good),
                    owner.supply.get(good) - u32::from(material == good)
                );
            }
            let marks: Vec<_> = after
                .round_space_deliveries
                .iter()
                .flat_map(|(&round, deliveries)| {
                    deliveries
                        .iter()
                        .filter(|delivery| delivery.card_id == "B044")
                        .map(move |delivery| (round, delivery.payload))
                })
                .collect();
            assert_eq!(
                marks,
                [3, 4].map(|offset| (
                    original.public.round + offset,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 2,
                    },
                ))
            );
            let restored = Game::load_json(&paid.save_json().unwrap()).unwrap();
            assert_eq!(restored.state_hash(), paid.state_hash());
            assert_eq!(
                restored.public.players[0].round_space_deliveries,
                after.round_space_deliveries
            );
        }
    }
}

#[test]
fn b044_growth_policy_only_forwards_an_explicit_choice_when_it_selects_the_card() {
    let space = Space::ModestFamilyGrowth;
    let game = before_growth(space);
    let mut observation = game.observation(0).unwrap();
    // Keep only the relevant card in this policy input. In the real standard
    // position, B044's projected score is below the play threshold.
    observation.hand.retain(|id| id == "B044");
    let policy = CardChoiceDetails;
    assert!(matches!(
        policy.produce(&observation, space).unwrap().detail,
        Detail::None
    ));

    // B044 scores 7 for its scheduled food, minus 3 for its payment.
    // Two B075-style wood credits still fall below the threshold (10);
    // a third credit reaches 13, without changing policy priorities.
    let workshop = observation
        .card_definitions
        .iter()
        .find(|card| card.id == "B075")
        .expect("standard Wood Workshop definition")
        .clone();
    for index in 0..3 {
        let mut credit = workshop.clone();
        credit.id = format!("B044_TEST_WOOD_CREDIT_{index}");
        observation.public.players[0]
            .played_cards
            .push(credit.id.clone());
        observation.card_definitions.push(credit);
        if index == 1 {
            assert!(matches!(
                policy.produce(&observation, space).unwrap().detail,
                Detail::None
            ));
        }
    }
    let chosen = policy.produce(&observation, space).unwrap();
    assert!(
        matches!(
            &chosen.detail,
            Detail::PlayMinorChoice { card_id, option: 0 } if card_id == "B044"
        ),
        "unexpected policy detail: {:?}",
        chosen.detail
    );
    // The selected tender is also legal in the underlying ordinary game:
    // its real stock already contains the cost without the synthetic credits.
    let validated = dry_run_work_action(&game, &chosen);
    assert!(validated.legal, "{validated:?}");
}
