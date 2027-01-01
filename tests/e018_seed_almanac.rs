//! E018: offer a paid field only after a later minor has actually left the hand.
//! Real worker actions and experimental definitions; only the dedicated
//! reservation test adds a synthetic minor to grant two plays on round six.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Good, Improvement, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
    Space::*,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::sow_hooks::valid_plow_sites_for_player;
use agricola_re_ai::{Config, Game};

const E: &str = "E018";
const GR: &str = "fixture-r6-grant-minor";

fn minor(id: &str) -> Action {
    Action {
        space: MeetingPlace,
        detail: Detail::PlayMinor { card_id: id.into() },
    }
}

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn occ(id: &str) -> Action {
    Action {
        space: Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}

fn replay(g: &Game) {
    let s = g.save_json().unwrap();
    let h = Game::load_json(&s).unwrap();
    assert_eq!(g.state_hash(), h.state_hash());
    assert!(g.log.events == h.log.events);
    assert!(s == h.save_json().unwrap());
}

fn act(g: &mut Game, a: Action) {
    if let Err(e) = g.apply(a.clone()) {
        panic!(
            "{:?} r{} s{} {:?} {e}",
            a,
            g.public.round,
            g.public.active_player,
            g.public.players[g.public.active_player].supply
        );
    }
}

fn advance(g: &mut Game) {
    for _ in 0..3 {
        if g.public.active_player == 0 || g.pending.is_some() {
            return;
        }
        if g.public.players.len() == 4
            && g.public.round == 1
            && g.public.active_player == 1
            && g.public.players[1].played_cards.is_empty()
        {
            act(
                g,
                Action {
                    space: ExtraLessons,
                    detail: Detail::PlayOccupation {
                        card_id: "B159".into(),
                    },
                },
            );
            continue;
        }
        let choices: &[Space] = if g.public.players.len() < 4 {
            &[GrainSeeds, ClayPit, Grove, Hollow, TravelingPlayers, Copse]
        } else {
            &[
                Grove,
                Hollow,
                TravelingPlayers,
                Forest,
                DayLaborer,
                Copse,
                ClayPit,
                ReedBank,
                GrainSeeds,
            ]
        };
        let space = choices
            .iter()
            .copied()
            .find(|s| g.available_spaces().contains(s))
            .unwrap();
        act(g, take(space));
    }
}

fn turn(g: &mut Game, a: Action) {
    assert_eq!(g.public.active_player, 0);
    act(g, a);
    advance(g);
}

fn start(players: usize, reservations: bool) -> Game {
    start_with_minor(players, reservations, None)
}

fn start_with_minor(players: usize, reservations: bool, extra_minor: Option<&str>) -> Game {
    let mut set = card_set_for_game(players, true);
    assert!(set.definition(E).is_some());
    if reservations {
        set.definitions.push(CardDefinition {
            id: GR.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1, 1]),
                payloads: vec![RoundSpacePayload::Marker],
                action: Some(RoundSpaceAction::ChooseAction {
                    options: vec![RoundSpaceGrantedAction::MinorImprovement],
                }),
                from_supply: false,
            }],
        });
    }
    let deal = |kind, wanted: &[&str]| {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.id.clone())
            .collect();
        for (i, id) in wanted.iter().enumerate() {
            let j = ids.iter().position(|s| s == id).expect(id);
            ids.swap(i, j);
        }
        ids
    };
    let (os, ms) = if players == 4 {
        let mut minors = vec![E, "D002", "D003", "A002", "B003", "D066"];
        if reservations {
            minors.push(GR);
        } else if let Some(id) = extra_minor {
            minors.push(id);
        }
        (
            deal(
                CardKind::Occupation,
                &[
                    "D152", "D143", "D164", "E107", "D141", "D144", "E117", "B159",
                ],
            ),
            deal(CardKind::MinorImprovement, &minors),
        )
    } else {
        (
            deal(CardKind::Occupation, &["E098", "C098", "A114", "E107"]),
            deal(CardKind::MinorImprovement, &[E, "D066"]),
        )
    };
    let hands = (0..players)
        .map(|s| {
            let i = 7 * s;
            os[i..i + 7].iter().chain(&ms[i..i + 7]).cloned().collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            additional_action_space_enabled: players == 2,
            seed: 2,
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn setup(reservations: bool) -> Game {
    setup_with_minor(reservations, None)
}

fn setup_with_minor(reservations: bool, extra_minor: Option<&str>) -> Game {
    let mut g = start_with_minor(4, reservations, extra_minor);
    for a in [
        occ("D152"),
        take(ReedBank),
        occ("D143"),
        Action {
            space: Farmland,
            detail: Detail::Plow { cell: 14 },
        },
        occ("D164"),
        take(Fishing),
    ] {
        turn(&mut g, a);
    }
    let before = g.save_json().unwrap();
    assert!(g.apply(minor(E)).is_err());
    assert!(before == g.save_json().unwrap());
    turn(&mut g, occ("E107"));
    assert!(matches!(
        g.apply_with_decisions(minor(E)).unwrap(),
        Transition::Completed
    ));
    advance(&mut g);
    assert_eq!(g.public.round, 5);
    g
}

fn expect_offer(g: &Game, t: &Transition, space: Space, id: &str) -> usize {
    let Transition::Paused(p) = t else {
        panic!("{id} expected E018: {t:?}")
    };
    assert_eq!(g.pending.as_ref().unwrap(), p.as_ref());
    assert_eq!(p.player, 0);
    assert_eq!(p.context["minor"], id);
    let PendingKind::PlowFields {
        source_card,
        amount: 1,
        once_per_game: false,
        trigger_space,
        cost: Some((Good::Food, 1)),
        valid_sites,
    } = &p.kind
    else {
        panic!("not E018 after {id} : {p:?}")
    };
    assert_eq!(source_card, E);
    assert_eq!(*trigger_space, space);
    assert_eq!(
        *valid_sites,
        valid_plow_sites_for_player(&g.public.players[0])
    );
    assert!(!valid_sites.is_empty());
    valid_sites.len()
}

fn verify_choice(g: &Game, t: &Transition, space: Space, id: &str) {
    let n = expect_offer(g, t, space, id);
    let mut h = g.clone();
    let s0 = h.save_json().unwrap();
    for wrong in [
        PendingResolution::PlowFields {
            site_indices: vec![n],
        },
        PendingResolution::PlowFields {
            site_indices: vec![0, 0],
        },
        PendingResolution::Renovate { confirmed: true },
    ] {
        assert!(h.resolve_pending_and_resume(wrong).is_err());
        assert!(s0 == h.save_json().unwrap());
    }
    if matches!(id, "D002" | "D003" | "B003") {
        assert!(g.cards.hands[1].iter().any(|x| x == id));
        assert!(!g.public.players[0].played_cards.iter().any(|x| x == id));
    }
    let restored = Game::load_json(&s0).unwrap();
    assert!(restored.save_json().unwrap() == s0);
    for accept in [false, true] {
        let mut h = restored.clone();
        let s = h
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: if accept { vec![n - 1] } else { vec![] },
            })
            .unwrap();
        assert!(matches!(s, Transition::Completed));
        assert!(h.pending.is_none());
        assert_eq!(
            h.public.players[0].supply.food + accept as u32,
            g.public.players[0].supply.food
        );
        assert_eq!(
            h.public.players[0].farm_fields(),
            g.public.players[0].farm_fields() + accept as usize
        );
        assert_eq!(
            h.public.players[1].supply.food,
            g.public.players[1].supply.food + accept as u32
        );
        if matches!(id, "D002" | "D003" | "B003") {
            assert!(h.cards.hands[1].iter().any(|x| x == id));
            assert!(!h.public.players[0].played_cards.iter().any(|x| x == id));
        }
        replay(&h);
    }
}

