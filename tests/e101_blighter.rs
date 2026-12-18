//! E101 scores unstarted stages once and bars all later occupations for its owner.
use agricola_re_ai::cards::{
    card_set_for_game, verified_basic_card_set, CardDefinition, CardEffect, CardKind,
    PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Improvement, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space,
};
use agricola_re_ai::pending::{PendingResolution, Transition};
use agricola_re_ai::policy::{CardChoiceDetails, DetailPolicy, SimpleDetails};
use agricola_re_ai::score::score_with_cards;
use agricola_re_ai::{Config, Game};

const BLIGHTER: &str = "E101";
const MARKER: &str = "fixture-free-occupation";

fn game(players: usize, marker: bool, moonshine_blighter: bool) -> Game {
    game_with_seed(players, marker, moonshine_blighter, 2)
}

fn game_with_seed(players: usize, marker: bool, moonshine_blighter: bool, seed: u64) -> Game {
    let mut set = card_set_for_game(players, true);
    if marker {
        // An actual action-bearing round reservation, without adding a card
        // to the production pool merely to make its grant type reachable.
        set.definitions.push(CardDefinition {
            id: MARKER.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1]),
                payloads: vec![RoundSpacePayload::Marker],
                action: Some(RoundSpaceAction::ChooseAction {
                    options: vec![RoundSpaceGrantedAction::FreeOccupation],
                }),
                from_supply: false,
            }],
        });
    }
    let deal = |kind, first: &[&str], only_later_occupations: bool| {
        let mut ids: Vec<String> = first.iter().copied().map(String::from).collect();
        let mut remainder = set.definitions.iter().filter(|c| {
            c.kind == kind
                && !first.contains(&c.id.as_str())
                && (!only_later_occupations || c.id.as_str() > BLIGHTER)
        });
        ids.extend(
            remainder
                .by_ref()
                .take(7 - first.len())
                .map(|c| c.id.clone()),
        );
        assert_eq!(ids.len(), 7);
        ids.extend(
            set.definitions
                .iter()
                .filter(|c| c.kind == kind && !first.contains(&c.id.as_str()))
                .filter(|c| !ids[..7].contains(&c.id))
                .map(|c| c.id.clone())
                .take(players * 7 - 7)
                .collect::<Vec<_>>(),
        );
        ids
    };
    let occupations = if moonshine_blighter {
        deal(CardKind::Occupation, &[BLIGHTER], true)
    } else if players == 4 {
        deal(CardKind::Occupation, &[BLIGHTER, "D152", "E107"], false)
    } else {
        deal(CardKind::Occupation, &[BLIGHTER, "E107"], false)
    };
    let minors = deal(
        CardKind::MinorImprovement,
        if marker {
            &[MARKER, "B003", "D066"]
        } else {
            &["B003", "D066", "A033"]
        },
        false,
    );
    let hands = (0..players)
        .map(|seat| {
            let from = seat * 7;
            occupations[from..from + 7]
                .iter()
                .chain(&minors[from..from + 7])
                .cloned()
                .collect()
        })
        .collect();
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn occupation(space: Space, id: &str) -> Action {
    Action {
        space,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}

fn minor(id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor { card_id: id.into() },
    }
}

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn work(g: &mut Game, a: Action) {
    let label = format!("r{} p{} {a:?}", g.public.round, g.public.active_player);
    g.apply(a).unwrap_or_else(|e| panic!("{label}: {e}"));
}

fn filler(g: &Game) -> Action {
    let legal = g.legal_spaces();
    collect(
        [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ReedBank,
            Space::ClayPit,
            Space::Grove,
            Space::Copse,
            Space::Hollow,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|s| legal.contains(s))
        .expect("another harmless worker placement"),
    )
}

fn fill(g: &mut Game) {
    let a = filler(g);
    work(g, a);
}

fn finish_round(g: &mut Game) {
    let r = g.public.round;
    while g.public.round == r && !g.public.finished {
        fill(g);
    }
}

