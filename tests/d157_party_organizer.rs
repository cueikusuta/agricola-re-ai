//! D157 rewards a *new* fifth person, independently of the final family sizes.
#[path = "card_scenarios/harness.rs"]
mod harness;
use agricola_re_ai::action_timing_ops::{apply_granted_action, GrantedTimingAction};
use agricola_re_ai::cards::{card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Crop, Good, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::score::standings_with_cards;
use agricola_re_ai::{Config, Game};
use harness::Scenario;

fn real_game() -> Game {
    let set = card_set_for_game(4, true);
    let mut hands = vec![vec![]; 4];
    hands[1].push("D157".to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "D157");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                cards
                    .by_ref()
                    .take(7 - usize::from(seat == 1 && kind == CardKind::Occupation))
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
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
    let saved = g.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert!(restored.save_json().unwrap() == saved);
    assert_eq!(restored.log.events, g.log.events);
    assert_eq!(restored.public.card_uses_game, g.public.card_uses_game);
    assert_eq!(restored.state_hash(), g.state_hash());
    restored
}

fn pass_time(g: &mut Game) {
    use Space::*;
    let candidates = [
        Hollow,
        Fishing,
        GrainSeeds,
        DayLaborer,
        ClayPit,
        TravelingPlayers,
        Grove,
        Copse,
        ResourceMarket,
        WesternQuarry,
        EasternQuarry,
        ReedBank,
        Forest,
    ];
    let legal = g.legal_spaces();
    let space = candidates.into_iter().find(|s| legal.contains(s)).unwrap();
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn towards_five(play_early: bool) -> Game {
    use Space::*;
    let mut g = real_game();
    // No edits to the board or history: seat 0 gathers materials, builds
    // three rooms and grows twice; seat 1 optionally plays D157.
    while g.public.round < 9 {
        let seat = g.public.active_player;
        let round = g.public.round;
        let pick = match (seat, round, g.public.workers_placed[seat]) {
            (0, 1..=6, 0) => Forest,
            (0, 1..=6, 1) => ReedBank,
            (1, 1, 0) if play_early => Lessons,
            (0, 7, 0) => FarmExpansion,
            (0, 7, 1) | (0, 8, 0) => FamilyGrowthWithRoom,
            _ => {
                pass_time(&mut g);
                continue;
            }
        };
        let detail = match pick {
            Lessons => Detail::PlayOccupation {
                card_id: "D157".into(),
            },
            FarmExpansion => Detail::Build {
                rooms: vec![1, 2, 3],
                stables: vec![],
            },
            _ => Detail::None,
        };
        let before = g.public.players[1].supply.food;
        g.apply(Action {
            space: pick,
            detail,
        })
        .unwrap_or_else(|e| panic!("r{round} seat{seat} {pick:?}: {e}"));
        if pick == FamilyGrowthWithRoom {
            assert_eq!(g.public.players[1].supply.food, before);
            assert!(!g.public.card_uses_game.contains_key("D157"));
        }
    }

    let restored = replay(&g);
    assert_eq!(restored.public.players[0].family, 4);
    restored
}

fn grow(g: &mut Game) {
    g.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(g.public.players[0].family, 5);
}

#[test]
fn legitimate_fifth_person_pays_once_and_survives_save_restore() {
    let mut g = towards_five(true);
    let before = g.public.players[1].supply.food;
    grow(&mut g);
    let restored = replay(&g);
    assert_eq!(restored.public.players[1].family, 2);
    assert_eq!(restored.public.players[1].supply.food, before + 8);
    assert_eq!(restored.public.card_uses_game.get("D157"), Some(&1));
    // A snapshot claiming an unused reward must not survive comparison with
    // the action log. Neither an extra payout nor a new save format is needed.
    g.public.card_uses_game.remove("D157");
    let invalid = g.save_json().unwrap();
    assert!(matches!(Game::load_json(&invalid),Err(e) if e.contains("fifth-person reward")));
}

#[test]
fn playing_after_the_fifth_person_is_not_retroactive() {
    let mut g = towards_five(false);
    let before = g.public.players[1].supply.food;
    grow(&mut g);
    assert_eq!(g.public.active_player, 1);
    assert_eq!(g.public.players[1].supply.food, before);
    g.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D157".into(),
        },
    })
    .unwrap();
    let restored = replay(&g);
    assert!(restored.public.players[1]
        .played_cards
        .iter()
        .any(|c| c == "D157"));
    assert!(restored.public.players[1].supply.food <= before);
    assert!(!restored.public.card_uses_game.contains_key("D157"));
}

