//! D033 Summer House: the house required to play and the one scored differ.
use agricola_re_ai::cards::{card_set_for_game, end_game_bonus, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::farm_geometry::unused_cells_adjacent_to_house;
use agricola_re_ai::model::{House, Player, Space, Tile};
use agricola_re_ai::score::{score, standings_for_game};
use agricola_re_ai::{Config, Game};

const SUMMER: &str = "D033";

fn dealt(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    hands[0].push(SUMMER.to_string());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != SUMMER);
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

fn play() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: SUMMER.into(),
        },
    }
}

fn refuse(g: &Game) {
    let mut trial = g.clone();
    let before = trial.save_json().unwrap();
    assert_eq!(trial.public.active_player, 0);
    assert!(trial.available_spaces().contains(&Space::MeetingPlace));
    assert!(trial.cards.hands[0].iter().any(|card| card == SUMMER));
    assert!(trial.apply(play()).is_err());
    assert!(trial.save_json().unwrap() == before);
}

fn replay(g: &Game) -> Game {
    let saved = g.save_json().unwrap();
    let resumed = Game::load_json(&saved).unwrap();
    assert_eq!(resumed.state_hash(), g.state_hash());
    assert!(resumed.log.events == g.log.events);
    assert!(resumed.save_json().unwrap() == saved);
    resumed
}

fn next(g: &mut Game) {
    use Space::*;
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

fn redevelop(g: &mut Game) {
    g.apply(Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    })
    .unwrap();
}

#[test]
fn wood_house_payment_then_stone_house_score_in_replayed_games() {
    use Space::*;
    for count in 2..=4 {
        let mut g = dealt(count);
        refuse(&g);
        while !g.public.finished {
            let actor = g.public.active_player;
            if actor != 0 {
                next(&mut g);
                continue;
            }
            let round = g.public.round;
            let placed = g.public.workers_placed[actor];
            match (round, placed) {
                (1..=5, 0) | (8..=10, 0) => {
                    let space = match round {
                        1 => Forest,
                        2 | 3 => ClayPit,
                        4 | 5 => ReedBank,
                        _ => WesternQuarry,
                    };
                    g.apply(Action {
                        space,
                        detail: Detail::None,
                    })
                    .unwrap();
                }
                (1, 1) => {
                    refuse(&g);
                    next(&mut g);
                }
                (8, 1) => {
                    let mut too_late = g.clone();
                    redevelop(&mut too_late);
                    while too_late.public.active_player != 0 {
                        next(&mut too_late);
                    }
                    assert_eq!(too_late.public.players[0].house, House::Clay);
                    assert!(
                        too_late.public.players[0].supply.wood >= 3
                            && too_late.public.players[0].supply.stone >= 1
                    );
                    refuse(&too_late);
                    too_late
                        .apply(Action {
                            space: WesternQuarry,
                            detail: Detail::None,
                        })
                        .unwrap();
                    while too_late.public.active_player != 0 {
                        next(&mut too_late);
                    }
                    redevelop(&mut too_late);
                    while too_late.public.active_player != 0 {
                        next(&mut too_late);
                    }
                    assert_eq!(too_late.public.players[0].house, House::Stone);
                    assert!(
                        too_late.public.players[0].supply.wood >= 3
                            && too_late.public.players[0].supply.stone >= 1
                    );
                    refuse(&too_late);
                    let p = &g.public.players[0];
                    assert_eq!(p.house, House::Wood);
                    let (wood, stone) = (p.supply.wood, p.supply.stone);
                    g.apply(play()).unwrap();
                    g = replay(&g);
                    let p = &g.public.players[0];
                    assert_eq!((p.supply.wood, p.supply.stone), (wood - 3, stone - 1));
                    assert!(p.played_cards.iter().any(|id| id == SUMMER));
                    assert_eq!(end_game_bonus(&g.card_set, agricola_re_ai::score::ScoringInput::new(p, g.cards.hands[p.id].len())), 0);
                }
                (9 | 10, 1) => {
                    redevelop(&mut g);
                    let p = &g.public.players[0];
                    assert_eq!(
                        p.house,
                        if round == 9 {
                            House::Clay
                        } else {
                            House::Stone
                        }
                    );
                    assert_eq!(
                        end_game_bonus(&g.card_set, agricola_re_ai::score::ScoringInput::new(p, g.cards.hands[p.id].len())),
                        if round == 9 { 0 } else { 6 }
                    );
                }
                _ => next(&mut g),
            }
        }
        let last = replay(&g);
        let scores = standings_for_game(&last).unwrap().scores;
        let base = score(&last.public.players[0]);
        assert_eq!(scores[0].categories["card_bonus"], 6);
        assert_eq!(scores[0].categories["unused"], -13);
        assert_eq!(scores[0].total, base.total + 6);
        assert!(scores[1..].iter().all(|s| s.categories["card_bonus"] == 0));
    }
}

#[test]
fn a_shared_neighbor_counts_once_and_diagonals_never_count() {
    let set = card_set_for_game(2, true);
    let mut p = Player::new(0, 0);
    p.played_cards.push(SUMMER.into());
    p.house = House::Stone;
    p.farm[1].tile = Tile::Room;
    // Rooms 0,1,5 touch empty spaces 2,6,10; both 1 and 5 touch 6.
    assert_eq!(unused_cells_adjacent_to_house(&p), vec![2, 6, 10]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 6);
    p.farm[6].stable = true;
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 4);
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 2);
    p.farm[10].tile = Tile::Pasture { id: 1 };
    assert!(unused_cells_adjacent_to_house(&p).is_empty());
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p, 0)), 0);
}