#[test]
fn experimental_minors_only() {
    let basic = agricola_re_ai::cards::verified_basic_card_set(2).unwrap();
    assert!(basic.definition(E).is_none());
    for n in 2..=4 {
        assert!(card_set_for_game(n, false).definition(E).is_none());
        let pool = card_set_for_game(n, true);
        assert_eq!(pool.definitions.iter().filter(|c| c.id == E).count(), 1);
        let card = pool.definition(E).unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Reed, 1)]);
        assert_eq!(card.points, 0);
    }
}

#[test]
fn family_growth() {
    let mut g = setup(false);
    turn(&mut g, take(Forest));
    turn(&mut g, take(ReedBank));
    turn(&mut g, take(Forest));
    let room = (0..15)
        .map(|i| Action {
            space: FarmExpansion,
            detail: Detail::Build {
                rooms: vec![i],
                stables: vec![],
            },
        })
        .find(|a| g.validate_action(a).is_ok())
        .expect("legal room");
    turn(&mut g, room);
    assert_eq!(g.public.round, 7);
    assert!(g.public.players[0].rooms() >= 3);
    let a = Action {
        space: FamilyGrowthWithRoom,
        detail: Detail::GrowWithMinor {
            card_id: "D066".into(),
        },
    };
    let old = g.public.players[0].family;
    let t = g.apply_with_decisions(a).unwrap();
    assert_eq!(old + 1, g.public.players[0].family);
    verify_choice(&g, &t, FamilyGrowthWithRoom, "D066");
}

