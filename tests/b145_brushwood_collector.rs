//! B145: normal worker actions, payment choices, interruptions and replay.
use agricola_re_ai::{
    cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, PassiveRule, PostPlayDestination,
        RoundSpaceTargets,
    },
    engine::{Action, ConstructionPayment, Detail},
    model::{
        CostSubstitutionEntry, CostSubstitutionPlan, Good, House, RoundSpaceAction,
        RoundSpacePayload, Space,
    },
    pending::{PendingKind, PendingResolution, Transition},
    Config, Game,
};
use Space::*;
const SOURCE: &str = "B145";
const FIXTURE: &str = "fixture-construction-control";
fn base(n: usize, starter: usize, owner: usize) -> Game {
    setup(n, starter, owner, None)
}
fn setup(n: usize, starter: usize, owner: usize, extra: Option<CardEffect>) -> Game {
    let mut set = card_set_for_game(n, true);
    // Only the free grant and the prohibition use a synthetic companion.
    // B145 itself is always taken from the real registry.
    let last = if let Some(effect) = extra {
        set.definitions.push(CardDefinition {
            id: FIXTURE.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![effect],
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
        });
        FIXTURE
    } else {
        "B013"
    };
    let deal = |kind, wanted: &[&str]| {
        let mut ids = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        for (i, id) in wanted.iter().enumerate() {
            let j = ids.iter().position(|s| s == id).unwrap();
            ids.swap(i, j);
        }
        ids
    };
    let mut occ = deal(
        CardKind::Occupation,
        if n == 4 {
            &[SOURCE, "A149", "B126"]
        } else {
            &[SOURCE]
        },
    );
    occ.swap(0, owner * 7);
    let minor = deal(
        CardKind::MinorImprovement,
        &["D002", "D081", "A016", "E052", last, "A013"],
    );
    let hands = (0..n)
        .map(|k| {
            occ[7 * k..7 * k + 7]
                .iter()
                .chain(&minor[7 * k..7 * k + 7])
                .cloned()
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: n,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        starter,
    )
    .unwrap()
}
fn no(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}
fn occupation(id: &str) -> Action {
    Action {
        space: Lessons,
        detail: Detail::PlayOccupation {
            card_id: id.to_owned(),
        },
    }
}
fn minor(id: &str) -> Action {
    Action {
        space: MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: id.to_string(),
        },
    }
}
fn e052() -> Action {
    Action {
        space: MeetingPlace,
        detail: Detail::PlayMinorChoice {
            card_id: "E052".to_string(),
            option: 1,
        },
    }
}
fn fund_e052(g: &mut Game) {
    for player in &mut g.public.players {
        player.supply.reed += 1;
        player.supply.clay += 1;
    }
}
fn room_list(g: &Game) -> Vec<usize> {
    let sites = g.detail_hints(FarmExpansion).room_cells;
    assert!(sites.len() >= 2);
    sites[..2].to_vec()
}
fn rooms(sites: &[usize]) -> Action {
    Action {
        space: FarmExpansion,
        detail: Detail::Build {
            rooms: sites.into(),
            stables: vec![],
        },
    }
}
fn renovation(space: Space) -> Action {
    Action {
        space,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    }
}
fn with_payment(a: Action, payment: ConstructionPayment) -> Action {
    Action {
        space: a.space,
        detail: Detail::WithConstructionPayment {
            detail: Box::new(a.detail),
            payment,
        },
    }
}
fn by_wood(sites: &[usize], wood: &[usize]) -> Action {
    with_payment(
        rooms(sites),
        ConstructionPayment::Rooms {
            wood_sites: wood.into(),
        },
    )
}
fn fill(g: &mut Game) {
    let legal = g.legal_spaces();
    let filler = [
        Fishing,
        GrainSeeds,
        Hollow,
        Grove,
        Copse,
        DayLaborer,
        ResourceMarket,
    ]
    .into_iter()
    .find(|s| legal.contains(s))
    .expect("filler");
    g.apply(no(filler)).unwrap();
}
fn next_owner(g: &mut Game) {
    for _ in 0..=g.config.players {
        if g.public.active_player == 0 {
            return;
        }
        fill(g)
    }
    panic!("did not reach actor")
}
fn play(g: &mut Game, a: Action) {
    next_owner(g);
    let label = format!("R{} {a:?}", g.public.round);
    g.apply(a).unwrap_or_else(|e| panic!("{label}: {e}"));
    next_owner(g)
}
fn replay(g: &Game) -> Game {
    let b = g.save_json().unwrap();
    let r = Game::load_json(&b).unwrap();
    assert!(r.save_json().unwrap() == b);
    assert_eq!(r.state_hash(), g.state_hash());
    r
}
fn materials(g: &Game) -> (u32, u32) {
    let p = &g.public.players[0];
    (p.supply.wood, p.supply.reed)
}
fn reject(g: &mut Game, a: Action) {
    let b = g.save_json().unwrap();
    assert!(g.validate_action(&a).is_err(), "preview accepted {a:?}");
    assert!(g.apply_with_decisions(a).is_err());
    assert!(b == g.save_json().unwrap());
}
fn reject_pending(g: &mut Game, r: PendingResolution) {
    let b = g.save_json().unwrap();
    assert!(g.resolve_pending_and_resume(r).is_err());
    assert!(b == g.save_json().unwrap());
}
fn owner_game(n: usize, starter: usize) -> Game {
    let mut g = base(n, starter, 0);
    play(&mut g, occupation(SOURCE));
    g
}
#[test]
fn explicit_wood_never_consumes_one_held_reed_and_never_runs_implicitly() {
    for n in 3..=4 {
        let mut g = base(n, 0, 0);
        for a in [no(Forest), no(ReedBank), occupation(SOURCE), no(Forest)] {
            play(&mut g, a);
        }
        assert_eq!(materials(&g), (6, 1));
        let r = room_list(&g);
        let one = &r[..1];
        reject(&mut g, rooms(one));
        reject(&mut g, by_wood(&r, &r));
        reject(&mut g, by_wood(one, &[]));
        reject(&mut g, by_wood(one, &[r[0], r[0]]));
        reject(&mut g, by_wood(one, &[r[1]]));
        reject(
            &mut g,
            with_payment(rooms(one), ConstructionPayment::Renovation),
        );
        reject(
            &mut g,
            with_payment(
                no(Fishing),
                ConstructionPayment::Rooms {
                    wood_sites: one.into(),
                },
            ),
        );
        let paid = by_wood(one, one);
        let bad = Action {
            space: FarmExpansion,
            detail: Detail::WithCostSubstitution {
                detail: Box::new(paid.detail.clone()),
                plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                    material_from: Good::Reed,
                    material_to: Good::Wood,
                    amount: 1,
                }]),
            },
        };
        reject(&mut g, bad);
        let bytes = g.save_json().unwrap();
        g.validate_action(&paid).unwrap();
        assert!(g.save_json().unwrap() == bytes);
        g.apply(paid).unwrap();
        assert_eq!(materials(&g), (0, 1));
        assert_eq!(g.public.players[0].rooms(), 3);
        replay(&g);
    }
}
#[test]
fn an_unplayed_card_or_another_owners_card_does_not_allow_payment() {
    for other in [false, true] {
        let mut g = base(4, 0, usize::from(other));
        g.apply(no(Forest)).unwrap();
        if other {
            g.apply(occupation(SOURCE)).unwrap();
        }
        for a in [no(ReedBank), no(Forest), no(ClayPit)] {
            play(&mut g, a);
        }
        let r = room_list(&g);
        assert_eq!(materials(&g), (6, 1));
        reject(&mut g, by_wood(&r[..1], &r[..1]));
        replay(&g);
    }
}
#[test]
fn old_build_and_mixed_payment_both_orders_keep_site_effects() {
    let mut g = base(4, 0, 0);
    for a in [
        no(Forest),
        no(ReedBank),
        occupation(SOURCE),
        no(Forest),
        no(Forest),
        no(ReedBank),
        no(Forest),
        no(ReedBank),
    ] {
        play(&mut g, a);
    }
    assert_eq!(materials(&g), (12, 4));
    let r = room_list(&g);
    let unpaid = rooms(&r);
    let old = Action {
        space: FarmExpansion,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(unpaid.detail.clone()),
            plan: CostSubstitutionPlan::default(),
        },
    };
    for (a, expected) in [
        (unpaid, (2, 0)),
        (old, (2, 0)),
        (by_wood(&r, &r[..1]), (1, 2)),
        (by_wood(&r, &r[1..]), (1, 2)),
        (by_wood(&r, &r), (0, 4)),
    ] {
        let mut b = g.clone();
        b.validate_action(&a).unwrap();
        b.apply(a).unwrap();
        assert_eq!(materials(&b), expected);
        assert_eq!(b.public.players[0].rooms(), 4);
        replay(&b);
    }
}
#[test]
fn paid_renovation_after_discount_or_empty_reed() {
    for disc in [false, true] {
        let mut g = owner_game(4, 0);
        play(&mut g, no(Forest));
        play(&mut g, no(ClayPit));
        play(&mut g, no(ReedBank));
        if disc {
            play(&mut g, minor("D081"));
        }
        for _ in 0..16 {
            if g.available_spaces().contains(&HouseRedevelopment) {
                break;
            }
            let s = if g.available_spaces().contains(&Forest) {
                Forest
            } else {
                ClayPit
            };
            play(&mut g, no(s));
        }
        assert!(g.available_spaces().contains(&HouseRedevelopment));
        let (wood, reed) = materials(&g);
        let normal = renovation(HouseRedevelopment);
        let special = with_payment(normal.clone(), ConstructionPayment::Renovation);
        let mut ordinary = g.clone();
        ordinary.apply(normal).unwrap();
        assert_eq!(ordinary.public.players[0].house, House::Clay);
        assert_eq!(materials(&ordinary), (wood, reed - u32::from(!disc)));
        replay(&ordinary);
        if disc {
            reject(&mut g, special);
        } else {
            g.apply(special).unwrap();
            assert_eq!(g.public.players[0].house, House::Clay);
            assert_eq!(materials(&g), (wood - 1, reed));
            assert_eq!(
                g.public.players[0].supply.clay,
                ordinary.public.players[0].supply.clay
            );
            replay(&g);
        }
    }
}
#[test]
fn a149_no_native_room_does_not_spend_wood_automatically() {
    let mut g = owner_game(4, 0);
    play(&mut g, no(Forest));
    play(&mut g, occupation("A149"));
    play(&mut g, no(Forest));
    let a = no(TravelingPlayers);
    let mut auto = g.clone();
    auto.apply(a.clone()).unwrap();
    assert_eq!(materials(&auto), (6, 0));
    let Transition::Paused(p) = g.apply_with_decisions(a).unwrap() else {
        panic!("wood only A149 must pause")
    };
    let PendingKind::BuildRooms {
        valid_sites,
        default_sites,
        ..
    } = p.kind
    else {
        panic!()
    };
    assert!(default_sites.is_empty());
    let i = valid_sites[0];
    let mut waiting = replay(&g);
    reject_pending(
        &mut waiting,
        PendingResolution::BuildRooms { sites: vec![i] },
    );
    reject_pending(
        &mut waiting,
        PendingResolution::BuildRoomsWithWood {
            sites: vec![i],
            wood_sites: vec![],
        },
    );
    waiting
        .resolve_pending_and_resume(PendingResolution::BuildRoomsWithWood {
            sites: vec![i],
            wood_sites: vec![i],
        })
        .unwrap();
    assert_eq!(materials(&waiting), (0, 0));
    assert_eq!(waiting.public.players[0].rooms(), 3);
    replay(&waiting);
}

