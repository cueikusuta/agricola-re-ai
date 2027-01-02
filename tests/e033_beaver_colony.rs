//! E033 ビーバーの巣 (Beaver Colony) — engine-level verification tests.
//!
//! Spec: `data/bga-card-specs/E033.json` — Minor Improvement, cost none,
//! printed points 1, printed prerequisite `fenced_stable_count >= 1`
//! (「柵に囲まれた厩1」), passive `disable_one_stable_pasture`
//! (ゲーム終了時まで、厩のある牧場のうち1つには家畜を飼うことができない),
//! and `after_worker_space` bonus point (+1 each time you get reed from an
//! action space: Reed Bank at 2/3/4p, Resource Market when choosing reed at 3p,
//! and Resource Market at 4p).
//!
//! E033 lives in `new_mechanism_card_definitions` and is NOT part of the
//! default registry pool (`LIVE_MECHANISM_CARD_IDS` in `src/registry.rs`), so
//! each fixture builds a card set containing the real E033 definition and
//! drives real worker actions. Note: `space_extra_goods` heterogeneous reed
//! piles placed onto unrelated spaces by other cards are not snapshotted on
//! `PhaseTriggerData` and are out of scope for this minimal fix.

use agricola_re_ai::cards::{
    can_play, new_mechanism_card_definitions, play, verified_basic_card_set, CardDefinition,
    CardEffect, CardKind, CardRequirement, CardSet, PassiveRule, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, Detail, FreeAction};
use agricola_re_ai::model::{Animal, Config, Game, Good, Pasture, Player, Space};
use agricola_re_ai::score::{score, standings_for_game};
use agricola_re_ai::validation::check_replay;

const CARD: &str = "E033";
const STABLE_CELL: usize = 13;
const NON_STABLE_CELL: usize = 12;
const SECOND_STABLE_CELL: usize = 14;

fn e033_definition(players: usize) -> CardDefinition {
    new_mechanism_card_definitions(players)
        .into_iter()
        .find(|card| card.id == CARD)
        .expect("E033 must exist in new_mechanism_card_definitions")
}

fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    let tag = match kind {
        CardKind::Occupation => "OCC",
        CardKind::MinorImprovement => "MIN",
        CardKind::MultiType => "MUL",
    };
    CardDefinition {
        id: format!("E033_FILL_{tag}_{index}"),
        kind,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::Prerequisite {
            rule: CardRequirement::MinimumRound(14),
        }],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// Deterministic `players`-seat game with the real E033 definition in seat 0's
/// hand and inert filler cards elsewhere so other seats never pause or alter
/// reed gains during setup.
fn game_with_e033_in_seat0_hand(players: usize, additional: bool) -> Game {
    let mut definitions = vec![e033_definition(players)];
    let mut occ_ids = Vec::new();
    let mut min_ids = vec![CARD.to_owned()];
    for i in 0..players * 7 {
        let occ = filler_card(CardKind::Occupation, i);
        occ_ids.push(occ.id.clone());
        definitions.push(occ);
    }
    for i in 0..(players * 7 - 1) {
        let minor = filler_card(CardKind::MinorImprovement, i);
        min_ids.push(minor.id.clone());
        definitions.push(minor);
    }
    let set = CardSet { definitions };
    let mut hands = Vec::with_capacity(players);
    let mut occ_iter = occ_ids.into_iter();
    let mut min_iter = min_ids.into_iter();
    for _ in 0..players {
        let occ: Vec<String> = occ_iter.by_ref().take(7).collect();
        let min: Vec<String> = min_iter.by_ref().take(7).collect();
        hands.push([occ, min].concat());
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 33,
            additional_action_space_enabled: additional,
        },
        set,
        hands,
        0,
    )
    .expect("game creation must succeed")
}

fn idle_action(g: &Game, avoid: &[Space]) -> Action {
    let available = g.available_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::ClayPit,
        Space::GrainSeeds,
        Space::Hollow,
        Space::Grove,
        Space::Copse,
        Space::WesternQuarry,
        Space::EasternQuarry,
        Space::TravelingPlayers,
        Space::ReedBank,
        Space::Forest,
        Space::MeetingPlace,
    ]
    .into_iter()
    .find(|space| !avoid.contains(space) && available.contains(space))
    .expect("an idle action space must exist");
    Action {
        space,
        detail: Detail::None,
    }
}

fn wood_action(g: &Game) -> Option<Action> {
    let available = g.available_spaces();
    [Space::Forest, Space::Grove, Space::Copse]
        .into_iter()
        .find(|space| available.contains(space))
        .map(|space| Action {
            space,
            detail: Detail::None,
        })
}