#[test]
fn no_food() {
    let mut g = setup(false);
    turn(&mut g, minor("A002"));
    assert_eq!(g.public.players[0].supply.food, 1);
    let a = Action {
        space: MajorImprovement,
        detail: minor("D002").detail,
    };
    let t = g.apply_with_decisions(a).unwrap();
    assert!(matches!(t, Transition::Completed), "{t:?}");
    assert_eq!(g.public.players[0].supply.food, 0);
    assert!(g.cards.hands[1].iter().any(|x| x == "D002"));
    replay(&g);
}

#[test]
fn opponents_minor_does_not_charge_the_owner() {
    let mut g = setup(false);
    let a = Action {
        space: MajorImprovement,
        detail: minor("D003").detail,
    };
    let t = g.apply_with_decisions(a).unwrap();
    verify_choice(&g, &t, MajorImprovement, "D003");
    g.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![],
    })
    .unwrap();
    assert_eq!(g.public.active_player, 1);
    let s = g.public.players[0].clone();
    assert!(matches!(
        g.apply_with_decisions(minor("D003")).unwrap(),
        Transition::Completed
    ));
    assert_eq!(g.public.players[0], s);
    assert!(g.cards.hands[2].iter().any(|x| x == "D003"));
    replay(&g);
}

#[test]
fn last_worker_preview() {
    let mut g = setup(false);
    turn(&mut g, take(Fishing));
    turn(&mut g, take(ReedBank));
    turn(&mut g, take(ClayPit));
    for s in [
        GrainSeeds,
        MeetingPlace,
        Forest,
        DayLaborer,
        Grove,
        Hollow,
        TravelingPlayers,
        Fishing,
        Forest,
        DayLaborer,
        Copse,
    ] {
        act(&mut g, take(s));
    }
    assert_eq!((g.public.round, g.public.active_player), (7, 0));
    assert!(g.will_harvest_after_work());
    let a = minor("D066");
    let before = g.save_json().unwrap();
    let p = g.preview_harvest(&a, None).unwrap();
    assert!(g.save_json().unwrap() == before);
    assert_eq!(
        p.players[0].farm_fields(),
        g.public.players[0].farm_fields() + 1
    );
    // E107 credits the first food at the second field, offsetting the payment before feeding.
    assert!(p.players[0].played_cards.iter().any(|id| id == "E107"));
    assert_eq!(p.players[0].supply.food, g.public.players[0].supply.food);
    assert_eq!(
        p.players[1].supply.food,
        g.public.players[1].supply.food + 1
    );
    let mut h = g.clone();
    act(&mut h, a.clone());
    let t = g.apply_with_decisions(a).unwrap();
    expect_offer(&g, &t, MeetingPlace, "D066");
    assert!(matches!(
        g.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: vec![0]
        })
        .unwrap(),
        Transition::Completed
    ));
    assert_eq!(g.public.round, 8);
    assert_eq!(
        g.public.players[0].supply.food + 4,
        p.players[0].supply.food
    );
    assert_eq!(g.state_hash(), h.state_hash());
    assert!(h.save_json().unwrap() == g.save_json().unwrap());
    replay(&g);
}

