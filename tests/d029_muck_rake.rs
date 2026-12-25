//! D029: the animal in a stable and the number of qualifying stables both matter.
use agricola_re_ai::cards::{card_set_for_game, end_game_bonus, CardKind};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail};
use agricola_re_ai::model::{Animal, Player, Space, Tile};
use agricola_re_ai::score::{score, standings_for_game};
use agricola_re_ai::{Config, Game};

const RAKE: &str = "D029";

fn dealt(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    hands[0].push(RAKE.to_string());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != RAKE);
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement))
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 2,
            ..Default::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn replay(g: &Game) -> Game {
    let save = g.save_json().unwrap();
    let copy = Game::load_json(&save).unwrap();
    assert_eq!(copy.state_hash(), g.state_hash());
    assert!(copy.log.events == g.log.events);
    assert!(copy.save_json().unwrap() == save);
    copy
}

#[test]
fn paid_minor_stable_and_sheep_score_once_and_replay() {
    use Space::*;
    for count in 2..=4 {
        let mut g = dealt(count);
        let play = || Action {
            space: MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: RAKE.into(),
            },
        };
        assert_eq!(g.public.players[0].supply.wood, 0);
        let before = g.save_json().unwrap();
        assert!(g.apply(play()).is_err());
        assert!(g.save_json().unwrap() == before);
        let mut housed = false;
        while !g.public.finished {
            if g.public.active_player == 0 {
                match (g.public.round, g.public.workers_placed[0]) {
                    (1, 0) => {
                        g.apply(Action {
                            space: Forest,
                            detail: Detail::None,
                        })
                        .unwrap();
                        continue;
                    }
                    (1, 1) => {
                        let wood = g.public.players[0].supply.wood;
                        g.apply(play()).unwrap();
                        let p = &g.public.players[0];
                        assert_eq!(p.supply.wood, wood - 1);
                        assert!(p.played_cards.iter().any(|c| c == RAKE));
                        assert_eq!(end_game_bonus(&g.card_set, agricola_re_ai::score::ScoringInput::new(p, g.cards.hands[p.id].len())), 0);
                        continue;
                    }
                    (2, 0) => {
                        g.apply(Action {
                            space: FarmExpansion,
                            detail: Detail::Build {
                                rooms: vec![],
                                stables: vec![14],
                            },
                        })
                        .unwrap();
                        g = replay(&g);
                        assert_eq!(end_game_bonus(&g.card_set, agricola_re_ai::score::ScoringInput::new(&g.public.players[0], g.cards.hands[0].len())), 0);
                        continue;
                    }
                    _ if !housed && g.available_spaces().contains(&SheepMarket) => {
                        let n = g.public.animal_accumulations[&SheepMarket];
                        g.apply(Action {
                            space: SheepMarket,
                            detail: Detail::Animals(AnimalPlan {
                                animal: Animal::Sheep,
                                to_stables: vec![14],
                                to_pastures: vec![],
                                to_cards: vec![],
                                pet: false,
                                cook: 0,
                                discard: n - 1,
                            }),
                        })
                        .unwrap();
                        g = replay(&g);
                        assert_eq!(end_game_bonus(&g.card_set, agricola_re_ai::score::ScoringInput::new(&g.public.players[0], g.cards.hands[0].len())), 1);
                        housed = true;
                        continue;
                    }
                    _ => {}
                }
            }
            let legal = g.legal_spaces();
            let space = [
                Fishing,
                DayLaborer,
                GrainSeeds,
                Hollow,
                TravelingPlayers,
                Grove,
                Copse,
                Forest,
                ClayPit,
                ReedBank,
                EasternQuarry,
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
        assert!(housed);
        let done = replay(&g);
        let scores = standings_for_game(&done).unwrap().scores;
        assert_eq!(scores[0].categories["card_bonus"], 1);
        assert_eq!(scores[0].total, score(&done.public.players[0]).total + 1);
        assert!(scores[1..].iter().all(|s| s.categories["card_bonus"] == 0));
    }
}

#[test]
fn count_singletons_per_species_not_per_stable_or_animal() {
    use agricola_re_ai::model::{pasture_border, validate_player_state, Pasture};
    use Animal::*;
    let set = card_set_for_game(2, true);
    let mut p = Player::new(0, 2);
    p.pet = Some(Sheep);
    for (i, animal) in [(1, Sheep), (2, Boar), (3, Cattle)] {
        p.farm[i].stable = true;
        p.farm[i].stable_animal = Some(animal);
    }
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 0);
    p.played_cards.push(RAKE.into());
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 3);
    p.farm[4].stable = true;
    p.farm[4].stable_animal = Some(Sheep);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 2);
    // A larger capacity is not an animal. Only actual extra occupants matter.
    p.unfenced_stable_bonus = 1;
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 2);
    p.farm[4].stable_extra = 1;
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 3);
    p.farm[1].stable_extra = 1;
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 2);
    // Enclosing the boar's stable moves the animal into the pasture.
    p.farm[2].stable_animal = None;
    p.farm[2].tile = Tile::Pasture { id: 1 };
    p.fences.extend(pasture_border(&[2]));
    p.pastures.push(Pasture {
        id: 1,
        cells: vec![2],
        animal: Some(Boar),
        quantity: 1,
    });
    validate_player_state(&[2], &[0], 0, &p).unwrap();
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 1);
    p.farm[3].stable_animal = None;
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 0);
}