fn play_e033_action() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    }
}

fn build_stable_action(cell: usize) -> Action {
    Action {
        space: Space::FarmExpansion,
        detail: Detail::Build {
            rooms: vec![],
            stables: vec![cell],
        },
    }
}

fn fence_action(cells: Vec<usize>) -> Action {
    Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![cells],
        },
    }
}

fn sheep_plan(to_pastures: Vec<(u8, u32)>, discard: u32) -> AnimalPlan {
    AnimalPlan {
        animal: Animal::Sheep,
        to_pastures,
        to_stables: vec![],
        pet: false,
        cook: 0,
        discard,
        to_cards: vec![],
    }
}

fn ends_round(g: &Game, seat: usize) -> bool {
    g.public
        .work_quota
        .iter()
        .zip(&g.public.workers_placed)
        .enumerate()
        .all(|(i, (&quota, &placed))| placed + u8::from(i == seat) >= quota)
}

fn sheep_pile(g: &Game) -> u32 {
    g.public
        .animal_accumulations
        .get(&Space::SheepMarket)
        .copied()
        .unwrap_or(0)
}

fn pasture_id(g: &Game, cell: usize) -> u8 {
    g.public.players[0]
        .pastures
        .iter()
        .find(|p| p.cells.contains(&cell))
        .unwrap_or_else(|| panic!("pasture containing cell {cell} must exist"))
        .id
}

fn drive(g: &mut Game, goal: impl Fn(&Game) -> bool, choose: impl Fn(&Game) -> Action) {
    for _ in 0..320 {
        if goal(g) {
            return;
        }
        let action = choose(g);
        g.apply(action)
            .unwrap_or_else(|error| panic!("setup action failed: {error}"));
    }
    panic!("did not reach target state within 320 actions");
}

fn setup_e033_with_stable_and_fenced_pastures(g: &mut Game, build_second_stable: bool) {
    drive(
        g,
        |g| {
            let p = &g.public.players[0];
            p.played_cards.iter().any(|id| id == CARD)
                && p.pastures.len() == 2
                && p.must_have_empty_stable_pasture
        },
        |g| {
            let seat = g.public.active_player;
            if seat != 0 {
                return idle_action(g, &[Space::ReedBank]);
            }
            let p = &g.public.players[0];
            let available = g.available_spaces();
            let has_s1 = p.farm[STABLE_CELL].stable;
            let has_p1 = p.pastures.iter().any(|pa| pa.cells == vec![STABLE_CELL]);
            let second_cell = if build_second_stable {
                SECOND_STABLE_CELL
            } else {
                NON_STABLE_CELL
            };
            let has_s2 = !build_second_stable || p.farm[second_cell].stable;
            let has_p2 = p.pastures.iter().any(|pa| pa.cells == vec![second_cell]);
            if has_p1 && !p.played_cards.iter().any(|id| id == CARD) {
                if available.contains(&Space::MeetingPlace) {
                    return play_e033_action();
                }
            } else if !has_s1 {
                if p.supply.wood >= 2 && available.contains(&Space::FarmExpansion) {
                    return build_stable_action(STABLE_CELL);
                }
                if let Some(wood) = wood_action(g) {
                    return wood;
                }
            } else if !has_p1 {
                if p.supply.wood >= 4 && available.contains(&Space::Fencing) {
                    return fence_action(vec![STABLE_CELL]);
                }
                if let Some(wood) = wood_action(g) {
                    return wood;
                }
            } else if !has_s2 {
                if p.supply.wood >= 2 && available.contains(&Space::FarmExpansion) {
                    return build_stable_action(second_cell);
                }
                if let Some(wood) = wood_action(g) {
                    return wood;
                }
            } else if !has_p2 {
                if p.supply.wood >= 3 && available.contains(&Space::Fencing) {
                    return fence_action(vec![second_cell]);
                }
                if let Some(wood) = wood_action(g) {
                    return wood;
                }
            }
            idle_action(g, &[Space::ReedBank])
        },
    );
}