#[test]
fn pay_or_decline_after_immediate_and_deferred_minors() {
    let base = setup(false);
    for id in ["D003", "D002", "A002", "D066", "B003"] {
        let mut g = base.clone();
        if id == "D003" {
            turn(&mut g, take(GrainSeeds));
        }
        if id == "D002" {
            turn(&mut g, take(ClayPit));
            turn(&mut g, take(ReedBank));
        }
        let mut t = g
            .apply_with_decisions(minor(id))
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        if id == "B003" {
            assert!(
                matches!(&t, Transition::Paused(p) if matches!(&p.kind, PendingKind::Custom { source_card, .. } if source_card == "B003"))
            );
            t = g
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"type": "b003_moonshine", "choice": "pass"}),
                })
                .unwrap();
        }
        if matches!(id, "D002" | "D003") {
            let Transition::Paused(p) = t else {
                panic!("expected prior pause {id}")
            };
            for yes in [false, true] {
                let answer = match &p.kind {
                    PendingKind::Renovate { .. } => PendingResolution::Renovate { confirmed: yes },
                    PendingKind::FurrowsSow { options } => PendingResolution::FurrowsSow {
                        planting: if yes { Some(options[0].clone()) } else { None },
                    },
                    _ => panic!("unexpected {p:?}"),
                };
                let mut a = Game::load_json(&g.save_json().unwrap()).unwrap();
                let t = a.resolve_pending_and_resume(answer).unwrap();
                verify_choice(&a, &t, MeetingPlace, id);
            }
        } else {
            verify_choice(&g, &t, MeetingPlace, id);
        }
    }
}

#[test]
fn buying_a_major_gives_no_offer() {
    let mut g = setup(false);
    turn(&mut g, take(ClayPit));
    let major = Action {
        space: MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    };
    let before = g.public.players[0].supply.food;
    assert!(matches!(
        g.apply_with_decisions(major).unwrap(),
        Transition::Completed
    ));
    assert_eq!(before, g.public.players[0].supply.food);
    replay(&g);
}

#[test]
fn full_farm() {
    let mut g = setup(false);
    turn(&mut g, minor("A002"));
    assert_eq!(g.public.players[0].farm_fields(), 3);
    for round in 5..=14 {
        assert_eq!(g.public.round, round);
        if (6..=13).contains(&round) {
            turn(&mut g, take(Fishing));
        }
        let cell = valid_plow_sites_for_player(&g.public.players[0])[0];
        turn(
            &mut g,
            Action {
                space: Farmland,
                detail: Detail::Plow { cell },
            },
        );
    }
    assert_eq!(g.public.players[0].farm_fields(), 13);
    assert!(valid_plow_sites_for_player(&g.public.players[0]).is_empty());
    let f = g.public.players[0].supply.food;
    assert!(f > 1);
    assert!(matches!(
        g.apply_with_decisions(minor("D066")).unwrap(),
        Transition::Completed
    ));
    assert_eq!(g.public.players[0].supply.food, f);
    replay(&g);
}