fn check_last_worker(
    g: &Game,
    a: &Action,
    choice: PendingResolution,
    expected: (u32, u32),
    house: House,
    rooms: usize,
) {
    assert!(g.will_harvest_after_work());
    let bytes = g.save_json().unwrap();
    let projected = g
        .preview_harvest_with_construction(a, None, &choice)
        .expect("explicit pre-harvest preview");
    let owner = &projected.players[0];
    assert_eq!((owner.supply.wood, owner.supply.reed), expected);
    assert_eq!(owner.house, house);
    assert_eq!(owner.rooms(), rooms);
    assert!(g.save_json().unwrap() == bytes);
    let mut b = g.clone();
    assert!(matches!(
        b.apply_with_decisions(a.clone()).unwrap(),
        Transition::Paused(_)
    ));
    let mut b = replay(&b);
    b.resolve_pending_and_resume(choice).unwrap();
    assert!(b.pending().is_none());
    let actual = &b.public.players[0];
    assert_eq!(materials(&b), expected);
    assert_eq!(actual.house, owner.house);
    assert_eq!(actual.supply.clay, owner.supply.clay);
    assert_eq!(actual.rooms(), owner.rooms());
    assert_eq!(actual.farm, owner.farm);
    assert_eq!(b.public.round, 5);
    replay(&b);
}
#[test]
fn last_worker_a149_two_rooms_choose_per_site() {
    let mut g = owner_game(4, 1);
    for s in [
        no(ReedBank),
        occupation("A149"),
        no(Forest),
        no(Forest),
        no(ReedBank),
        no(Forest),
    ] {
        play(&mut g, s);
    }
    assert_eq!(g.public.round, 4);
    assert_eq!(materials(&g), (12, 3));
    let a = no(TravelingPlayers);
    let mut b = g.clone();
    let Transition::Paused(p) = b.apply_with_decisions(a.clone()).unwrap() else {
        panic!("expected A149")
    };
    let PendingKind::BuildRooms {
        default_sites: sites,
        ..
    } = p.kind
    else {
        panic!()
    };
    assert_eq!(sites.len(), 2);
    for (wood_sites, expected) in [
        (vec![sites[0]], (1, 2)),
        (vec![sites[1]], (1, 2)),
        (sites.clone(), (0, 3)),
    ] {
        check_last_worker(
            &g,
            &a,
            PendingResolution::BuildRoomsWithWood {
                sites: sites.clone(),
                wood_sites,
            },
            expected,
            House::Wood,
            4,
        );
    }
    check_last_worker(
        &g,
        &a,
        PendingResolution::BuildRooms { sites },
        (2, 1),
        House::Wood,
        4,
    );
    check_last_worker(
        &g,
        &a,
        PendingResolution::BuildRooms { sites: vec![] },
        (12, 3),
        House::Wood,
        2,
    );
}
#[test]
fn last_worker_d002_both_tenders_or_decline() {
    for with_reed in [false, true] {
        let mut g = owner_game(4, 1);
        for a in [
            no(Forest),
            no(ClayPit),
            if with_reed { no(ReedBank) } else { no(Forest) },
            no(Forest),
            no(ClayPit),
            no(Forest),
        ] {
            play(&mut g, a);
        }
        assert_eq!(g.public.round, 4);
        let a = minor("D002");
        let (wood, reed) = materials(&g);
        let mut b = g.clone();
        let Transition::Paused(p) = b.apply_with_decisions(a.clone()).unwrap() else {
            panic!("expected D002")
        };
        assert!(
            matches!(p.kind,PendingKind::RenovationPayment{ordinary,..} if ordinary==with_reed)
        );
        let ordinary = PendingResolution::Renovate { confirmed: true };
        let decline = PendingResolution::Renovate { confirmed: false };
        let auto = g.preview_harvest(&a, None).unwrap();
        assert_eq!(auto.players[0].supply.wood, wood);
        assert_eq!(
            auto.players[0].house,
            if with_reed { House::Clay } else { House::Wood }
        );
        if with_reed {
            check_last_worker(&g, &a, ordinary, (wood, reed - 1), House::Clay, 2);
        } else {
            assert!(g
                .preview_harvest_with_construction(&a, None, &ordinary)
                .is_err());
            reject_pending(&mut b, ordinary);
        }
        check_last_worker(
            &g,
            &a,
            PendingResolution::RenovateWithWood,
            (wood - 1, reed),
            House::Clay,
            2,
        );
        check_last_worker(&g, &a, decline, (wood, reed), House::Wood, 2);
    }
}
#[test]
fn d002_no_wood_no_reed_or_reed_waived() {
    let a = minor("D002");
    let mut g = owner_game(4, 0);
    play(&mut g, no(ClayPit));
    play(&mut g, no(ClayPit));
    assert!(g.public.players[0].supply.clay >= 2);
    assert_eq!(materials(&g), (0, 0));
    g.apply_with_decisions(a.clone()).unwrap();
    assert!(g.pending().is_none());
    assert_eq!(g.public.players[0].house, House::Wood);
    assert!(g.cards.hands[1].iter().any(|s| s == "D002"));
    replay(&g);
    let mut g = owner_game(4, 0);
    play(&mut g, no(Forest));
    play(&mut g, no(ClayPit));
    play(&mut g, minor("D081"));
    assert!(matches!(
        g.apply_with_decisions(a).unwrap(),
        Transition::Paused(_)
    ));
    let before = materials(&g);
    reject_pending(&mut g, PendingResolution::RenovateWithWood);
    g.resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .unwrap();
    assert_eq!(materials(&g), before);
    assert_eq!(g.public.players[0].house, House::Clay);
    replay(&g);
}
#[test]
fn reserved_free_room_has_no_wood_payment() {
    let mut g = setup(
        4,
        0,
        0,
        Some(CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![1]),
            payloads: vec![RoundSpacePayload::Room],
            action: Some(RoundSpaceAction::BuildRoom {
                required_house: None,
            }),
            from_supply: false,
        }),
    );
    play(&mut g, occupation(SOURCE));
    g.apply(minor(FIXTURE)).unwrap();
    fill(&mut g);
    fill(&mut g);
    assert!(matches!(
        g.apply_with_decisions(no(TravelingPlayers)).unwrap(),
        Transition::Paused(_)
    ));
    let sites = room_list(&g);
    let wr = materials(&g);
    let chosen = |detail| PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(detail),
    };
    reject_pending(&mut g, chosen(by_wood(&sites[..1], &sites[..1]).detail));
    g.resolve_pending_and_resume(chosen(rooms(&sites[..1]).detail))
        .unwrap();
    assert_eq!(materials(&g), wr);
    assert_eq!(g.public.players[0].rooms(), 3);
    replay(&g);
}