#[test]
fn e033_definition_and_pool_boundary() {
    let card = e033_definition(2);
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty(), "E033 has no play cost");
    assert_eq!(card.points, 1, "E033 has 1 printed point");
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::MinimumFencedStables(1),
    }));
    assert!(card.effects.contains(&CardEffect::Passive {
        rule: PassiveRule::DisableOneStablePasture,
    }));
    assert!(card.effects.contains(&CardEffect::AfterWorkerBonusPoints {
        space: Some(Space::ReedBank),
        amount: 1,
    }));
    assert!(card.effects.contains(&CardEffect::AfterWorkerBonusPoints {
        space: Some(Space::ResourceMarket),
        amount: 1,
    }));

    let preset = verified_basic_card_set(2).expect("2p basic preset");
    assert!(
        preset.definition(CARD).is_none(),
        "E033 stays outside the 2p basic preset"
    );
}

#[test]
fn e033_prerequisite_requires_a_fenced_stable() {
    let card = e033_definition(2);
    let set = CardSet {
        definitions: vec![card.clone()],
    };

    let try_play = |player: &mut Player| {
        let mut hand = vec![CARD.to_owned()];
        play(&set, &mut hand, player, CARD, card.kind, 1, 0)
    };

    // 0 stables -> rejected.
    let mut no_stable = Player::new(0, 0);
    assert!(!can_play(&set, &card, &no_stable, 1, 0));
    assert!(try_play(&mut no_stable).is_err());
    assert!(!no_stable.must_have_empty_stable_pasture);

    // 1 unfenced stable -> rejected.
    let mut unfenced = Player::new(0, 0);
    unfenced.farm[STABLE_CELL].stable = true;
    assert!(!can_play(&set, &card, &unfenced, 1, 0));
    assert!(try_play(&mut unfenced).is_err());
    assert!(!unfenced.must_have_empty_stable_pasture);

    // 1 fenced pasture with NO stable -> rejected.
    let mut pasture_only = Player::new(0, 0);
    pasture_only.pastures.push(Pasture {
        id: 0,
        cells: vec![STABLE_CELL],
        animal: None,
        quantity: 0,
    });
    assert!(!can_play(&set, &card, &pasture_only, 1, 0));
    assert!(try_play(&mut pasture_only).is_err());
    assert!(!pasture_only.must_have_empty_stable_pasture);

    // 1 fenced stable -> accepted.
    let mut fenced = Player::new(0, 0);
    fenced.farm[STABLE_CELL].stable = true;
    fenced.pastures.push(Pasture {
        id: 0,
        cells: vec![STABLE_CELL],
        animal: None,
        quantity: 0,
    });
    assert!(can_play(&set, &card, &fenced, 1, 0));
    try_play(&mut fenced).expect("play succeeds with 1 fenced stable");
    assert!(fenced.must_have_empty_stable_pasture);
    assert_eq!(fenced.card_points, 1);

    // Engine path rejects play with 0 stables and with only an unfenced stable.
    let mut g = game_with_e033_in_seat0_hand(2, false);
    let before = g.save_json().expect("save");
    assert!(
        g.apply(play_e033_action()).is_err(),
        "engine must reject E033 with 0 stables"
    );
    assert_eq!(g.save_json().expect("save"), before);

    drive(
        &mut g,
        |g| {
            g.public.active_player == 0
                && g.public.players[0].farm[STABLE_CELL].stable
                && g.public.players[0].pastures.is_empty()
                && g.available_spaces().contains(&Space::MeetingPlace)
        },
        |g| {
            if g.public.active_player != 0 {
                return idle_action(g, &[Space::MeetingPlace]);
            }
            let p = &g.public.players[0];
            if !p.farm[STABLE_CELL].stable {
                if p.supply.wood >= 2 && g.available_spaces().contains(&Space::FarmExpansion) {
                    return build_stable_action(STABLE_CELL);
                }
                if let Some(wood) = wood_action(g) {
                    return wood;
                }
            }
            idle_action(g, &[Space::MeetingPlace])
        },
    );
    let before_unfenced = g.save_json().expect("save");
    assert!(
        g.apply(play_e033_action()).is_err(),
        "engine must reject E033 with only an unfenced stable"
    );
    assert_eq!(g.save_json().expect("save"), before_unfenced);
}

