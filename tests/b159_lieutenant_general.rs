//! B159 and A105: transactions are exercised through real actions, not by editing the board.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload, Space, Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::score::score_with_cards;
use agricola_re_ai::{Config, Game};
use Space::*;

fn minor(id: &str) -> Action {
    Action {
        space: MeetingPlace,
        detail: Detail::PlayMinor { card_id: id.into() },
    }
}

fn occupation(id: &str) -> Action {
    Action {
        space: Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn field(cell: usize) -> Action {
    Action {
        space: Farmland,
        detail: Detail::Plow { cell },
    }
}
const GRANT: &str = "fixture-r2-extra";
fn game(minors: &[&str], extra: Option<RoundSpaceAction>, second_owner: bool) -> Game {
    game_with_a105(minors, extra, second_owner, None)
}

fn game_with_a105(
    minors: &[&str],
    extra: Option<RoundSpaceAction>,
    second_owner: bool,
    barrow: Option<usize>,
) -> Game {
    game_with_a105_or_b021(minors, extra, second_owner, barrow, false)
}

fn game_with_a105_or_b021(
    minors: &[&str],
    extra: Option<RoundSpaceAction>,
    second_owner: bool,
    barrow: Option<usize>,
    b021_for_b159: bool,
) -> Game {
    let mut set = card_set_for_game(4, true);
    // One real B159 plus an optional second independent listener for the
    // multiple-owner test. Only the fixture uses a second copy of the rule.
    if second_owner {
        let mut copy = set.definition("B159").unwrap().clone();
        copy.id = "fixture-shadow".into();
        for eff in &mut copy.effects {
            if let CardEffect::Passive {
                rule: agricola_re_ai::cards::PassiveRule::OtherFieldGain(t),
            } = eff
            {
                t.source_card = copy.id.clone();
            }
        }
        set.definitions.push(copy);
    }
    if let Some(kind) = extra {
        let payload = if matches!(kind, RoundSpaceAction::Plow { .. }) {
            RoundSpacePayload::FieldTile
        } else {
            RoundSpacePayload::Marker
        };
        set.definitions.push(CardDefinition {
            id: GRANT.into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            use_limit: None,
            post_play: PostPlayDestination::PlayedArea,
            effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1]),
                payloads: vec![payload],
                action: Some(kind),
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
    let mut o = deal(CardKind::Occupation, &["D143", "D164"]);
    let k = o.iter().position(|x| x == "B159").unwrap();
    o.swap(7, k);
    if second_owner {
        let k = o.iter().position(|x| x == "fixture-shadow").unwrap();
        o.swap(14, k);
    }
    if let Some(seat) = barrow {
        let k = o.iter().position(|x| x == "A105").unwrap();
        o.swap(seat * 7 + 2, k);
    }
    let mut m = deal(CardKind::MinorImprovement, minors);
    if b021_for_b159 {
        let index = m.iter().position(|id| id == "B021").unwrap();
        m.swap(7, index);
    }
    let hands = (0..4)
        .map(|seat| {
            let i = seat * 7;
            o[i..i + 7].iter().chain(&m[i..i + 7]).cloned().collect()
        })
        .collect();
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

fn physical(g: &Game, p: usize) -> Vec<usize> {
    let player = &g.public.players[p];
    player
        .farm
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            matches!(c.tile, Tile::Field { .. }) && !player.vegetable_only_fields.contains(i)
        })
        .map(|(i, _)| i)
        .collect()
}

fn check_replay(g: &Game, label: &str) {
    let bytes = g.save_json().unwrap();
    let restored = Game::load_json(&bytes).unwrap_or_else(|e| panic!("{label} restore: {e}"));
    assert!(
        bytes == restored.save_json().unwrap(),
        "{label}: restore bytes"
    );
    assert_eq!(g.state_hash(), restored.state_hash());
    assert_eq!(g.pending(), restored.pending());
    assert_eq!(g.log.events, restored.log.events);
    for (p, r) in g.public.players.iter().zip(&restored.public.players) {
        assert_eq!(
            score_with_cards(agricola_re_ai::score::ScoringInput::new(p, g.cards.hands[p.id].len()), &g.card_set),
            score_with_cards(agricola_re_ai::score::ScoringInput::new(r, restored.cards.hands[r.id].len()), &restored.card_set)
        );
    }
}

fn act(g: &mut Game, x: Action) {
    let h = format!("r{} p{} {:?}", g.public.round, g.public.active_player, x);
    g.apply(x).unwrap_or_else(|e| panic!("{h}: {e}"));
}

fn food(g: &Game, p: usize) -> u32 {
    g.public.players[p].supply.food
}

fn grain(g: &Game, p: usize) -> u32 {
    g.public.players[p].supply.grain
}
// Our hand and choices use seat zero. Seat one plays the real B159 in
// round one. Seat two only learns the extra rule in the multi-owner fixture.
fn other_seats(g: &mut Game, second: bool) {
    if second {
        for space in [DayLaborer, Grove, Hollow] {
            act(g, collect(space));
        }
        return;
    }
    let lesson = |g: &Game, id: &str| {
        let mut action = occupation(id);
        if g.public.used.contains(&Lessons) {
            action.space = ExtraLessons;
        }
        action
    };
    let one = if g.public.round == 1 {
        lesson(g, "B159")
    } else {
        collect(ClayPit)
    };
    act(g, one);
    let two = if g.public.round == 2 && g.cards.hands[2].iter().any(|id| id == "fixture-shadow") {
        lesson(g, "fixture-shadow")
    } else {
        collect(ReedBank)
    };
    act(g, two);
    act(g, collect(Fishing));
}

fn play_round(g: &mut Game, x: Action, y: Action) {
    act(g, x);
    other_seats(g, false);
    act(g, y);
    other_seats(g, true)
}

fn expect_food(g: &mut Game, delta: u32, f: impl FnOnce(&mut Game)) {
    let before = food(g, 1);
    let old = grain(g, 1);
    f(g);
    assert_eq!(food(g, 1), before + delta);
    assert_eq!(grain(g, 1), old);
}

fn choose(site_indices: Vec<usize>) -> PendingResolution {
    PendingResolution::PlowFields { site_indices }
}

#[test]
fn simultaneous_automatic_delivery_uses_placement_order() {
    let mut g = game(&["A019", "B020"], None, false);
    play_round(&mut g, collect(Forest), minor("B020"));
    expect_food(&mut g, 0, |g| act(g, field(14)));
    other_seats(&mut g, false);
    act(&mut g, collect(Forest));
    other_seats(&mut g, true);
    play_round(&mut g, collect(Forest), minor("A019"));
    for _ in 4..7 {
        play_round(&mut g, collect(Forest), collect(GrainSeeds))
    }
    act(&mut g, collect(Forest));
    other_seats(&mut g, false);
    act(&mut g, collect(GrainSeeds));
    act(&mut g, collect(DayLaborer));
    act(&mut g, collect(Grove));
    check_replay(&g, "before-delivery");
    assert_eq!(physical(&g, 0), vec![14]);
    let pre = food(&g, 1);
    act(&mut g, collect(Hollow));
    assert_eq!(g.public.round, 8);
    assert_eq!(physical(&g, 0), vec![4, 9, 14]);
    // R7 feeds two adults. R8 must place 9 then 4: the reverse would pay once.
    assert_eq!(food(&g, 1), pre - 4 + 2);
    check_replay(&g, "delivery");
}

#[test]
fn wheel_order_decline_and_invalid_input_are_atomic() {
    let mut g = game(&["A018"], None, false);
    play_round(&mut g, occupation("D143"), collect(Forest));
    play_round(&mut g, occupation("D164"), minor("A018"));
    expect_food(&mut g, 0, |g| {
        assert!(matches!(
            g.apply_with_decisions(field(8)).unwrap(),
            Transition::Paused(_)
        ))
    });
    if let PendingKind::ChooseTriggerOrder { triggers, .. } = &g.pending().unwrap().kind {
        let chosen_order = (0..triggers.len()).collect();
        assert!(matches!(
            g.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
                .unwrap(),
            Transition::Paused(_)
        ))
    }
    check_replay(&g, "wheel-pending");
    let sites = match &g.pending().unwrap().kind {
        PendingKind::PlowFields { valid_sites, .. } => valid_sites.clone(),
        x => panic!("{x:?}"),
    };
    let b = sites.len() - 1;
    let bytes = g.save_json().unwrap();
    assert!(g.resolve_pending_and_resume(choose(vec![b, b])).is_err());
    assert!(bytes == g.save_json().unwrap());
    let mut other = Game::load_json(&bytes).unwrap();
    expect_food(&mut other, 0, |g| {
        g.resolve_pending_and_resume(choose(vec![])).unwrap();
    });
    check_replay(&other, "wheel-decline");
    expect_food(&mut g, 2, |g| {
        g.resolve_pending_and_resume(choose(vec![b, 0])).unwrap();
    });
    assert_eq!(physical(&g, 0), vec![3, 8, 13]);
    check_replay(&g, "wheel-2");
}

#[test]
fn granted_plow_and_nested_minor_pay_once() {
    for nested in [false, true] {
        let kind = if nested {
            RoundSpaceAction::ChooseAction {
                options: vec![RoundSpaceGrantedAction::MinorImprovement],
            }
        } else {
            RoundSpaceAction::Plow { food_cost: 0 }
        };
        let mut g = game(&[GRANT, "A002"], Some(kind), false);
        act(&mut g, field(14));
        other_seats(&mut g, false);
        act(&mut g, minor(GRANT));
        act(&mut g, collect(DayLaborer));
        act(&mut g, collect(Grove));
        assert!(matches!(
            g.apply_with_decisions(collect(Hollow)).unwrap(),
            Transition::Paused(_)
        ));
        check_replay(&g, &format!("grant-{nested}-pending"));
        let before = g.save_json().unwrap();
        let choice = |detail| PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(detail),
        };
        assert!(g
            .resolve_pending_and_resume(choice(Detail::Plow { cell: 14 }))
            .is_err());
        assert!(before == g.save_json().unwrap());
        let detail = if nested {
            minor("A002").detail
        } else {
            field(9).detail
        };
        expect_food(&mut g, 1, |g| {
            g.resolve_pending_and_resume(choice(detail)).unwrap();
        });
        assert_eq!(physical(&g, 0), vec![9, 14]);
        check_replay(&g, &format!("grant-{nested}-final"));
    }
}

#[test]
fn a_card_field_neither_triggers_nor_provides_adjacency() {
    for earlier in [false, true] {
        let mut g = game(&["B068"], None, false);
        play_round(
            &mut g,
            occupation("D143"),
            if earlier { field(14) } else { collect(Forest) },
        );
        act(&mut g, occupation("D164"));
        other_seats(&mut g, false);
        expect_food(&mut g, 0, |g| act(g, minor("B068")));
        check_replay(&g, "virtual placement");
        if earlier {
            assert!(g.public.players[0].vegetable_only_fields.contains(&9));
            continue;
        }
        assert!(physical(&g, 0).is_empty());
        assert!(g.public.players[0].vegetable_only_fields.contains(&1));
        other_seats(&mut g, true);
        expect_food(&mut g, 0, |g| act(g, field(2)));
        other_seats(&mut g, false);
        act(&mut g, collect(Forest));
        other_seats(&mut g, true);
        expect_food(&mut g, 1, |g| act(g, field(3)));
        check_replay(&g, "virtual neighbor");
    }
}

#[test]
fn beanfield_save_cannot_change_which_crop_is_legal() {
    let mut g = game(&["B068"], None, false);
    play_round(&mut g, occupation("D143"), field(14));
    act(&mut g, occupation("D164"));
    other_seats(&mut g, false);
    expect_food(&mut g, 0, |g| act(g, minor("B068")));
    let bean = *g.public.players[0]
        .vegetable_only_fields
        .iter()
        .next()
        .unwrap();
    assert_ne!(bean, 14);
    check_replay(&g, "original Beanfield");

    for remove_bean in [true, false] {
        let mut edited = g.clone();
        let restricted = &mut edited.public.players[0].vegetable_only_fields;
        if remove_bean {
            restricted.remove(&bean);
        } else {
            restricted.insert(14);
        }
        edited.validate().expect("empty fields have valid shape");
        assert_eq!(edited.state_hash(), g.state_hash());
        let save = edited.save_json().unwrap();
        assert_eq!(
            Game::load_json(&save).err().as_deref(),
            Some("saved vegetable-only fields differ from logged action replay")
        );
    }

    let mut invalid = g.clone();
    invalid.public.players[0].farm[bean].tile = Tile::Field {
        crop: Some(agricola_re_ai::model::Crop::Grain),
        remaining: 1,
    };
    assert_eq!(
        invalid.validate().err().as_deref(),
        Some("grain on a vegetable-only field")
    );
    assert_eq!(
        Game::load_json(&invalid.save_json().unwrap())
            .err()
            .as_deref(),
        Some("grain on a vegetable-only field")
    );
}

#[test]
fn each_active_owner_receives_one_reward() {
    let mut g = game(&[], None, true);
    play_round(&mut g, collect(Forest), collect(GrainSeeds));
    act(&mut g, field(14));
    other_seats(&mut g, false);
    act(&mut g, collect(Forest));
    other_seats(&mut g, true);
    assert!(g.public.players[2]
        .played_cards
        .iter()
        .any(|id| id == "fixture-shadow"));
    let elem = |g: &Game| [food(g, 0), food(g, 1), food(g, 2), food(g, 3)];
    let initial = elem(&g);
    let bytes = g.save_json().unwrap();
    g.validate_action(&field(9)).unwrap();
    assert!(bytes == g.save_json().unwrap());
    act(&mut g, field(9));
    let mut expected = initial;
    expected[1] += 1;
    expected[2] += 1;
    assert_eq!(elem(&g), expected);
    check_replay(&g, "multiple owners");
}

#[test]
fn b159_final_grain_is_one_b021_receipt_but_earlier_food_is_not() {
    use agricola_re_ai::model::Good;
    let mut g = game_with_a105_or_b021(&[], None, false, None, true);
    act(&mut g, collect(GrainSeeds));
    other_seats(&mut g, false); // seat 1 legally plays B159 at Lessons
    act(&mut g, field(14));
    for space in [Forest, Grove, Hollow] {
        act(&mut g, collect(space));
    }
    assert_eq!(g.public.round, 2);
    act(&mut g, collect(Forest));
    assert_eq!(g.public.active_player, 1);
    act(&mut g, minor("B021")); // the Forest wood pays, B159 meets occupation 1
    for space in [ReedBank, Fishing, GrainSeeds, DayLaborer, Grove, Hollow] {
        act(&mut g, collect(space));
    }
    assert_eq!((g.public.round, g.public.active_player), (3, 1));
    // Take Meeting Place from seat 1 to return to the usual seat order.
    for space in [
        ClayPit,
        ReedBank,
        Fishing,
        MeetingPlace,
        DayLaborer,
        Grove,
        Hollow,
        Forest,
    ] {
        act(&mut g, collect(space));
    }
    let left = |g: &Game| g.public.card_accumulations[&1]["B021"][&Good::Food];
    for _ in 4..13 {
        play_round(&mut g, collect(Forest), collect(GrainSeeds));
    }
    assert_eq!((g.public.round, g.public.active_player), (13, 0));
    assert_eq!(left(&g), 4);
    expect_food(&mut g, 1, |g| act(g, field(9)));
    assert_eq!(left(&g), 4, "ordinary B159 food is not a grain event");
    other_seats(&mut g, false);
    act(&mut g, collect(GrainSeeds));
    other_seats(&mut g, true);
    assert_eq!((g.public.round, g.public.active_player), (14, 0));
    g = Game::load_json(&g.save_json().unwrap()).unwrap();
    let before = (food(&g, 1), grain(&g, 1));
    let save = g.save_json().unwrap();
    g.validate_action(&field(4)).unwrap();
    assert_eq!(
        g.save_json().unwrap(),
        save,
        "preview must not consume B021"
    );
    act(&mut g, field(4));
    assert_eq!((food(&g, 1), grain(&g, 1)), (before.0 + 1, before.1 + 1));
    assert_eq!(left(&g), 3, "the other-seat grain reward is one receipt");
    check_replay(&g, "B159 final grain -> B021");
}

#[test]
fn ordinary_food_and_final_grain_match_preview_and_score() {
    let mut g = game(&[], None, false);
    for r in 1..=14 {
        assert_eq!(g.public.round, r);
        act(&mut g, collect(Forest));
        other_seats(&mut g, false);
        act(&mut g, collect(GrainSeeds));
        act(&mut g, collect(DayLaborer));
        act(&mut g, collect(Grove));
        if r == 1 {
            expect_food(&mut g, 0, |g| act(g, field(14)));
            continue;
        }
        // B159-normal: an ordinary round-five receipt.
        if r == 5 {
            expect_food(&mut g, 1, |g| act(g, field(8)));
            continue;
        }
        if r != 4 && r != 14 {
            act(&mut g, collect(Hollow));
            continue;
        }
        // Compare otherwise identical final workers with and without plowing.
        // B159-round14 replaces food with grain; the first grain is worth 2 VP.
        let i = if r == 4 { 9 } else { 4 };
        let mut alt = g.clone();
        let json = g.save_json().unwrap();
        let before = (food(&g, 1), grain(&g, 1));
        let projected = g.preview_harvest(&field(i), None).unwrap();
        let predicted = &projected.players[1].supply;
        let df = if r == 4 { 1 } else { 0 };
        let dg = if r == 14 { 1 } else { 0 };
        assert_eq!(
            (predicted.food, predicted.grain),
            (before.0 + df, before.1 + dg)
        );
        assert!(json == g.save_json().unwrap());
        act(&mut alt, collect(Hollow));
        act(&mut g, field(i));
        assert_eq!(
            (food(&g, 1), grain(&g, 1)),
            (food(&alt, 1) + df, grain(&alt, 1) + dg)
        );
        assert_eq!(
            score_with_cards(agricola_re_ai::score::ScoringInput::new(&g.public.players[1], g.cards.hands[1].len()), &g.card_set),
            score_with_cards(agricola_re_ai::score::ScoringInput::new(&projected.players[1], g.cards.hands[1].len()), &g.card_set)
        );
        let pts = |game: &Game| score_with_cards(agricola_re_ai::score::ScoringInput::new(&game.public.players[1], game.cards.hands[1].len()), &game.card_set).total;
        assert_eq!(pts(&g) - pts(&alt), if r == 14 { 2 } else { 0 });
        check_replay(&g, &format!("r{r}"));
    }
}

#[test]
fn no_reward_for_owners_own_tile() {
    let mut g = game(&[], None, false);
    act(&mut g, collect(Forest));
    other_seats(&mut g, false);
    act(&mut g, collect(GrainSeeds));
    act(&mut g, field(8));
    act(&mut g, collect(Grove));
    act(&mut g, collect(Hollow));
    act(&mut g, collect(Forest));
    expect_food(&mut g, 0, |g| act(g, field(9)));
    check_replay(&g, "self");
}

#[test]
fn forest_plow_pays_only_for_confirmed_pending() {
    let mut g = game(&["B017"], None, false);
    play_round(&mut g, collect(Forest), minor("B017"));
    act(&mut g, field(14));
    other_seats(&mut g, false);
    expect_food(&mut g, 0, |g| {
        assert!(matches!(
            g.apply_with_decisions(collect(Forest)).unwrap(),
            Transition::Paused(_)
        ))
    });
    check_replay(&g, "B017-pending");
    let mut d = Game::load_json(&g.save_json().unwrap()).unwrap();
    let response = |b: bool| PendingResolution::Custom {
        payload: serde_json::json!({"confirmed":b}),
    };
    expect_food(&mut d, 0, |g| {
        g.resolve_pending_and_resume(response(false)).unwrap();
    });
    assert_eq!(physical(&d, 0), vec![14]);
    check_replay(&d, "B017-declined");
    expect_food(&mut g, 1, |g| {
        g.resolve_pending_and_resume(response(true)).unwrap();
    });
    assert_eq!(physical(&g, 0), vec![9, 14]);
    check_replay(&g, "B017-accepted");
}

#[test]
fn before_sow_pays_once_and_resumes_planting() {
    use agricola_re_ai::{engine::Plant, model::Crop};
    let mut g = game(&["D017"], None, false);
    play_round(&mut g, collect(Forest), minor("D017"));
    play_round(&mut g, field(14), collect(GrainSeeds));
    act(&mut g, collect(DayLaborer));
    other_seats(&mut g, false);
    act(&mut g, collect(Forest));
    for s in [GrainSeeds, Grove, Hollow] {
        act(&mut g, collect(s));
    }
    let sow = Action {
        space: GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 14,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    };
    expect_food(&mut g, 0, |g| {
        assert!(matches!(
            g.apply_with_decisions(sow).unwrap(),
            Transition::Paused(_)
        ));
    });
    check_replay(&g, "D017-pending");
    let mut d = Game::load_json(&g.save_json().unwrap()).unwrap();
    expect_food(&mut d, 0, |g| {
        g.resolve_pending_and_resume(choose(vec![])).unwrap();
    });
    assert_eq!(physical(&d, 0), vec![14]);
    check_replay(&d, "D017-declined");
    expect_food(&mut g, 1, |g| {
        g.resolve_pending_and_resume(choose(vec![0])).unwrap();
    });
    assert_eq!(physical(&g, 0), vec![9, 14]);
    check_replay(&g, "D017-accepted");
    for p in [&g, &d] {
        assert!(matches!(
            p.public.players[0].farm[14].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ));
    }
}

#[test]
fn only_the_four_player_experimental_pool_contains_b159() {
    for players in 2..=4 {
        assert_eq!(
            card_set_for_game(players, true)
                .definition("B159")
                .is_some(),
            players == 4
        );
        assert!(card_set_for_game(players, false)
            .definition("B159")
            .is_none());
    }
    assert_eq!(
        agricola_re_ai::cards::verified_basic_card_set(2)
            .unwrap()
            .definitions
            .len(),
        58
    );
}

#[test]
fn a020_reserved_plow_keeps_the_chosen_order_with_an_empty_payment_plan() {
    let mut root = game(
        &[GRANT, "A020"],
        Some(RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::MinorImprovement],
        }),
        false,
    );
    act(&mut root, collect(GrainSeeds));
    other_seats(&mut root, false);
    act(&mut root, minor(GRANT));
    act(&mut root, collect(DayLaborer));
    act(&mut root, collect(Grove));
    assert!(matches!(
        root.apply_with_decisions(collect(Hollow)).unwrap(),
        Transition::Paused(_)
    ));
    assert_eq!(root.public.round, 2);
    let pending_save = root.save_json().unwrap();
    check_replay(&root, "A020 reservation before choice");
    for (wrapped, cells) in [
        (false, vec![14, 13]),
        (true, vec![14, 13]),
        (true, vec![13, 14]),
        (true, vec![]),
    ] {
        let mut g = Game::load_json(&pending_save).unwrap();
        let grain_before = grain(&g, 0);
        let detail = Detail::PlayMinorWithPlow {
            card_id: "A020".into(),
            cells: cells.clone(),
        };
        let detail = if wrapped {
            Detail::WithCostSubstitution {
                detail: Box::new(detail),
                plan: Default::default(),
            }
        } else {
            detail
        };
        expect_food(&mut g, u32::from(cells.len() == 2), |g| {
            g.resolve_pending_and_resume(PendingResolution::RoundSpace {
                entry: 0,
                detail: Some(detail),
            })
            .unwrap_or_else(|error| panic!("wrapped={wrapped}, cells={cells:?}: {error}"));
        });
        assert_eq!(grain(&g, 0), grain_before - 1);
        assert!(g.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A020"));
        let mut ordered = cells;
        ordered.sort_unstable();
        assert_eq!(physical(&g, 0), ordered);
        assert!(g.pending().is_none());
        check_replay(&g, "A020 reservation after choice");
    }
}