fn reserve(g: &mut Game) {
    let a = minor(GR);
    let t = g.apply_with_decisions(a).unwrap();
    expect_offer(g, &t, MeetingPlace, GR);
    g.resolve_pending_and_resume(PendingResolution::PlowFields {
        site_indices: vec![],
    })
    .unwrap();
    advance(g);
    act(g, take(GrainSeeds));
    act(g, take(Forest));
    act(g, take(DayLaborer));
    assert!(matches!(
        g.apply_with_decisions(take(Copse)).unwrap(),
        Transition::Paused(_)
    ));
    assert!(
        matches!(&g.pending.as_ref().unwrap().kind,PendingKind::RoundSpace{entries,..} if entries.len()==2)
    );
}

#[test]
fn reservation_queue_with_travelling_cards() {
    let mut g = setup(true);
    reserve(&mut g);
    replay(&g);
    let initial = g.save_json().unwrap();
    let invalid = PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(minor("A000").detail),
    };
    assert!(g.resolve_pending_and_resume(invalid).is_err());
    assert!(g.save_json().unwrap() == initial);
    let rs = |id: &str| PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(minor(id).detail),
    };
    let pay = |yes: bool| PendingResolution::PlowFields {
        site_indices: if yes { vec![0] } else { vec![] },
    };
    for first in ["B003", "D003", "D002"] {
        let mut h = Game::load_json(&initial).unwrap();
        let mut t = h.resolve_pending_and_resume(rs(first)).unwrap();
        if first == "B003"
            && matches!(&t, Transition::Paused(p) if matches!(&p.kind, PendingKind::Custom { source_card, .. } if source_card == "B003"))
        {
            t = h
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"type": "b003_moonshine", "choice": "pass"}),
                })
                .unwrap();
        }
        expect_offer(&h, &t, MajorImprovement, first);
        assert!(h.cards.hands[1].iter().any(|x| x == first));
        assert!(!h.public.players[0].played_cards.iter().any(|x| x == first));
        let id = h.pending.as_ref().unwrap().id;
        let after = h.save_json().unwrap();
        assert!(h.resolve_pending_and_resume(rs("D066")).is_err());
        assert!(h.save_json().unwrap() == after);
        let t = h.resolve_pending_and_resume(pay(true)).unwrap();
        assert!(
            matches!(&t,Transition::Paused(p) if matches!(&p.kind,PendingKind::RoundSpace{entries,..} if entries.len()==1)&&p.id>id)
        );
        replay(&h);
        let t = h.resolve_pending_and_resume(rs("D066")).unwrap();
        expect_offer(&h, &t, MajorImprovement, "D066");
        assert_eq!(h.public.players[0].farm_fields(), 2);
        assert!(matches!(
            h.resolve_pending_and_resume(pay(false)).unwrap(),
            Transition::Completed
        ));
        assert_eq!(h.public.round, 6);
        assert_eq!(h.public.workers_placed, [0, 0, 0, 0]);
        assert_eq!(h.public.players[0].farm_fields(), 2);
        replay(&h);
    }
    let no = PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    };
    g.resolve_pending_and_resume(no.clone()).unwrap();
    assert!(
        matches!(&g.pending.as_ref().unwrap().kind,PendingKind::RoundSpace{entries,..} if entries.len()==1)
    );
    assert!(matches!(
        g.resolve_pending_and_resume(no).unwrap(),
        Transition::Completed
    ));
    replay(&g);
}