#[test]
fn e033_blocks_animals_in_the_only_stable_pasture_and_persists_through_save_replay() {
    let mut g = game_with_e033_in_seat0_hand(2, false);
    setup_e033_with_stable_and_fenced_pastures(&mut g, false);
    let stable_pid = pasture_id(&g, STABLE_CELL);
    let open_pid = pasture_id(&g, NON_STABLE_CELL);

    // Wait for Sheep Market on seat 0.
    drive(
        &mut g,
        |g| {
            g.public.active_player == 0
                && sheep_pile(g) >= 1
                && g.available_spaces().contains(&Space::SheepMarket)
        },
        |g| idle_action(g, &[Space::SheepMarket, Space::ReedBank]),
    );
    let pile = sheep_pile(&g);

    // Illegal: placing into the fenced-stable pasture must fail atomically.
    let before_illegal = g.save_json().expect("save");
    let err = g
        .apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(sheep_plan(vec![(stable_pid, 1)], pile - 1)),
        })
        .expect_err("stable pasture must stay empty under E033");
    assert!(
        err.contains("farm invariants") || err.contains("beaver colony"),
        "unexpected error: {err}"
    );
    assert_eq!(g.save_json().expect("save"), before_illegal);

    // Legal: placing into the non-stable pasture succeeds.
    g.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(sheep_plan(vec![(open_pid, 1)], pile - 1)),
    })
    .expect("non-stable pasture may hold animals");
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);

    // Illegal rearrangement: moving the sheep into the stable pasture fails atomically.
    let before_rearrange = g.save_json().expect("save");
    let err = g
        .apply_free(
            0,
            FreeAction::RearrangeAnimals {
                pasture: vec![(open_pid, None, 0), (stable_pid, Some(Animal::Sheep), 1)],
                stables: vec![],
                stable_extras: vec![],
                pet: None,
                cards: vec![],
            },
        )
        .expect_err("rearranging into the last empty stable pasture must fail");
    assert!(
        err.contains("farm invariants") || err.contains("beaver colony"),
        "unexpected rearrange error: {err}"
    );
    assert_eq!(g.save_json().expect("save"), before_rearrange);

    // Seat 0 Reed Bank awards +1 bonus point; seat 1 is isolated.
    drive(
        &mut g,
        |g| g.public.active_player == 1 && g.available_spaces().contains(&Space::ReedBank),
        |g| idle_action(g, &[Space::ReedBank]),
    );
    g.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("seat 1 Reed Bank");
    assert_eq!(g.public.players[1].bonus_points, 0);
    assert!(!g.public.players[1].must_have_empty_stable_pasture);

    drive(
        &mut g,
        |g| {
            g.public.active_player == 0
                && g.available_spaces().contains(&Space::ReedBank)
                && !ends_round(g, 0)
        },
        |g| idle_action(g, &[Space::ReedBank]),
    );
    let score_before = score(&g.public.players[0]);
    g.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("seat 0 Reed Bank");
    let score_after = score(&g.public.players[0]);
    assert_eq!(g.public.players[0].bonus_points, 1);
    assert_eq!(score_after.categories["cards"], 1);
    assert_eq!(score_after.categories["bonus_points"], 1);
    assert_eq!(score_after.total, score_before.total + 1);

    let standings = standings_for_game(&g).expect("standings");
    assert_eq!(standings.scores[0].categories["cards"], 1);
    assert_eq!(standings.scores[0].categories["bonus_points"], 1);

    g.validate().expect("valid state");
    check_replay(&g).expect("replay matches state");
    let saved = g.save_json().expect("save");
    let restored = Game::load_json(&saved).expect("load");
    assert_eq!(restored.state_hash(), g.state_hash());
    assert_eq!(restored.integrity_hash(), g.integrity_hash());
    assert!(restored.public.players[0].must_have_empty_stable_pasture);
    assert_eq!(restored.public.players[0].bonus_points, 1);
    assert_eq!(score(&restored.public.players[0]).total, score_after.total);
}

#[test]
fn e033_allows_one_of_two_stable_pastures_and_rejects_filling_both() {
    let mut g = game_with_e033_in_seat0_hand(2, false);
    setup_e033_with_stable_and_fenced_pastures(&mut g, true);
    let p1 = pasture_id(&g, STABLE_CELL);
    let p2 = pasture_id(&g, SECOND_STABLE_CELL);

    drive(
        &mut g,
        |g| {
            g.public.active_player == 0
                && sheep_pile(g) >= 2
                && g.available_spaces().contains(&Space::SheepMarket)
        },
        |g| idle_action(g, &[Space::SheepMarket]),
    );
    let pile = sheep_pile(&g);

    // Illegal: filling both stable pastures leaves zero empty stable pastures.
    let before = g.save_json().expect("save");
    assert!(g
        .apply(Action {
            space: Space::SheepMarket,
            detail: Detail::Animals(sheep_plan(vec![(p1, 1), (p2, 1)], pile - 2)),
        })
        .is_err());
    assert_eq!(g.save_json().expect("save"), before);

    // Legal: filling one stable pasture leaves the second empty.
    g.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(sheep_plan(vec![(p1, 2)], pile - 2)),
    })
    .expect("one stable pasture may hold animals when another stays empty");
    assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 2);
}

