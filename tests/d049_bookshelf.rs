//! D049 Bookshelf: use the owner's printed prerequisite and the real occupation fee.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

const SHELF: &str = "D049";
const MARKER: &str = "fixture-r4-free-occupation";

fn minor(id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor { card_id: id.into() },
    }
}
fn occupation(space: Space, id: &str) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}
fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}
fn replay(g: &Game) {
    let saved = g.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert_eq!(g.state_hash(), restored.state_hash());
    assert!(restored.save_json().unwrap() == saved);
    assert_eq!(restored.log.events, g.log.events);
}
fn reject(g: &mut Game, a: Action) {
    let before = g.save_json().unwrap();
    assert!(g.validate_action(&a).is_err());
    assert!(g.apply_with_decisions(a).is_err());
    assert!(g.save_json().unwrap() == before);
}
fn other_seats(g: &mut Game, second: bool) {
    use Space::*;
    let spaces = if second {
        [DayLaborer, Grove, Hollow]
    } else {
        [ClayPit, ReedBank, Fishing]
    };
    for &space in spaces.iter().take(g.public.players.len() - 1) {
        g.apply(collect(space)).unwrap();
    }
}
// No player state is edited. The only optional fixture is a minor granting
// the existing free-occupation choice at the start of R4.
fn before_bookshelf(players: usize, patron: bool, wood: bool, marker: bool) -> Game {
    let mut set = card_set_for_game(players, true);
    if marker {
        set.definitions.push(CardDefinition {
            id: MARKER.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![2]),
                payloads: vec![RoundSpacePayload::Marker],
                action: Some(RoundSpaceAction::ChooseAction {
                    options: vec![RoundSpaceGrantedAction::FreeOccupation],
                }),
                from_supply: false,
            }],
        });
    }
    let deal = |kind, preferred: &[&str]| {
        let mut ids = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind)
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        for (i, &id) in preferred.iter().enumerate() {
            let j = ids.iter().position(|x| x == id).expect(id);
            ids.swap(i, j);
        }
        ids
    };
    let first = if players == 2 { "A085" } else { "D143" };
    let second = if players == 4 { "D164" } else { "A105" };
    let third = if patron {
        "D152"
    } else if players == 2 {
        "E110"
    } else {
        "D144"
    };
    let later = if players == 2 { "E118" } else { "D146" };
    let fourth = if players == 2 { "E098" } else { "D141" };
    let occupations = deal(
        CardKind::Occupation,
        &[first, second, third, fourth, later, "E107", "E117", "D100"],
    );
    let minors = deal(
        CardKind::MinorImprovement,
        &[SHELF, "B003", if marker { MARKER } else { "D066" }],
    );
    let hands = (0..players)
        .map(|seat| {
            let i = seat * 7;
            occupations[i..i + 7]
                .iter()
                .chain(&minors[i..i + 7])
                .cloned()
                .collect()
        })
        .collect();
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 2,
            ..Default::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    g.apply(occupation(Space::Lessons, first)).unwrap();
    other_seats(&mut g, false);
    let source = match (wood, players) {
        (true, 4) => Space::Copse,
        (true, _) => Space::Forest,
        (false, _) => Space::GrainSeeds,
    };
    g.apply(collect(source)).unwrap();
    other_seats(&mut g, true);
    g.apply(occupation(Space::Lessons, second)).unwrap();
    other_seats(&mut g, false);
    if wood {
        assert!(g.public.players[0].supply.wood > 0);
        reject(&mut g, minor(SHELF));
    }
    g.apply(if marker {
        minor(MARKER)
    } else {
        collect(Space::GrainSeeds)
    })
    .unwrap();
    other_seats(&mut g, true);
    g.apply(occupation(Space::Lessons, third)).unwrap();
    other_seats(&mut g, false);
    assert_eq!((g.public.round, g.public.active_player), (3, 0));
    assert_eq!(g.public.players[0].supply.food, 0);
    g
}
fn install(g: &mut Game) {
    let p = &g.public.players[0];
    let (wood, points) = (p.supply.wood, p.card_points);
    g.apply(minor(SHELF)).unwrap();
    let p = &g.public.players[0];
    assert_eq!(
        (p.supply.wood, p.supply.food, p.card_points),
        (wood - 1, 0, points + 1)
    );
    assert!(p.played_cards.iter().any(|id| id == SHELF));
    assert!(!g.cards.hands[1].iter().any(|id| id == SHELF));
}
#[test]
fn bookshelf_requires_three_occupations_and_one_wood() {
    for n in 2..=4 {
        assert!(card_set_for_game(n, false).definition(SHELF).is_none());
        let mut g = before_bookshelf(n, false, true, false);
        install(&mut g);
        other_seats(&mut g, true);
        assert_eq!((g.public.round, g.public.active_player), (4, 0));
        assert!(g.legal_spaces().contains(&Space::Lessons));
        let job = if n == 2 { "E118" } else { "D146" };
        g.apply(occupation(Space::Lessons, job)).unwrap();
        assert_eq!(g.public.players[0].supply.food, 2);
        replay(&g);
    }
    let mut g = before_bookshelf(4, false, false, false);
    assert_eq!(g.public.players[0].supply.wood, 0);
    reject(&mut g, minor(SHELF));
}
#[test]
fn owner_only_income_stacks_with_patron_for_lessons_and_moonshine() {
    for patron in [false, true] {
        let mut g = before_bookshelf(4, patron, true, false);
        assert_eq!(g.public.players[0].supply.wood, 1);
        install(&mut g);
        let mut other = g.clone();
        let before = other.public.players[1].supply.food;
        other
            .apply(occupation(Space::ExtraLessons, "D100"))
            .unwrap();
        assert_eq!(other.public.players[0].supply.food, 0);
        assert_eq!(other.public.players[1].supply.food, before - 1);
        replay(&other);
        other_seats(&mut g, true);
        let saved = g.save_json().unwrap();
        let income = if patron { 5 } else { 3 };
        for (action, fee) in [
            (occupation(Space::Lessons, "D141"), 1),
            (occupation(Space::ExtraLessons, "D141"), 2),
            (minor("B003"), 2),
        ] {
            let mut branch = Game::load_json(&saved).unwrap();
            reject(&mut branch, occupation(Space::Lessons, "D100"));
            let old_grain = branch.public.players[0].supply.grain;
            let via_minor = action.space == Space::MeetingPlace;
            branch.validate_action(&action).unwrap();
            assert!(branch.save_json().unwrap() == saved);
            let previous = branch.public.players[0].played_cards.clone();
            let dealt = branch.cards.hands[0].clone();
            branch.apply(action).unwrap();
            let p = &branch.public.players[0];
            let mut new_occupations = p
                .played_cards
                .iter()
                .filter(|id| !previous.contains(id))
                .filter(|id| branch.card_set.definition(id).unwrap().kind == CardKind::Occupation);
            let played = new_occupations.next().expect("one occupation was played");
            assert!(new_occupations.next().is_none());
            assert!(dealt.contains(played));
            if !via_minor {
                assert_eq!(played, "D141");
            }
            // D049 and Patron pay for any of the remaining occupations, but
            // only a drawn D141 grants this immediate grain.
            assert_eq!(
                (p.supply.food, p.supply.grain),
                (income - fee, old_grain + u32::from(played == "D141"))
            );
            assert_eq!(branch.cards.hands[1].iter().any(|x| x == "B003"), via_minor);
            replay(&branch);
        }
    }
}
#[test]
fn simultaneous_free_occupation_choice_commits_income_only_on_success() {
    let mut g = before_bookshelf(4, true, true, true);
    install(&mut g);
    for space in [Space::DayLaborer, Space::Grove] {
        g.apply(collect(space)).unwrap();
    }
    assert!(matches!(
        g.apply_with_decisions(collect(Space::Hollow)).unwrap(),
        Transition::Paused(_)
    ));
    let before = g.save_json().unwrap();
    let choice = |id: Option<&str>| PendingResolution::RoundSpace {
        entry: 0,
        detail: id.map(|s| occupation(Space::Lessons, s).detail),
    };
    assert!(g.resolve_pending_and_resume(choice(Some("D100"))).is_err());
    assert!(g.save_json().unwrap() == before);
    for yes in [false, true] {
        let mut branch = Game::load_json(&before).unwrap();
        branch
            .resolve_pending_and_resume(choice(yes.then_some("D146")))
            .unwrap();
        let p = &branch.public.players[0];
        assert_eq!(p.supply.food, if yes { 5 } else { 0 });
        assert_eq!(p.played_cards.iter().any(|x| x == "D146"), yes);
        replay(&branch);
    }
}