#[test]
fn final_worker_pays_before_feeding_in_preview_and_commit() {
    let mut g = towards_five(true);
    while g.public.round < 14 || !g.will_harvest_after_work() {
        pass_time(&mut g);
    }
    assert_eq!(g.public.active_player, 0);
    let before = g.save_json().unwrap();
    let growth = Action {
        space: Space::FamilyGrowthNoRoom,
        detail: Detail::None,
    };
    let forecast = g.preview_harvest(&growth, None).unwrap();
    assert_eq!(
        forecast.players[1].supply.food,
        g.public.players[1].supply.food + 8
    );
    assert_eq!(forecast.card_uses_game.get("D157"), Some(&1));
    assert!(before == g.save_json().unwrap());
    g.apply(growth).unwrap();
    let restored = replay(&g);
    assert_eq!(restored.public.players[0].family, 5);
    // The owner feeds two people from the payout.
    assert_eq!(
        restored.public.players[1].supply.food,
        forecast.players[1].supply.food - 4
    );
    assert_eq!(restored.public.card_uses_game.get("D157"), Some(&1));
}

fn seat_near_five(owner: usize) -> Scenario {
    let mut s = Scenario::new(4);
    s.set_round(9)
        .place_played_card(owner, "D157")
        .set_family(0, 4)
        .set_rooms(0, 5);
    s
}

#[test]
fn other_growth_paths_grant_once_to_a_different_owner() {
    for owner in 0..4 {
        for path in 0..4 {
            let mut s = seat_near_five(owner);
            let food = s.good(owner, Good::Food);
            match path {
                0 => {
                    s.set_round(13)
                        .reveal_round_card(RoundCard::FamilyGrowthNoRoom)
                        .must_apply(Space::FamilyGrowthNoRoom, Detail::None);
                }
                1 => {
                    s.place_played_card(0, "E098")
                        .place_played_card(0, "A021")
                        .set_rooms(0, 4)
                        .set_good(0, Good::Wood, 5)
                        .set_good(0, Good::Reed, 2)
                        .must_apply(
                            Space::FarmExpansion,
                            Detail::Build {
                                rooms: vec![4],
                                stables: vec![],
                            },
                        );
                }
                2 => {
                    // Exercise the ordered-effect hand-off only; B021 has independent
                    // validation limitations and is not the save fixture for this card.
                    s.place_played_card(0, "B021")
                        .set_field(0, 14, None)
                        .set_good(0, Good::Grain, 1)
                        .reveal_round_card(RoundCard::GrainUtilization);
                    s.game
                        .public
                        .card_accumulations
                        .entry(0)
                        .or_default()
                        .entry("B021".into())
                        .or_default()
                        .insert(Good::Food, 1);
                    let detail = Detail::Sow {
                        plantings: vec![Plant {
                            cell: 14,
                            crop: Crop::Grain,
                            extra: false,
                        }],
                        bake: 0,
                    };
                    let Transition::Paused(p) = s
                        .apply_with_decisions(Space::GrainUtilization, detail)
                        .unwrap()
                    else {
                        panic!("expected effect order")
                    };
                    let PendingKind::ChooseTriggerOrder { triggers, .. } = p.kind else {
                        panic!("wrong choice")
                    };
                    assert_eq!(s.good(owner, Good::Food), food);
                    let order = PendingResolution::ChooseTriggerOrder {
                        chosen_order: (0..triggers.len()).collect(),
                    };
                    assert!(matches!(
                        s.resolve_pending(order.clone()).unwrap(),
                        Transition::Completed
                    ));
                    assert!(s.resolve_pending(order).is_err());
                }
                _ => {
                    apply_granted_action(
                        &mut s.game,
                        0,
                        GrantedTimingAction::FamilyGrowthIfRoom,
                        None,
                    )
                    .unwrap();
                }
            }
            assert_eq!(s.game.public.players[0].family, 5);
            // The owner gets neither a retroactive nor a self reward. A021 and
            // B021 separately contribute one food to the growing seat.
            assert_eq!(
                s.good(owner, Good::Food) - food,
                if owner == 0 {
                    u32::from(matches!(path, 1 | 2))
                } else {
                    8
                }
            );
            assert_eq!(
                s.game.public.card_uses_game.contains_key("D157"),
                owner != 0
            );
        }
    }
}

