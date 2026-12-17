use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundSpacePayload, Space};

fn dealt(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    hands[0].push("C044".into());
    if players == 4 {
        hands[0].push("B164".into());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !["B164", "C044"].contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let extra = seat == 0 && (kind == CardKind::MinorImprovement || players == 4);
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(extra))
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 1811,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn shelf(g: &Game, card_id: &str) -> Vec<(u8, RoundSpacePayload)> {
    g.public.players[0]
        .round_space_deliveries
        .iter()
        .flat_map(|(round, deliveries)| {
            deliveries
                .iter()
                .filter(|d| d.card_id == card_id)
                .map(move |item| (*round, item.payload))
        })
        .collect()
}

fn fill(g: &mut Game) {
    use Space::*;
    let legal = g.legal_spaces();
    let space = [
        Fishing,
        DayLaborer,
        Grove,
        Copse,
        Forest,
        ClayPit,
        ReedBank,
        GrainSeeds,
        Hollow,
        TravelingPlayers,
        EasternQuarry,
        WesternQuarry,
        VegetableSeeds,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .unwrap();
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn play_b164(g: &mut Game) {
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B164".into(),
        },
    })
    .unwrap();
}

#[test]
fn four_person_sheep_are_placed_at_the_printed_offsets_and_taken_by_owner() {
    for n in 2..=3 {
        assert!(card_set_for_game(n, true).definition("B164").is_none());
    }
    let mut g = dealt(4);
    play_b164(&mut g);
    let sheep = RoundSpacePayload::Animal {
        animal: Animal::Sheep,
        amount: 1,
    };
    assert_eq!(shelf(&g, "B164"), [3, 6, 9, 11].map(|round| (round, sheep)));
    while g.public.round < 3 {
        fill(&mut g);
    }
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
    for p in &g.public.players[1..] {
        assert_eq!(p.animal_count(Animal::Sheep), 0);
    }
    assert_eq!(shelf(&g, "B164"), [6, 9, 11].map(|round| (round, sheep)));
    let save = g.save_json().unwrap();
    assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);

    let mut late = dealt(4);
    while late.public.round < 10 {
        fill(&mut late);
    }
    play_b164(&mut late);
    assert_eq!(shelf(&late, "B164"), vec![(12, sheep)]);
}

fn coop(space: Space, option: usize) -> Action {
    Action {
        space,
        detail: Detail::PlayMinorChoice {
            card_id: "C044".into(),
            option,
        },
    }
}

#[test]
fn chicken_coop_accepts_either_full_payment_but_never_partial_or_mixed() {
    for players in 2..=4 {
        for option in 0..2 {
            let mut g = dealt(players);
            let p = &mut g.public.players[0];
            p.supply.set(Good::Wood, 2);
            p.supply.set(Good::Clay, 2);
            p.supply.set(Good::Reed, 1);
            let mut no_reed = g.clone();
            no_reed.public.players[0].supply.set(Good::Reed, 0);
            let before = no_reed.state_hash();
            assert!(no_reed.apply(coop(Space::MeetingPlace, option)).is_err());
            assert_eq!(no_reed.state_hash(), before);
            let mut mixed = g.clone();
            mixed.public.players[0].supply.set(Good::Wood, 1);
            mixed.public.players[0].supply.set(Good::Clay, 1);
            assert!(mixed.apply(coop(Space::MeetingPlace, option)).is_err());
            g.apply(coop(Space::MeetingPlace, option)).unwrap();
            let p = &g.public.players[0];
            assert_eq!(
                (p.supply.reed, p.supply.wood, p.supply.clay, p.card_points),
                if option == 0 {
                    (0, 0, 2, 1)
                } else {
                    (0, 2, 0, 1)
                }
            );
            assert_eq!(
                shelf(&g, "C044"),
                (2..=9)
                    .map(|round| (
                        round,
                        RoundSpacePayload::Good {
                            good: Good::Food,
                            amount: 1
                        }
                    ))
                    .collect::<Vec<_>>()
            );
        }
    }
}

fn take(g: &mut Game, space: Space) {
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn next_other(g: &mut Game) {
    while g.public.active_player != 0 {
        fill(g);
    }
}

fn coop_with_growth() -> Game {
    let mut g = dealt(2);
    for _ in 1..=2 {
        take(&mut g, Space::Forest);
        next_other(&mut g);
        take(&mut g, Space::ReedBank);
        next_other(&mut g);
    }
    g.apply(Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![1],
            stables: vec![],
        },
    })
    .unwrap();
    next_other(&mut g);
    take(&mut g, Space::ReedBank);
    next_other(&mut g);
    take(&mut g, Space::Forest);
    next_other(&mut g);
    take(&mut g, Space::ClayPit);
    next_other(&mut g);
    while !g.available_spaces().contains(&Space::FamilyGrowthWithRoom) {
        assert!(g.public.round <= 7);
        fill(&mut g);
        next_other(&mut g);
    }
    g
}

#[test]
fn growth_has_the_same_paid_choice_and_cannot_bypass_the_two_resources() {
    let base = coop_with_growth();
    let saved = base.save_json().unwrap();
    let receipt_round = base.public.round + 1;
    let mut no_card = base.clone();
    take(&mut no_card, Space::FamilyGrowthWithRoom);
    while no_card.public.round < receipt_round {
        fill(&mut no_card);
    }
    let mut no_payment = Game::load_json(&saved).unwrap();
    assert!(no_payment
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::GrowWithMinor {
                card_id: "C044".into()
            }
        })
        .is_err());
    assert_eq!(no_payment.save_json().unwrap(), saved);
    for option in 0..2 {
        let mut g = Game::load_json(&saved).unwrap();
        let before = g.public.players[0].supply.clone();
        g.apply(coop(Space::FamilyGrowthWithRoom, option)).unwrap();
        let p = &g.public.players[0];
        assert_eq!(p.family, 3);
        assert_eq!(p.supply.reed, before.reed - 1);
        assert_eq!(p.supply.wood, before.wood - if option == 0 { 2 } else { 0 });
        assert_eq!(p.supply.clay, before.clay - if option == 1 { 2 } else { 0 });
        let after = g.save_json().unwrap();
        assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
        let mut resumed = Game::load_json(&after).unwrap();
        while resumed.public.round < receipt_round {
            fill(&mut resumed);
        }
        assert_eq!(
            resumed.public.players[0].supply.food,
            no_card.public.players[0].supply.food + 1
        );
        assert_eq!(
            resumed.public.players[1].supply.food,
            no_card.public.players[1].supply.food
        );
        assert!(!shelf(&resumed, "C044")
            .iter()
            .any(|(round, _)| *round == receipt_round));
    }
}