#[test]
fn e033_resource_market_bonus_matches_player_count_and_choice() {
    // 2p ResourceMarket (additional spaces ON) grants stone + food (no reed) -> +0.
    let mut g2 = game_with_e033_in_seat0_hand(2, true);
    setup_e033_with_stable_and_fenced_pastures(&mut g2, false);
    drive(
        &mut g2,
        |g| g.public.active_player == 0 && g.available_spaces().contains(&Space::ResourceMarket),
        |g| idle_action(g, &[Space::ResourceMarket, Space::ReedBank]),
    );
    let reed_before = g2.public.players[0].supply.reed;
    g2.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .expect("2p resource market");
    assert_eq!(g2.public.players[0].supply.reed, reed_before);
    assert_eq!(g2.public.players[0].bonus_points, 0);

    // 3p ResourceMarket: Reed choice awards +1; Stone choice awards +0.
    let mut g3 = game_with_e033_in_seat0_hand(3, false);
    setup_e033_with_stable_and_fenced_pastures(&mut g3, false);
    drive(
        &mut g3,
        |g| g.public.active_player == 0 && g.available_spaces().contains(&Space::ResourceMarket),
        |g| idle_action(g, &[Space::ResourceMarket, Space::ReedBank]),
    );
    let reed_before = g3.public.players[0].supply.reed;
    g3.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::MarketChoice(Good::Reed),
    })
    .expect("3p resource market reed");
    assert_eq!(g3.public.players[0].supply.reed, reed_before + 1);
    assert_eq!(g3.public.players[0].bonus_points, 1);

    drive(
        &mut g3,
        |g| g.public.active_player == 0 && g.available_spaces().contains(&Space::ResourceMarket),
        |g| idle_action(g, &[Space::ResourceMarket, Space::ReedBank]),
    );
    let stone_before = g3.public.players[0].supply.stone;
    g3.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::MarketChoice(Good::Stone),
    })
    .expect("3p resource market stone");
    assert_eq!(g3.public.players[0].supply.stone, stone_before + 1);
    assert_eq!(g3.public.players[0].bonus_points, 1);
    check_replay(&g3).expect("3p replay matches state");

    // 4p ResourceMarket always grants reed + stone + food -> +1.
    let mut g4 = game_with_e033_in_seat0_hand(4, false);
    setup_e033_with_stable_and_fenced_pastures(&mut g4, false);
    drive(
        &mut g4,
        |g| g.public.active_player == 0 && g.available_spaces().contains(&Space::ResourceMarket),
        |g| idle_action(g, &[Space::ResourceMarket, Space::ReedBank]),
    );
    let reed_before = g4.public.players[0].supply.reed;
    g4.apply(Action {
        space: Space::ResourceMarket,
        detail: Detail::None,
    })
    .expect("4p resource market");
    assert_eq!(g4.public.players[0].supply.reed, reed_before + 1);
    assert_eq!(g4.public.players[0].bonus_points, 1);
    check_replay(&g4).expect("4p replay matches state");
}

#[test]
fn e033_rejects_playing_when_only_stable_pasture_is_occupied_and_ignores_empty_reed_bank() {
    let mut g = game_with_e033_in_seat0_hand(2, false);
    setup_e033_with_stable_and_fenced_pastures(&mut g, false);

    // When Reed Bank has 0 accumulated reed, E033 awards 0 bonus points.
    drive(
        &mut g,
        |g| g.public.active_player == 0 && g.available_spaces().contains(&Space::ReedBank),
        |g| idle_action(g, &[Space::ReedBank]),
    );
    g.public.accumulations.insert(Space::ReedBank, 0);
    g.apply(Action {
        space: Space::ReedBank,
        detail: Detail::None,
    })
    .expect("empty Reed Bank completes");
    assert_eq!(g.public.players[0].bonus_points, 0);

    // Direct play check: when the only fenced-stable pasture already holds a
    // sheep, validate_player_state rejects the resulting state.
    let mut p = Player::new(0, 0);
    p.farm[STABLE_CELL].stable = true;
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![STABLE_CELL],
        animal: Some(Animal::Sheep),
        quantity: 1,
    });
    p.must_have_empty_stable_pasture = true;
    let err = agricola_re_ai::model::validate_player_state(&[2, 2], &[0, 0], 0, &p)
        .expect_err("occupied only stable pasture must violate E033 invariant");
    assert!(err.contains("beaver colony") || err.contains("pasture"));
}