fn assert_replay(g: &Game) {
    let bytes = g.save_json().unwrap();
    let replayed = Game::load_json(&bytes).unwrap();
    assert!(bytes == replayed.save_json().unwrap());
    assert_eq!(g.log.events, replayed.log.events);
    assert_eq!(g.pending(), replayed.pending());
}

fn score(g: &Game, seat: usize) -> i32 {
    score_with_cards(&g.public.players[seat], &g.card_set).categories["bonus_points"]
}

#[test]
fn printed_player_count_leaves_the_standard_pool_unchanged() {
    for players in 2..=4 {
        let experimental = card_set_for_game(players, true);
        let card = experimental.definition(BLIGHTER).unwrap();
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.points, 0);
        assert!(card.cost.is_empty());
        assert!(card_set_for_game(players, false)
            .definition(BLIGHTER)
            .is_none());
    }
    assert_eq!(verified_basic_card_set(2).unwrap().definitions.len(), 59);
}

#[test]
fn every_round_scores_only_unstarted_stages_including_zero_in_round_fourteen() {
    let mut original = game(2, false, false);
    for (i, expected) in [5, 5, 5, 5, 4, 4, 4, 3, 3, 2, 2, 1, 1, 0]
        .into_iter()
        .enumerate()
    {
        assert_eq!(usize::from(original.public.round), i + 1);
        assert_eq!(original.public.active_player, 0);
        assert_eq!(score(&original, 0), 0);
        let action = occupation(Space::Lessons, BLIGHTER);
        original.validate_action(&action).unwrap();
        let mut played = original.clone();
        work(&mut played, action);
        assert_eq!(score(&played, 0), expected);
        assert_eq!(score(&played, 1), 0);
        // The occupation restriction still activates, even when the
        // separate award has no points to give.
        let expected_uses = 1 + u32::from(expected > 0);
        assert_eq!(
            played.public.card_uses.get("E101:CardPlayed"),
            Some(&expected_uses)
        );
        assert_eq!(
            played.event_budget,
            agricola_re_ai::model::DEFAULT_EVENT_BUDGET - expected_uses
        );
        assert!(played.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == BLIGHTER));
        assert_replay(&played);
        finish_round(&mut played);
        assert_eq!(score(&played, 0), expected);
        assert_replay(&played);
        if i == 13 {
            assert!(played.public.finished);
        }
        finish_round(&mut original);
    }
}

