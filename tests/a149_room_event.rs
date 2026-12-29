//! An A149-funded room is real construction, not an extra Farm Expansion action.
use agricola_re_ai::cards::{card_set_for_game, CardEffect, CardKind};
use agricola_re_ai::engine::{Action, ConstructionPayment, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Event, Good, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};
use serde_json::{json, Value};
use Space::*;

fn count(g: &Game, seat: usize) -> u32 {
    g.public
        .card_accumulations
        .get(&seat)
        .and_then(|cards| cards.get("E052"))
        .and_then(|goods| goods.get(&Good::Food))
        .copied()
        .unwrap_or_default()
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn occupation(id: &str) -> Action {
    Action {
        space: Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}

fn e052() -> Action {
    Action {
        space: MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E052".into(),
        },
    }
}

fn play(g: &mut Game, action: Action) {
    let reason = format!(
        "R{} seat{} {action:?}",
        g.public.round, g.public.active_player
    );
    g.apply(action)
        .unwrap_or_else(|error| panic!("{reason}: {error}"));
}

fn reach_owner(g: &mut Game) {
    for _ in 0..=8 {
        let seat = g.public.active_player;
        if seat == 0 {
            return;
        }
        let mut candidates = vec![
            Fishing,
            GrainSeeds,
            Hollow,
            Grove,
            Copse,
            DayLaborer,
            ResourceMarket,
        ];
        if seat == 1 && g.public.round == 3 {
            candidates.insert(0, MeetingPlace);
        }
        let chosen = candidates
            .into_iter()
            .find(|s| g.legal_spaces().contains(s))
            .expect("filler");
        play(g, work(chosen));
    }
    panic!("owner not reached");
}

fn start(cubbyhole_owner: usize) -> Game {
    let mut set = card_set_for_game(4, true);
    if let Some(def) = set.definitions.iter_mut().find(|c| c.id == "E052") {
        def.cost.clear();
        def.effects
            .retain(|e| !matches!(e, CardEffect::OnPlayPayAlternativeCost { .. }));
    }
    let mut hands = vec![Vec::new(); 4];
    for (kind, required) in [
        (CardKind::Occupation, vec![(0, "B145"), (1, "A149")]),
        (
            CardKind::MinorImprovement,
            vec![(7 * cubbyhole_owner, "E052")],
        ),
    ] {
        let mut ids: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind)
            .map(|c| c.id.clone())
            .collect();
        for (slot, id) in required {
            let i = ids.iter().position(|c| c == id).unwrap();
            ids.swap(i, slot);
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend_from_slice(&ids[7 * seat..7 * (seat + 1)]);
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    if cubbyhole_owner == 0 {
        play(&mut g, e052());
    } else {
        play(&mut g, occupation("B145"));
        assert_eq!(g.public.active_player, cubbyhole_owner);
        play(&mut g, e052());
    }
    let first_r2 = if cubbyhole_owner == 0 {
        occupation("B145")
    } else {
        work(ResourceMarket)
    };
    for action in [
        work(Forest),
        first_r2,
        work(Forest),
        occupation("A149"),
        work(Forest),
        work(Forest),
    ] {
        reach_owner(&mut g);
        play(&mut g, action);
    }
    reach_owner(&mut g);
    assert_eq!(g.public.round, 4);
    assert_eq!(g.public.start_player, 1);
    assert!(g.will_harvest_after_work());
    assert_eq!(g.public.players[0].supply.wood, 12);
    g
}

fn pause(g: &Game) -> (Game, Vec<usize>) {
    let mut next = g.clone();
    let Transition::Paused(pending) = next.apply_with_decisions(work(TravelingPlayers)).unwrap()
    else {
        panic!("not a real A149 grant");
    };
    let PendingKind::BuildRooms {
        source_card,
        valid_sites,
        ..
    } = pending.kind
    else {
        panic!("unexpected pending")
    };
    assert_eq!(source_card, "A149");
    assert_eq!(pending.player, 0);
    (next, valid_sites)
}

fn buy(sites: Vec<usize>) -> PendingResolution {
    PendingResolution::BuildRoomsWithWood {
        wood_sites: sites.clone(),
        sites,
    }
}

fn note(event: &Event) -> &Value {
    &event.payload["PendingResolution"]["room_construction"]
}

fn replay(g: &Game) -> Game {
    let bytes = g.save_json().unwrap();
    let result = Game::load_json(&bytes).unwrap();
    assert!(result.save_json().unwrap() == bytes);
    assert_eq!(result.state_hash(), g.state_hash());
    result
}

#[test]
fn a149_two_paid_rooms_award_e052_before_the_same_harvest() {
    let g = start(0);
    let s0 = g.save_json().unwrap();
    let action = work(TravelingPlayers);
    let (pending, options) = pause(&g);
    let sites = options[..2].to_vec();
    let payment = buy(sites.clone());
    let plans = vec![FeedingPlan::default(); 4];
    let prepared = g
        .preview_harvest_with_construction(&action, Some(&plans), &payment)
        .unwrap();
    let mut yes = replay(&pending);
    let mut no = replay(&pending);
    no.resolve_pending_and_resume(PendingResolution::BuildRooms { sites: vec![] })
        .unwrap();
    yes.resolve_pending_and_resume(payment).unwrap();
    assert!(g.save_json().unwrap() == s0);
    assert_eq!(count(&yes, 0), 2);
    assert!((1..4).all(|seat| count(&yes, seat) == 0));
    assert_eq!(count(&no, 0), 0);
    assert_eq!(yes.public.players[0].rooms(), 4);
    assert_eq!(yes.public.players[0].supply.wood, 0);
    assert_eq!(
        yes.public.players[0].supply.food,
        no.public.players[0].supply.food + 2
    );
    assert_eq!(
        prepared.players[0].supply.food,
        yes.public.players[0].supply.food
    );
    assert_eq!(prepared.card_accumulations, yes.public.card_accumulations);
    assert_eq!(yes.public.players[0].feeding_phases_completed, 1);
    assert_eq!(yes.public.round, 5);
    let ev = yes.log.events.last().unwrap();
    assert_eq!(ev.kind, "pending_resolution");
    assert_eq!(note(ev)["actor_id"], 0);
    assert_eq!(note(ev)["round"], 4);
    assert_eq!(note(ev)["rooms_before"], 2);
    assert_eq!(note(ev)["rooms_after"], 4);
    assert_eq!(note(ev)["newly_built_room_cells"], json!(sites));
    assert!(note(no.log.events.last().unwrap()).is_null());
    replay(&no);
    replay(&yes);
}

#[test]
fn ordinary_paid_room_is_not_double_counted_and_other_owners_do_not_gain() {
    let mut ordinary = start(0);
    let chosen = ordinary.detail_hints(FarmExpansion).room_cells[0];
    play(
        &mut ordinary,
        Action {
            space: FarmExpansion,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(Detail::Build {
                    rooms: vec![chosen],
                    stables: vec![],
                }),
                payment: ConstructionPayment::Rooms {
                    wood_sites: vec![chosen],
                },
            },
        },
    );
    assert_eq!(count(&ordinary, 0), 1);
    assert!(ordinary.log.events.iter().all(|e| note(e).is_null()));
    replay(&ordinary);

    let off_seat = start(1);
    assert!(off_seat.public.players[1]
        .played_cards
        .iter()
        .any(|s| s == "E052"));
    let (mut grant, options) = pause(&off_seat);
    grant
        .resolve_pending_and_resume(buy(options[..1].to_vec()))
        .unwrap();
    assert_eq!(grant.public.players[0].rooms(), 3);
    assert_eq!(count(&grant, 0), 0);
    assert_eq!(count(&grant, 1), 0);
    assert!(note(grant.log.events.last().unwrap()).is_null());
    replay(&grant);
}

#[test]
fn nonexistent_room_duplicate_payment_and_untrue_replay_are_atomic() {
    let (pending, options) = pause(&start(0));
    let existing_id = options[0];
    let original = pending.save_json().unwrap();
    for sites in [vec![0], vec![existing_id, existing_id], vec![usize::MAX]] {
        let mut game = pending.clone();
        assert!(game.resolve_pending_and_resume(buy(sites)).is_err());
        assert!(game.save_json().unwrap() == original);
    }
    let mut current = pending.clone();
    current
        .resolve_pending_and_resume(buy(vec![existing_id]))
        .unwrap();
    let legit = current.log.events.last().unwrap().clone();
    let complete = current.save_json().unwrap();
    assert!(current.apply_recorded(&legit).is_err());
    assert!(current.save_json().unwrap() == complete);
    for (key, v) in [
        ("actor_id", json!(1)),
        ("round", json!(3)),
        ("rooms_after", json!(99)),
        ("newly_built_room_cells", json!([14])),
    ] {
        let mut bad = legit.clone();
        bad.payload["PendingResolution"]["room_construction"][key] = v;
        let mut game = pending.clone();
        assert!(game.apply_recorded(&bad).is_err());
        assert!(game.save_json().unwrap() == original);
    }
    let mut missing = legit.clone();
    missing.payload["PendingResolution"]
        .as_object_mut()
        .unwrap()
        .remove("room_construction");
    let mut game = pending.clone();
    assert!(game.apply_recorded(&missing).is_err());
    assert!(game.save_json().unwrap() == original);
    let mut wrong_choice = legit.clone();
    wrong_choice.payload["PendingResolution"]["resolution"] =
        serde_json::to_value(PendingResolution::BuildRooms { sites: vec![] }).unwrap();
    let mut game = pending.clone();
    assert!(game.apply_recorded(&wrong_choice).is_err());
    assert!(game.save_json().unwrap() == original);
    let mut exact = pending;
    exact.apply_recorded(&legit).unwrap();
    assert!(exact.save_json().unwrap() == complete);
}

#[test]
fn non_harvest_save_requires_the_e052_replay_receipt() {
    let mut first = start(0);
    // No native reed and no explicit wood tender: the previous round's
    // headless A149 grant declines. The next worker isn't a harvest worker.
    play(&mut first, work(TravelingPlayers));
    assert_eq!(count(&first, 0), 0);
    reach_owner(&mut first);
    assert_eq!(first.public.round, 5);
    assert!(!first.will_harvest_after_work());
    let (mut pending, options) = pause(&first);
    pending
        .resolve_pending_and_resume(buy(vec![options[0]]))
        .unwrap();
    assert_eq!(count(&pending, 0), 1);
    let canonical = pending.save_json().unwrap();
    replay(&pending);
    let mut inconsistent: Value = serde_json::from_str(&canonical).unwrap();
    let ev = inconsistent["log"]["events"]
        .as_array_mut()
        .unwrap()
        .last_mut()
        .unwrap();
    assert!(ev["payload"]["PendingResolution"]
        .as_object_mut()
        .unwrap()
        .remove("room_construction")
        .is_some());
    let error = Game::load_json(&inconsistent.to_string()).unwrap_err();
    assert!(error.contains("E052 counters"), "{error}");
}