#[test]
fn past_fifths_do_not_consume_the_next_reward_or_allow_a_second_payout() {
    let mut s = Scenario::new(4);
    s.set_round(9)
        .set_family(0, 5)
        .set_family(1, 4)
        .set_rooms(1, 5)
        .set_family(2, 4)
        .set_rooms(2, 5)
        .place_played_card(3, "D157");
    let food = s.good(3, Good::Food);
    for actor in [1, 2] {
        apply_granted_action(
            &mut s.game,
            actor,
            GrantedTimingAction::FamilyGrowthIfRoom,
            None,
        )
        .unwrap();
        assert_eq!(s.game.public.players[actor].family, 5);
        assert_eq!(s.good(3, Good::Food), food + 8);
    }
    assert_eq!(s.game.public.card_uses_game.get("D157"), Some(&1));
}

#[test]
fn payout_failure_is_atomic_and_does_not_consume_the_trigger() {
    let mut s = seat_near_five(1);
    s.set_good(1, Good::Food, u32::MAX);
    let old = s.game.state_hash();
    assert!(apply_granted_action(
        &mut s.game,
        0,
        GrantedTimingAction::FamilyGrowthIfRoom,
        None
    )
    .is_err());
    assert_eq!(s.game.state_hash(), old);
    assert!(s.game.public.card_uses_game.is_empty());
    s.set_good(1, Good::Food, 0);
    s.reveal_round_card(RoundCard::FamilyGrowthWithRoom);
    s.game.card_use_limits.insert("D157".into(), 0);
    let old = s.game.state_hash();
    assert!(s
        .game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None
        })
        .is_err());
    assert_eq!(s.game.state_hash(), old);
    assert!(s.game.public.card_uses_game.is_empty());
}

#[test]
fn scoring_compares_nonholders_and_does_not_replace_other_bonuses() {
    for (owner, rival, expected) in [(4, 4, 0), (5, 4, 3), (4, 5, 0), (5, 5, 0)] {
        let mut s = Scenario::new(4);
        s.set_family(1, owner)
            .set_family(2, rival)
            .place_played_card(1, "D157");
        for extra in [0, 3] {
            if extra > 0 {
                s.place_played_card(1, "E135");
            }
            let result = standings_with_cards(&s.game.public.players, &s.game.card_set);
            let cross = |i: usize| {
                result.scores[i]
                    .categories
                    .get("cross_player_card_bonus")
                    .copied()
                    .unwrap_or(0)
            };
            assert_eq!(cross(1), expected + extra);
            assert_eq!(cross(2), 0);
        }
    }
}

#[test]
fn four_seat_experimental_only() {
    for count in 2..=4 {
        assert_eq!(
            card_set_for_game(count, true).definition("D157").is_some(),
            count == 4
        );
        assert!(card_set_for_game(count, false).definition("D157").is_none());
    }
    let standard = verified_basic_card_set(2).unwrap();
    assert_eq!(standard.definitions.len(), 58);
    assert!(standard.definition("D157").is_none());
}