#[test]
fn fixed_room_cost_precedes_wood_payment_and_keeps_e052_room_count() {
    let mut g = owner_game(4, 0);
    fund_e052(&mut g);
    for a in [
        no(Forest),
        occupation("B126"),
        no(Forest),
        e052(),
        no(Forest),
    ] {
        play(&mut g, a);
    }
    assert_eq!(materials(&g), (9, 0));
    assert_eq!(g.public.players[0].room_material_cost, Some(3));
    let r = room_list(&g);
    g.apply(by_wood(&r, &r)).unwrap();
    assert_eq!(materials(&g), (1, 0));
    assert_eq!(g.public.players[0].rooms(), 4);
    assert_eq!(g.public.card_accumulations[&0]["E052"][&Good::Food], 2);
    replay(&g);
}
#[test]
fn free_building_materials_never_enable_a_wood_charge() {
    let mut g = owner_game(4, 0);
    play(&mut g, no(Forest));
    play(&mut g, no(Forest));
    let Transition::Paused(p) = g.apply_with_decisions(minor("A013")).unwrap() else {
        panic!()
    };
    assert!(matches!(p.kind, PendingKind::Renovate { .. }));
    let before = materials(&g);
    reject_pending(&mut g, PendingResolution::RenovateWithWood);
    g.resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
        .unwrap();
    assert_eq!(materials(&g), before);
    assert_eq!(g.public.players[0].house, House::Clay);
    replay(&g);
}