#[test]
fn only_the_owner_loses_both_lessons_but_keeps_both_kinds_of_improvement() {
    for players in 2..=4 {
        let mut g = game(players, false, false);
        work(&mut g, occupation(Space::Lessons, BLIGHTER));
        finish_round(&mut g);
        let before = g.save_json().unwrap();
        let obs = g.observation(0).unwrap();
        for space in [Space::Lessons, Space::ExtraLessons] {
            if space == Space::ExtraLessons && !g.available_spaces().contains(&space) {
                assert_eq!(players, 2);
                continue;
            }
            assert!(g.available_spaces().contains(&space));
            assert!(!g.legal_spaces().contains(&space));
            assert!(g.detail_hints(space).occupations.is_empty());
            assert!(SimpleDetails.produce(&obs, space).is_none());
            assert!(CardChoiceDetails.produce(&obs, space).is_none());
            let a = occupation(space, "E107");
            assert!(g.validate_action(&a).is_err());
            assert!(g.apply_with_decisions(a).is_err());
            assert!(g.save_json().unwrap() == before);
        }
        work(&mut g, minor("D066"));
        assert!(g.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D066"));
        let other = g.cards.hands[1]
            .iter()
            .find(|id| {
                g.card_set.definition(id).unwrap().kind == CardKind::Occupation
                    && g.validate_action(&occupation(Space::Lessons, id)).is_ok()
            })
            .unwrap()
            .clone();
        work(&mut g, occupation(Space::Lessons, &other));
        assert!(g.public.players[1].played_cards.contains(&other));
        assert_replay(&g);
    }

    let mut g = game(2, false, false);
    let second_turn = [
        (Space::Farmland, Detail::Plow { cell: 10 }),
        (Space::DayLaborer, Detail::None),
        (Space::Lessons, occupation(Space::Lessons, BLIGHTER).detail),
        (Space::ClayPit, Detail::None),
        (
            Space::Fencing,
            Detail::Fence {
                pastures: vec![vec![1, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14]],
            },
        ),
    ];
    for (space, detail) in second_turn {
        work(&mut g, collect(Space::Forest));
        work(&mut g, collect(Space::ReedBank));
        work(&mut g, Action { space, detail });
        work(&mut g, collect(Space::Fishing));
    }
    assert_eq!((g.public.round, g.public.active_player), (6, 0));
    work(&mut g, minor("A033"));
    // E101 gave five in R3; Big Country legitimately adds eight in R6.
    assert_eq!(score(&g, 0), 13);
    assert_replay(&g);
    finish_round(&mut g);
    let oven = Action {
        space: Space::MajorImprovement,
        detail: Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    };
    work(&mut g, oven);
    assert!(g.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert_eq!(score(&g, 0), 13);
    assert_replay(&g);
}

fn resolve_moonshine(
    g: &mut Game,
    decision: agricola_re_ai::card_events::MoonshineDecision,
) -> Result<agricola_re_ai::card_events::EffectResult, String> {
    use agricola_re_ai::card_events::{handle_moonshine, DispatchContext};
    let seats = g.public.players.len();
    handle_moonshine(
        &mut DispatchContext {
            card_set: &g.card_set,
            player: &mut g.public.players[0],
            card_accumulations: &mut g.public.card_accumulations,
            cards: &mut g.cards,
            improvement_market: &mut g.public.improvement_market,
            delayed_well: &mut Default::default(),
            round: g.public.round,
            start_player: g.public.start_player,
            used_spaces: &g.public.used,
            accumulations: None,
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget: &mut 100,
            card_uses: &mut g.public.card_uses,
            card_uses_game: &mut g.public.card_uses_game,
            card_use_limits: &Default::default(),
            pending: &mut None,
            actor: 0,
            card_owner: 0,
            beneficiary: 0,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 1,
        },
        2,
        seats,
        decision,
    )
}

#[test]
fn moonshine_pays_for_blighter_at_the_current_round_and_passes_if_blocked() {
    use agricola_re_ai::pending::PendingKind;
    let (onset, before) = (0..64)
        .find_map(|seed| {
            let mut game = game_with_seed(2, false, true, seed);
            while game.public.round < 5 {
                finish_round(&mut game);
            }
            let before = game.public.players[0].supply.food;
            assert!(before >= 2);
            let Transition::Paused(offer) = game.apply_with_decisions(minor("B003")).unwrap()
            else {
                return None;
            };
            let PendingKind::Custom {
                source_card,
                payload,
            } = &offer.kind
            else {
                return None;
            };
            if source_card != "B003" || payload["draw"]["card_id"] != BLIGHTER {
                return None;
            }
            game.resolve_pending_and_resume(PendingResolution::Custom {
                payload: serde_json::json!({"pay":true}),
            })
            .unwrap();
            Some((game, before))
        })
        .expect("real deal whose Moonshine draw is E101");
    assert_eq!(onset.public.players[0].supply.food, before - 2);
    assert_eq!(score(&onset, 0), 4);
    assert!(onset.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == BLIGHTER));
    assert_replay(&onset);

    // Patron is already owned, so even an otherwise-funded B003 play must pass
    // exactly its drawn occupation, without crediting the blocked payment.
    let mut g = game(4, false, false);
    work(&mut g, occupation(Space::Lessons, "D152"));
    for _ in 0..3 {
        fill(&mut g);
    }
    work(&mut g, occupation(Space::ExtraLessons, BLIGHTER));
    finish_round(&mut g);
    let drawn = g.cards.hands[0]
        .iter()
        .filter(|id| g.card_set.definition(id).unwrap().kind == CardKind::Occupation)
        .min()
        .unwrap()
        .clone();
    let bytes = g.save_json().unwrap();
    let food = g.public.players[0].supply.food;
    // The explicit lower-level decisions must not silently turn Pay into Pass.
    use agricola_re_ai::card_events::MoonshineDecision;
    let mut explicit = g.clone();
    assert!(resolve_moonshine(&mut explicit, MoonshineDecision::Pay)
        .unwrap_err()
        .contains("cannot play another occupation"));
    assert!(explicit.save_json().unwrap() == bytes);
    resolve_moonshine(&mut explicit, MoonshineDecision::Pass).unwrap();
    assert_eq!(explicit.public.players[0], g.public.players[0]);
    assert!(explicit.cards.hands[1].contains(&drawn));
    assert!(!explicit.cards.hands[0].contains(&drawn));

    g.validate_action(&minor("B003")).unwrap();
    assert!(g.save_json().unwrap() == bytes);
    let Transition::Paused(offer) = g.apply_with_decisions(minor("B003")).unwrap() else {
        panic!("expected B003 owner decision");
    };
    let PendingKind::Custom {
        source_card,
        payload,
    } = &offer.kind
    else {
        panic!("expected B003 private draw");
    };
    assert_eq!(source_card, "B003");
    assert_eq!(payload["draw"]["pay_available"], false);
    let drawn = payload["draw"]["card_id"].as_str().unwrap().to_owned();
    g.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"pay":false}),
    })
    .unwrap();
    assert_eq!(g.public.players[0].supply.food, food);
    assert_eq!(score(&g, 0), 5);
    assert!(g.cards.hands[1].contains(&drawn));
    assert!(g.cards.hands[1].iter().any(|id| id == "B003"));
    assert!(!g.cards.hands[0].contains(&drawn));
    assert!(!g.public.players[0].played_cards.contains(&drawn));
    assert_replay(&g);
}

