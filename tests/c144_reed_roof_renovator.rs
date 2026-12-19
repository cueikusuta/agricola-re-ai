//! C144: the other seat receives reed for each actual renovation.
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

const CARD: &str = "C144";

fn start(players: usize, owner: usize) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    hands[owner].push(CARD.into());
    hands[owner].push("A053".into());
    hands[0].extend(["D002".into(), "B016".into(), "B003".into()]);
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<_> = set
            .definitions
            .iter()
            .filter(|card| {
                card.kind == kind
                    && ![CARD, "A053", "D002", "B016", "B003"].contains(&card.id.as_str())
            })
            .collect();
        // Make C144 the deterministic first ID for B003 when seat zero owns it.
        if owner == 0 && kind == CardKind::Occupation {
            deck.sort_by_key(|card| card.id.as_str() < CARD);
        }
        let mut deck = deck.into_iter();
        for (seat, hand) in hands.iter_mut().enumerate() {
            let fixed = match kind {
                CardKind::Occupation => usize::from(seat == owner),
                CardKind::MinorImprovement => {
                    3 * usize::from(seat == 0) + usize::from(seat == owner)
                }
            };
            hand.extend(deck.by_ref().take(7 - fixed).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn take(g: &mut Game, space: Space) {
    g.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn fill(g: &mut Game) {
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
        WesternQuarry,
        EasternQuarry,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .unwrap();
    take(g, space);
}

fn occupation() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.into(),
        },
    }
}

fn minor(id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor { card_id: id.into() },
    }
}

fn normal() -> Action {
    Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    }
}

fn check_replay(g: &Game) -> Game {
    let save = g.save_json().unwrap();
    let restored = Game::load_json(&save).unwrap();
    assert_eq!(restored.save_json().unwrap(), save);
    restored
}

#[test]
fn deal_and_play_bonus_are_player_count_specific() {
    assert!(card_set_for_game(2, true).definition(CARD).is_none());
    for players in [3, 4] {
        assert!(card_set_for_game(players, false).definition(CARD).is_none());
        let mut g = start(players, 0);
        g.apply(occupation()).unwrap();
        assert_eq!(g.public.players[0].supply.reed, u32::from(players == 3));
        assert!(g.public.players[1..].iter().all(|p| p.supply.reed == 0));
        check_replay(&g);
    }
}

#[test]
fn moonshine_plays_the_occupation_with_the_same_player_count_bonus() {
    for players in [3, 4] {
        let mut g = start(players, 0);
        take(&mut g, Space::Forest);
        while g.public.active_player != 0 {
            fill(&mut g);
        }
        g.apply(minor("B003")).unwrap();
        assert!(g.public.players[0].played_cards.iter().any(|id| id == CARD));
        assert_eq!(g.public.players[0].supply.reed, u32::from(players == 3));
        check_replay(&g);
    }
}

fn before_renovation(players: usize, owner: usize) -> Game {
    let mut g = start(players, owner);
    while g.public.round < 8 {
        let seat = g.public.active_player;
        let round = g.public.round;
        let placed = g.public.workers_placed[seat];
        if round == 1 && seat == owner && placed == 0 {
            g.apply(occupation()).unwrap();
        } else if seat == 0 {
            match (round, placed) {
                (1, _) if g.legal_spaces().contains(&Space::Forest) => take(&mut g, Space::Forest),
                (2, 0) => take(&mut g, Space::ClayPit),
                (2, 1) => g.apply(minor("B016")).unwrap(),
                (3, 0) => take(&mut g, Space::ClayPit),
                (4 | 5, 0) => take(&mut g, Space::ReedBank),
                _ => fill(&mut g),
            }
        } else {
            fill(&mut g);
        }
    }
    assert_eq!(g.public.active_player, 0);
    assert_eq!(g.public.players[0].house, House::Wood);
    g
}

#[test]
fn other_seat_gets_one_on_normal_and_d002_resolution_not_on_decline_or_resume() {
    for players in [3, 4] {
        for owner in [0, 1] {
            let mut start = before_renovation(players, owner);
            take(&mut start, Space::DayLaborer);
            while start.public.active_player != 0 {
                fill(&mut start);
            }
            let previous = start.public.players[owner].supply.reed;
            let reed_gained = |g: &Game| {
                g.public.players[owner]
                    .supply
                    .work_material_receipts
                    .unwrap()[2]
            };
            let previous_gains = reed_gained(&start);
            for source in [normal(), minor("D002")] {
                let mut g = start.clone();
                let Transition::Paused(pending) = g.apply_with_decisions(source.clone()).unwrap()
                else {
                    panic!("expected renovation or stable choice")
                };
                if matches!(pending.kind, PendingKind::Renovate { .. }) {
                    assert_eq!(g.public.players[owner].supply.reed, previous);
                    let mut decline = check_replay(&g);
                    decline
                        .resolve_pending_and_resume(PendingResolution::Renovate {
                            confirmed: false,
                        })
                        .unwrap();
                    assert_eq!(decline.public.players[0].house, House::Wood);
                    assert_eq!(decline.public.players[owner].supply.reed, previous);
                    assert_eq!(reed_gained(&decline), previous_gains);
                    check_replay(&decline);
                    g = check_replay(&g);
                    let result = g
                        .resolve_pending_and_resume(PendingResolution::Renovate { confirmed: true })
                        .unwrap();
                    assert!(matches!(result, Transition::Paused(_)));
                }
                assert_eq!(g.public.players[0].house, House::Clay);
                assert!(matches!(
                    g.pending().unwrap().kind,
                    PendingKind::AfterRenovationBuildStable { .. }
                ));
                let expected = if owner == 0 {
                    previous - 1
                } else {
                    previous + 1
                };
                assert_eq!(g.public.players[owner].supply.reed, expected);
                assert_eq!(reed_gained(&g), previous_gains + u32::from(owner != 0));
                let mut restored = check_replay(&g);
                restored
                    .resolve_pending_and_resume(PendingResolution::AfterRenovationBuildStable {
                        cell: None,
                    })
                    .unwrap();
                assert_eq!(restored.public.players[owner].supply.reed, expected);
                check_replay(&restored);
            }
        }
    }
}

#[test]
fn consecutive_real_renovations_award_one_reed_each() {
    for players in [3, 4] {
        let mut g = before_renovation(players, 1);
        let baseline = g.public.players[1].supply.reed;
        g.apply(normal()).unwrap();
        assert_eq!(g.public.players[0].house, House::Clay);
        assert_eq!(g.public.players[1].supply.reed, baseline + 1);
        while g.public.round < 11 {
            if g.public.active_player == 0
                && g.public.workers_placed[0] == 0
                && matches!(g.public.round, 9 | 10)
            {
                take(&mut g, Space::WesternQuarry);
            } else {
                fill(&mut g);
            }
        }
        assert_eq!(g.public.active_player, 0);
        let before = g.public.players[1].supply.reed;
        g.apply(normal()).unwrap();
        assert_eq!(g.public.players[0].house, House::Stone);
        assert_eq!(g.public.players[1].supply.reed, before + 1);
        check_replay(&g);
    }
}