#[test]
fn b145_is_only_in_the_three_and_four_player_experimental_sets() {
    use agricola_re_ai::cards::verified_basic_card_set;
    for n in 2..=4 {
        for experimental in [false, true] {
            let set = card_set_for_game(n, experimental);
            assert_eq!(set.definition(SOURCE).is_some(), experimental && n >= 3);
            if let Some(card) = set.definition(SOURCE) {
                assert_eq!(card.kind, CardKind::Occupation);
                assert_eq!(card.points, 0);
                assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
                assert!(card.cost.is_empty());
                assert!(card.use_limit.is_none());
            }
        }
    }
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition(SOURCE)
        .is_none());
}

fn ready(extra: &str) -> Game {
    let mut g = if extra == FIXTURE {
        let mut g = setup(
            4,
            0,
            0,
            Some(CardEffect::Passive {
                rule: PassiveRule::ForbidRenovation,
            }),
        );
        play(&mut g, occupation(SOURCE));
        g
    } else {
        owner_game(4, 0)
    };
    play(&mut g, minor(extra));
    play(&mut g, no(Forest));
    play(&mut g, no(ReedBank));
    while !g.available_spaces().contains(&HouseRedevelopment) {
        let s = if g.available_spaces().contains(&ClayPit) {
            ClayPit
        } else {
            Forest
        };
        play(&mut g, no(s));
    }
    g
}
#[test]
fn a016_single_rate_and_explicit_wood_have_distinct_charges() {
    let mut g = ready("A016");
    while !g.available_spaces().contains(&FarmRedevelopment) {
        let s = if g.available_spaces().contains(&ClayPit) {
            ClayPit
        } else {
            Forest
        };
        play(&mut g, no(s));
    }
    let s = g.public.players[0].supply.clone();
    assert_eq!(g.public.round, 14);
    let build = |extra, wood| {
        let a = Action {
            space: FarmRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![vec![2]],
            },
        };
        let a = if wood {
            with_payment(a, ConstructionPayment::Renovation)
        } else {
            a
        };
        Action {
            space: a.space,
            detail: Detail::WithCostSubstitution {
                detail: Box::new(a.detail),
                plan: CostSubstitutionPlan::new(vec![CostSubstitutionEntry {
                    material_from: Good::Wood,
                    material_to: Good::Clay,
                    amount: extra,
                }]),
            },
        }
    };
    for wood in [false, true] {
        for extra in 1..=5 {
            let a = build(extra, wood);
            let mut b = g.clone();
            if extra > 4 {
                reject(&mut b, a);
                continue;
            }
            b.validate_action(&a).unwrap();
            b.apply(a).unwrap();
            let after = &b.public.players[0];
            assert_eq!((after.house, after.fences.len()), (House::Clay, 4));
            assert_eq!(after.supply.wood, s.wood - (4 - extra) - u32::from(wood));
            assert_eq!(after.supply.clay, s.clay - 2 - extra);
            assert_eq!(after.supply.reed, s.reed - u32::from(!wood));
            replay(&b);
        }
    }
}
#[test]
fn forbid_never_bypassed_and_dwelling_passes() {
    let mut g = ready(FIXTURE);
    play(&mut g, no(DayLaborer));
    let s = g.public.players[0].supply.clone();
    assert!(g.public.players[0].renovation_forbidden);
    assert!(s.clay >= 2 && s.reed >= 1 && s.wood >= 1);
    for a in [
        renovation(HouseRedevelopment),
        with_payment(
            renovation(HouseRedevelopment),
            ConstructionPayment::Renovation,
        ),
    ] {
        reject(&mut g, a);
    }
    g.apply_with_decisions(minor("D002")).unwrap();
    assert!(g.pending().is_none());
    assert!(g.cards.hands[1].iter().any(|v| v == "D002"));
    assert_eq!(materials(&g), (s.wood, s.reed));
    assert_eq!(g.public.players[0].house, House::Wood);
    replay(&g);
}
#[test]
fn clay_and_stone_room_and_second_upgrade() {
    let mut g = ready("A016");
    play(
        &mut g,
        with_payment(
            renovation(HouseRedevelopment),
            ConstructionPayment::Renovation,
        ),
    );
    assert_eq!(g.public.players[0].house, House::Clay);
    play(&mut g, no(ClayPit));
    for h in [House::Clay, House::Stone] {
        let required = if h == House::Clay {
            Good::Clay
        } else {
            Good::Stone
        };
        let s = g.public.players[0].supply.clone();
        if h == House::Clay {
            assert!(s.clay >= 5, "{s:?}");
        } else {
            for _ in 0..18 {
                if g.public.players[0].supply.stone >= 5 {
                    break;
                }
                let s = if g.available_spaces().contains(&WesternQuarry) {
                    WesternQuarry
                } else if g.available_spaces().contains(&EasternQuarry) {
                    EasternQuarry
                } else {
                    Forest
                };
                play(&mut g, no(s));
            }
        }
        let s = g.public.players[0].supply.clone();
        let site = &room_list(&g)[..1];
        let mut b = g.clone();
        b.apply(by_wood(site, site)).unwrap();
        let p = &b.public.players[0];
        assert_eq!(p.house, h);
        assert_eq!(p.supply.get(required), s.get(required) - 5);
        assert_eq!(materials(&b), (s.wood - 1, s.reed));
        replay(&b);
        if h == House::Clay {
            for _ in 0..12 {
                if g.available_spaces().contains(&HouseRedevelopment)
                    && g.public.players[0].supply.stone >= 2
                {
                    break;
                }
                let a = [WesternQuarry, Forest, ClayPit]
                    .into_iter()
                    .find(|s| g.available_spaces().contains(s))
                    .unwrap();
                play(&mut g, no(a));
            }
            let s = g.public.players[0].supply.clone();
            play(
                &mut g,
                with_payment(
                    renovation(HouseRedevelopment),
                    ConstructionPayment::Renovation,
                ),
            );
            assert_eq!(materials(&g), (s.wood - 1, s.reed));
            assert_eq!(g.public.players[0].house, House::Stone);
            replay(&g);
        }
    }
}