#[test]
fn free_occupation_requires_the_same_permission_and_preserves_a_refused_pending() {
    for locked in [false, true] {
        let mut g = game(4, true, false);
        work(
            &mut g,
            if locked {
                occupation(Space::Lessons, BLIGHTER)
            } else {
                collect(Space::Forest)
            },
        );
        for _ in 0..3 {
            fill(&mut g);
        }
        work(&mut g, minor(MARKER));
        for _ in 0..2 {
            fill(&mut g);
        }
        let last = filler(&g);
        assert!(matches!(
            g.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        assert_replay(&g);
        let bytes = g.save_json().unwrap();
        let accepted = g.resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(occupation(Space::Lessons, "E107").detail),
        });
        if locked {
            assert!(accepted
                .unwrap_err()
                .contains("cannot play another occupation"));
            assert!(g.save_json().unwrap() == bytes);
            g.resolve_pending_and_resume(PendingResolution::RoundSpace {
                entry: 0,
                detail: None,
            })
            .unwrap();
        } else {
            accepted.unwrap();
        }
        assert_eq!(
            g.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "E107"),
            !locked
        );
        assert!(g.pending().is_none());
        assert_replay(&g);
    }
}

#[test]
fn stored_bonus_is_verified_for_each_seat_even_without_prodigy() {
    let g = game(2, false, false);
    // Remove E098 from the definition set and deal again; both use the same
    // pool from a recorded setup, so no fixture mutates accepted play history.
    let mut set = (*g.card_set).clone();
    set.definitions.retain(|d| d.id != "E098");
    let mut hands = g.cards.hands.clone();
    if let Some((p, i)) = hands
        .iter()
        .enumerate()
        .find_map(|(seat, h)| h.iter().position(|id| id == "E098").map(|i| (seat, i)))
    {
        hands[p][i] = set
            .definitions
            .iter()
            .find(|d| {
                d.kind == CardKind::Occupation && !hands.iter().flatten().any(|id| id == &d.id)
            })
            .unwrap()
            .id
            .clone();
    }
    let mut g = Game::with_cards_and_hands_with_start_player(g.config, set, hands, 0).unwrap();
    assert_replay(&g);
    work(&mut g, occupation(Space::Lessons, BLIGHTER));
    assert_replay(&g);
    g.public.players[0].bonus_points -= 1;
    g.public.players[1].bonus_points += 1;
    assert!(Game::load_json(&g.save_json().unwrap())
        .unwrap_err()
        .contains("saved bonus points differ from logged action replay"));
}
