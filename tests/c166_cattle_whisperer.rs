use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, RoundSpacePayload, Space};
use agricola_re_ai::{Config, Game};

fn game() -> Game {
    let set = card_set_for_game(4, true);
    let card = set.definition("C166").unwrap();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    let mut hands = vec![vec![]; 4];
    hands[0].push("C166".to_string());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut source = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C166");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(source.by_ref().take(n).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 166,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn advance(g: &mut Game, to: u8) {
    let filler = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::TravelingPlayers,
        Space::ResourceMarket,
    ];
    for _ in 0..128 {
        if g.public.round == to {
            return;
        }
        let found = filler
            .iter()
            .copied()
            .find(|s| g.available_spaces().contains(s))
            .unwrap();
        g.apply(Action {
            space: found,
            detail: Detail::None,
        })
        .unwrap();
    }
    panic!("round {to} not reached");
}

fn play(g: &mut Game) {
    assert_eq!(g.public.active_player, 0);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C166".to_owned(),
        },
    })
    .unwrap();
}

fn schedule(g: &Game) -> Vec<u8> {
    let owner = &g.public.players[0];
    owner
        .round_space_deliveries
        .iter()
        .filter_map(|(&round, deliveries)| {
            let cattle = deliveries
                .iter()
                .filter(|d| d.card_id == "C166")
                .collect::<Vec<_>>();
            if cattle.is_empty() {
                return None;
            }
            assert_eq!(cattle.len(), 1);
            assert_eq!(
                cattle[0].payload,
                RoundSpacePayload::Animal {
                    animal: Animal::Cattle,
                    amount: 1
                }
            );
            assert!(cattle[0].action.is_none());
            Some(round)
        })
        .collect()
}

fn replay(g: &Game) -> Game {
    let bytes = g.save_json().unwrap();
    let restored = Game::load_json(&bytes).unwrap();
    assert_eq!(restored.save_json().unwrap(), bytes);
    restored
}

#[test]
fn cattle_whisperer_places_only_valid_future_cattle_markers() {
    for seats in [2, 3] {
        assert!(card_set_for_game(seats, true).definition("C166").is_none());
    }
    assert!(card_set_for_game(4, false).definition("C166").is_none());
    for (round, expected) in [
        (1, vec![6, 9]),
        (6, vec![11, 14]),
        (9, vec![14]),
        (10, vec![]),
    ] {
        let mut g = game();
        advance(&mut g, round);
        play(&mut g);
        assert_eq!(schedule(&g), expected);
        assert!(g
            .public
            .players
            .iter()
            .all(|p| p.animal_count(Animal::Cattle) == 0));
        replay(&g);
    }
}

#[test]
fn cattle_whisperer_collects_for_only_the_owner_at_each_scheduled_start() {
    let mut g = game();
    play(&mut g);
    advance(&mut g, 5);
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 0);
    advance(&mut g, 6);
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 1);
    assert_eq!(schedule(&g), vec![9]);
    let g = replay(&g);
    for housed in [false, true] {
        let mut branch = g.clone();
        if housed {
            branch
                .apply(Action {
                    space: Space::FarmExpansion,
                    detail: Detail::Build {
                        rooms: vec![],
                        stables: vec![14],
                    },
                })
                .unwrap();
        }
        advance(&mut branch, 9);
        assert_eq!(
            branch.public.players[0].animal_count(Animal::Cattle),
            if housed { 2 } else { 1 }
        );
        assert!(branch.public.players[1..]
            .iter()
            .all(|p| p.animal_count(Animal::Cattle) == 0));
        assert!(schedule(&branch).is_empty());
        replay(&branch);
    }
}