fn growth(n: usize) {
    let mut g = start(n, false);
    for a in [
        occ("E098"),
        take(ReedBank),
        occ("C098"),
        take(DayLaborer),
        occ("A114"),
        take(Fishing),
        occ("E107"),
        minor(E),
        take(Forest),
        take(ReedBank),
        take(Fishing),
    ] {
        turn(&mut g, a);
    }
    let room = (0..15)
        .map(|i| Action {
            space: FarmExpansion,
            detail: Detail::Build {
                rooms: vec![i],
                stables: vec![],
            },
        })
        .find(|a| g.validate_action(a).is_ok())
        .unwrap();
    turn(&mut g, room);
    replay(&g);
    let space = if n == 2 {
        ModestFamilyGrowth
    } else {
        FamilyGrowthWithRoom
    };
    let h = g.clone();
    let old = g.public.players[0].clone();
    let a = Action {
        space,
        detail: Detail::GrowWithMinor {
            card_id: "D066".into(),
        },
    };
    for pay in [false, true] {
        g = h.clone();
        let t = g.apply_with_decisions(a.clone()).unwrap();
        assert!(
            matches!(t,Transition::Paused(ref p) if p.player==0&&matches!(&p.kind,PendingKind::PlowFields{source_card,..} if source_card==E))
        );
        let save = g.save_json().unwrap();
        let mut z = Game::load_json(&save).unwrap();
        assert!(z
            .resolve_pending_and_resume(PendingResolution::PlowFields {
                site_indices: vec![999]
            })
            .is_err());
        assert!(z.save_json().unwrap() == save);
        z.resolve_pending_and_resume(PendingResolution::PlowFields {
            site_indices: if pay { vec![0] } else { vec![] },
        })
        .unwrap();
        assert_eq!(z.public.players[0].family, old.family + 1);
        assert_eq!(
            z.public.players[0].farm_fields(),
            old.farm_fields() + usize::from(pay)
        );
        assert_eq!(
            z.public.players[0].supply.food,
            old.supply.food - u32::from(pay)
        );
        replay(&z);
    }
}
#[test]
fn two_and_three_seat_family_growth() {
    growth(2);
    growth(3);
}

#[test]
fn a020_round_five_is_a_single_minor_then_e018_uses_the_updated_farm() {
    let mut g = setup_with_minor(false, Some("A020"));
    assert_eq!(g.public.round, 5);
    assert!(g.cards.hands[0].iter().any(|card| card == "A020"));
    assert!(g.public.players[0]
        .played_cards
        .iter()
        .any(|card| card == E));
    turn(&mut g, take(GrainSeeds));
    let before = &g.public.players[0];
    assert!(before.supply.food >= 2);
    assert_eq!(before.farm_fields(), 1);
    let snapshot = g.save_json().unwrap();
    for cells in [vec![], vec![9], vec![9, 8]] {
        let mut t = Game::load_json(&snapshot).unwrap();
        let a = Action {
            space: MeetingPlace,
            detail: Detail::PlayMinorWithPlow {
                card_id: "A020".into(),
                cells: cells.clone(),
            },
        };
        let transition = t.apply_with_decisions(a).unwrap();
        assert_eq!(t.public.players[0].farm_fields(), 1 + cells.len());
        assert_eq!(t.public.players[0].supply.grain + 1, before.supply.grain);
        assert_eq!(t.public.players[0].supply.food + 1, before.supply.food);
        assert_eq!(
            t.public.players[1].supply.food,
            g.public.players[1].supply.food + cells.len() as u32
        );
        verify_choice(&t, &transition, MeetingPlace, "A020");
    }
}

fn a020_at_final_round_four_worker() -> Game {
    let mut g = start_with_minor(4, false, Some("A020"));
    act(&mut g, occ("D152"));
    advance(&mut g);
    turn(&mut g, take(ReedBank));

    turn(&mut g, occ("D143"));
    let mut extra = occ("E107");
    extra.space = ExtraLessons;
    turn(&mut g, extra);

    act(&mut g, occ("D164"));
    act(&mut g, take(MeetingPlace));
    act(&mut g, take(Grove));
    act(&mut g, take(Hollow));
    let mut almanac = minor(E);
    almanac.space = MajorImprovement;
    act(&mut g, almanac);
    for space in [Forest, ClayPit, Fishing] {
        act(&mut g, take(space));
    }
    assert_eq!((g.public.round, g.public.active_player), (4, 1));
    for space in [
        Grove,
        Hollow,
        TravelingPlayers,
        GrainSeeds,
        Forest,
        ClayPit,
        Fishing,
    ] {
        act(&mut g, take(space));
    }
    assert_eq!((g.public.round, g.public.active_player), (4, 0));
    assert!(g.will_harvest_after_work());
    assert!(g.public.players[0].supply.food >= 2);
    g
}