#[test]
fn e052_counts_a_real_room_inside_the_ordinary_cost_envelope() {
    let mut base = owner_game(4, 0);
    fund_e052(&mut base);
    for a in [
        no(Forest),
        occupation("B126"),
        no(Forest),
        e052(),
        no(Forest),
        no(ReedBank),
    ] {
        play(&mut base, a);
    }
    assert!(materials(&base).1 >= 2);
    let sites = room_list(&base);
    let plain = rooms(&sites[..1]);
    let wrapped = Action {
        space: FarmExpansion,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(plain.detail.clone()),
            plan: CostSubstitutionPlan::default(),
        },
    };
    let mut stable_only = base.clone();
    let stable_site = stable_only.detail_hints(FarmExpansion).stable_cells[0];
    let stable_action = Action {
        space: FarmExpansion,
        detail: Detail::WithCostSubstitution {
            detail: Box::new(Detail::Build {
                rooms: vec![],
                stables: vec![stable_site],
            }),
            plan: CostSubstitutionPlan::default(),
        },
    };
    stable_only.validate_action(&stable_action).unwrap();
    stable_only.apply(stable_action).unwrap();
    assert_eq!(stable_only.public.players[0].rooms(), 2);
    assert!(stable_only.public.players[0].farm[stable_site].stable);
    assert_eq!(stable_only.public.players[0].occupied_stables(), 1);
    assert!(stable_only
        .public
        .card_accumulations
        .get(&0)
        .is_none_or(|cards| !cards.contains_key("E052")));
    replay(&stable_only);

    let mut ordinary = base.clone();
    let mut quoted = base;
    ordinary.apply(plain).unwrap();
    quoted.validate_action(&wrapped).unwrap();
    quoted.apply(wrapped).unwrap();
    assert_eq!(ordinary.public.players[0].rooms(), 3);
    assert_eq!(quoted.public.players[0].rooms(), 3);
    assert_eq!(materials(&ordinary), materials(&quoted));
    assert_eq!(ordinary.public.card_accumulations[&0]["E052"][&Good::Food], 1);
    assert_eq!(quoted.public.card_accumulations[&0]["E052"][&Good::Food], 1);
    replay(&ordinary);
    replay(&quoted);
}