// A105 and B159 observe the same real placement from opposite sides.
fn owner_stock(g: &Game, seat: usize) -> (u32, u32) {
    let stock = &g.public.players[seat].supply;
    (stock.clay, stock.food)
}

#[test]
fn a105_needs_a_played_occupation_and_a_real_tile() {
    for players in 2..=4 {
        assert!(card_set_for_game(players, true)
            .definition("A105")
            .is_some());
        assert!(card_set_for_game(players, false)
            .definition("A105")
            .is_none());
    }
    assert!(agricola_re_ai::cards::verified_basic_card_set(2)
        .unwrap()
        .definition("A105")
        .is_none());
    let mut g = game_with_a105(&["B068"], None, false, Some(0));
    let old = owner_stock(&g, 0);
    act(&mut g, field(14));
    assert_eq!(owner_stock(&g, 0), old); // still in hand
    other_seats(&mut g, false);
    act(&mut g, collect(Forest));
    other_seats(&mut g, true);
    play_round(&mut g, occupation("A105"), collect(GrainSeeds));
    act(&mut g, occupation("D164"));
    let (c, f) = owner_stock(&g, 0);
    act(&mut g, field(7)); // another seat
    assert_eq!(owner_stock(&g, 0), (c, f));
    act(&mut g, collect(ReedBank));
    act(&mut g, collect(Fishing));
    act(&mut g, minor("B068"));
    assert!(g.public.players[0].vegetable_only_fields.contains(&9));
    assert_eq!(owner_stock(&g, 0), (c, f - 1));
    check_replay(&g, "A105 virtual card field");

    // Planting on the owner's existing tile does not gain another tile.
    other_seats(&mut g, true);
    let old = owner_stock(&g, 0);
    act(
        &mut g,
        Action {
            space: GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![agricola_re_ai::engine::Plant {
                    cell: 14,
                    crop: agricola_re_ai::model::Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        },
    );
    assert_eq!(owner_stock(&g, 0), old);
    assert_eq!(physical(&g, 0), vec![14]);
    check_replay(&g, "A105 sow only");
}

#[test]
fn a105_and_b159_settle_each_chosen_tile_and_never_a_rejected_one() {
    let mut g = game_with_a105(&["A018"], None, false, Some(0));
    play_round(&mut g, occupation("A105"), collect(Forest));
    play_round(&mut g, occupation("D164"), minor("A018"));
    let (c, f) = owner_stock(&g, 0);
    let peer = food(&g, 1);
    assert!(matches!(
        g.apply_with_decisions(field(8)).unwrap(),
        Transition::Paused(_)
    ));
    if let PendingKind::ChooseTriggerOrder { triggers, .. } = &g.pending().unwrap().kind {
        let chosen_order = (0..triggers.len()).collect();
        g.resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder { chosen_order })
            .unwrap();
    }
    assert_eq!(owner_stock(&g, 0), (c + 1, f + 1));
    assert_eq!(food(&g, 1), peer);
    let bytes = g.save_json().unwrap();
    assert!(g.resolve_pending_and_resume(choose(vec![0, 0])).is_err());
    assert!(g.resolve_pending_and_resume(choose(vec![0])).is_err());
    assert!(bytes == g.save_json().unwrap());
    for (sites, n) in [(vec![], 0), (vec![0, 1], 2)] {
        let mut branch = Game::load_json(&bytes).unwrap();
        branch.resolve_pending_and_resume(choose(sites)).unwrap();
        assert_eq!(owner_stock(&branch, 0), (c + 1 + n, f + 1 + n));
        assert_eq!(food(&branch, 1), peer + n);
        check_replay(&branch, "A105 wheel branch");
    }
}

#[test]
fn a105_reserved_plow_counts_only_the_accepted_field() {
    let mut g = game_with_a105(
        &[GRANT],
        Some(RoundSpaceAction::Plow { food_cost: 0 }),
        false,
        Some(0),
    );
    act(&mut g, occupation("A105"));
    other_seats(&mut g, false);
    act(&mut g, minor(GRANT));
    act(&mut g, collect(DayLaborer));
    act(&mut g, collect(Grove));
    assert!(matches!(
        g.apply_with_decisions(collect(Hollow)).unwrap(),
        Transition::Paused(_)
    ));
    let bytes = g.save_json().unwrap();
    let (c, f) = owner_stock(&g, 0);
    for (detail, n) in [(None, 0), (Some(field(14).detail), 1)] {
        let mut branch = Game::load_json(&bytes).unwrap();
        branch
            .resolve_pending_and_resume(PendingResolution::RoundSpace { entry: 0, detail })
            .unwrap();
        assert_eq!(owner_stock(&branch, 0), (c + n, f + n));
        check_replay(&branch, "A105 reservation");
    }
}

#[test]
fn a105_simultaneous_deliveries_each_pay_once() {
    let mut g = game_with_a105(&["A019", "B020"], None, false, Some(0));
    play_round(&mut g, collect(Forest), minor("B020"));
    play_round(&mut g, occupation("A105"), collect(Forest));
    play_round(&mut g, collect(Forest), minor("A019"));
    for _ in 4..7 {
        play_round(&mut g, collect(Forest), collect(GrainSeeds));
    }
    act(&mut g, collect(Forest));
    other_seats(&mut g, false);
    act(&mut g, collect(GrainSeeds));
    act(&mut g, collect(DayLaborer));
    act(&mut g, collect(Grove));
    let (clay, _) = owner_stock(&g, 0);
    act(&mut g, collect(Hollow));
    assert_eq!(g.public.round, 8);
    assert_eq!(physical(&g, 0).len(), 2);
    // Feeding spent the owner's remaining food before both R8 deliveries.
    assert_eq!(owner_stock(&g, 0), (clay + 2, 2));
    check_replay(&g, "A105 delivery");
}

#[test]
fn a105_final_harvest_preview_and_commit_agree() {
    let mut g = game_with_a105(&[], None, false, Some(3));
    for r in 1..=14 {
        act(&mut g, collect(Forest));
        if r == 1 {
            act(&mut g, occupation("B159"));
            act(&mut g, collect(ReedBank));
            act(
                &mut g,
                Action {
                    space: ExtraLessons,
                    ..occupation("A105")
                },
            );
        } else {
            other_seats(&mut g, false);
        }
        act(&mut g, collect(GrainSeeds));
        act(&mut g, collect(DayLaborer));
        act(&mut g, collect(Grove));
        if r == 1 {
            act(&mut g, field(14));
            continue;
        }
        if r != 14 {
            // Build up food for a direct post-feeding comparison.
            act(
                &mut g,
                collect(if r == 13 { TravelingPlayers } else { Hollow }),
            );
            continue;
        }
        let bytes = g.save_json().unwrap();
        let (clay, food) = owner_stock(&g, 3);
        let before_grain = grain(&g, 1);
        let preview = g.preview_harvest(&field(9), None).unwrap();
        assert!(bytes == g.save_json().unwrap());
        assert_eq!(preview.players[3].supply.clay, clay + 1);
        assert_eq!(preview.players[3].supply.food, food + 1);
        assert_eq!(preview.players[1].supply.grain, before_grain + 1);
        act(&mut g, field(9));
        assert_eq!(owner_stock(&g, 3), (clay + 1, food + 1 - 4));
        assert_eq!(grain(&g, 1), before_grain + 1);
        check_replay(&g, "A105 last worker");
    }
}

#[test]
fn a105_counts_a020_tiles_not_the_minor_play() {
    let mut root = game_with_a105(&["A020"], None, false, Some(0));
    play_round(&mut root, occupation("A105"), collect(GrainSeeds));
    let (clay, food_before) = owner_stock(&root, 0);
    let build = |cells| Action {
        space: MeetingPlace,
        detail: Detail::PlayMinorWithPlow {
            card_id: "A020".into(),
            cells,
        },
    };
    let old = root.save_json().unwrap();
    assert!(root.apply(build(vec![14, 14])).is_err());
    assert!(old == root.save_json().unwrap());
    for cells in [vec![], vec![14], vec![14, 13]] {
        let n = cells.len() as u32;
        let mut g = root.clone();
        act(&mut g, build(cells));
        assert_eq!(grain(&g, 0), grain(&root, 0) - 1);
        assert_eq!(owner_stock(&g, 0), (clay + n, food_before + n));
        assert_eq!(food(&g, 1), food(&root, 1) + u32::from(n == 2));
        check_replay(&g, "A105 on A020");
    }
}