#[test]
fn a020_and_e018_before_the_first_harvest_replay_without_double_plowing() {
    let g = a020_at_final_round_four_worker();
    let before = g.save_json().unwrap();
    for accept in [false, true] {
        let mut h = Game::load_json(&before).unwrap();
        let action = Action {
            space: MajorImprovement,
            detail: Detail::PlayMinorWithPlow {
                card_id: "A020".into(),
                cells: vec![14, 13],
            },
        };
        let preview = h.preview_harvest(&action, None).unwrap();
        assert_eq!(h.save_json().unwrap(), before);
        assert_eq!(preview.players[0].farm_fields(), 3);
        let t = h.apply_with_decisions(action).unwrap();
        let number = expect_offer(&h, &t, MajorImprovement, "A020");
        assert_eq!(h.public.players[0].farm_fields(), 2);
        assert_eq!(
            h.public.players[0].supply.grain + 1,
            g.public.players[0].supply.grain
        );
        replay(&h);
        let resolution = PendingResolution::PlowFields {
            site_indices: if accept { vec![number - 1] } else { vec![] },
        };
        h.resolve_pending_and_resume(resolution).unwrap();
        assert_eq!(h.public.round, 5);
        assert_eq!(h.public.players[0].farm_fields(), 2 + usize::from(accept));
        assert_eq!(
            h.public.players[1].supply.food,
            preview.players[1].supply.food - 4 - u32::from(!accept)
        );
        replay(&h);
    }
}

#[test]
fn d080_explicit_cost_preserves_e018_after_minor_offer() {
    // Ordinary four-player setup, all four prerequisite occupations and
    // E018 actually played; D080 is dealt, not injected.
    for space in [MeetingPlace, MajorImprovement] {
        let mut g = setup_with_minor(false, Some("D080"));
        assert!(g.public.players[0].supply.food >= 2);
        let action = Action {
            space,
            detail: Detail::PlayMinorCostOption {
                card_id: "D080".into(),
                cost_option: 1,
            },
        };
        let food_before = g.public.players[0].supply.food;
        let t = g.apply_with_decisions(action).unwrap();
        assert!(g.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D080"));
        assert_eq!(g.public.players[0].supply.food, food_before - 1);
        verify_choice(&g, &t, space, "D080");
    }
}

#[test]
fn d080_explicit_cost_after_family_growth_preserves_e018() {
    let mut g = setup_with_minor(false, Some("D080"));
    turn(&mut g, take(Forest));
    turn(&mut g, take(ReedBank));
    turn(&mut g, take(Forest));
    let room = (0..15)
        .map(|i| Action {
            space: FarmExpansion,
            detail: Detail::Build {
                rooms: vec![i],
                stables: vec![],
            },
        })
        .find(|a| g.validate_action(a).is_ok())
        .expect("legal room");
    turn(&mut g, room);
    assert_eq!(g.public.round, 7);
    let supply = &g.public.players[0].supply;
    assert!(supply.food >= 1);
    let option = usize::from(supply.food >= 2);
    if option == 0 {
        assert!(supply.wood >= 1);
    }
    let old_family = g.public.players[0].family;
    let t = g
        .apply_with_decisions(Action {
            space: FamilyGrowthWithRoom,
            detail: Detail::PlayMinorCostOption {
                card_id: "D080".into(),
                cost_option: option,
            },
        })
        .unwrap();
    assert_eq!(g.public.players[0].family, old_family + 1);
    verify_choice(&g, &t, FamilyGrowthWithRoom, "D080");
}
