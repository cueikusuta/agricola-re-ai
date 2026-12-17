//! #1809: real dealt cards and the normal work, harvest and save boundaries.
use agricola_re_ai::breeding::BreedingPlan;
use agricola_re_ai::card_field::{CardField, CardFieldCrop, CardFieldPlanting, CardFieldSpec};
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::harvest_window_and_adjacency::{
    HarvestDecisionChoice, HarvestFollowUpAction, HarvestSubStage,
};
use agricola_re_ai::model::{Config, Crop, Game, RoundCard, Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::web::Session;
use serde_json::{json, Value};

fn setup(players: usize, first: usize, owner: usize) -> Game {
    let set = card_set_for_game(players, true);
    let mut hands = vec![vec![]; players];
    for (kind, held) in [
        (CardKind::Occupation, &["C113", "D099"][..]),
        (CardKind::MinorImprovement, &["A064"][..]),
    ] {
        let mut rest = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !held.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let take = if seat == owner {
                hand.extend(held.iter().map(|id| id.to_string()));
                7 - held.len()
            } else {
                7
            };
            hand.extend(rest.by_ref().take(take).map(|c| c.id.clone()));
        }
    }
    (0..32)
        .find_map(|seed| {
            let g = Game::with_cards_and_hands_with_start_player(
                Config {
                    players,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                first,
            )
            .unwrap();
            // Reveal sowing by R3, without changing the deck or saved setup.
            g.public
                .revealed
                .iter()
                .chain(g.hidden_round_deck.iter().rev())
                .take(3)
                .any(|c| *c == RoundCard::GrainUtilization)
                .then_some(g)
        })
        .unwrap()
}
fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}
fn teach(id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation { card_id: id.into() },
    }
}
fn play_mill(space: Space, option: usize) -> Action {
    Action {
        space,
        detail: Detail::PlayMinorChoice {
            card_id: "A064".into(),
            option,
        },
    }
}
fn reload(g: &Game) -> Game {
    let saved = g.save_json().unwrap();
    let restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.save_json().unwrap(), saved);
    restored
}
fn envelope(g: &Game) -> Value {
    json!({"format":"agricola-web-save","schema_version":1,"session":{"mcts":false,"budget":8},
        "game":serde_json::from_str::<Value>(&g.save_json().unwrap()).unwrap()})
}
fn browser(g: &Game) -> Session {
    let mut s = Session::new(g.config.clone()).unwrap();
    s.import_save(&envelope(g)).unwrap();
    s
}
fn filler(g: &Game) -> Action {
    let legal = g.available_spaces();
    work(
        [
            Space::ReedBank,
            Space::GrainSeeds,
            Space::ClayPit,
            Space::Grove,
            Space::Copse,
            Space::Hollow,
            Space::TravelingPlayers,
            Space::Forest,
            Space::Fishing,
            Space::DayLaborer,
        ]
        .into_iter()
        .find(|s| legal.contains(s))
        .unwrap(),
    )
}
fn owner_move(g: &mut Game, action: Action) {
    assert_eq!(g.public.active_player, 0);
    g.apply(action).unwrap();
    while g.public.active_player != 0 {
        g.apply(filler(g)).unwrap();
    }
}

fn stone_choice() -> Game {
    let mut g = setup(4, 0, 0);
    owner_move(&mut g, work(Space::ResourceMarket));
    owner_move(&mut g, work(Space::Forest));
    owner_move(&mut g, work(Space::ResourceMarket));
    owner_move(&mut g, work(Space::Forest));
    g
}

#[test]
fn a064_stone_alone_cannot_replace_the_required_wood() {
    let mut g = setup(4, 0, 0);
    for space in [
        Space::ResourceMarket,
        Space::DayLaborer,
        Space::ResourceMarket,
        Space::DayLaborer,
    ] {
        owner_move(&mut g, work(space));
    }
    let stock = &g.public.players[0].supply;
    assert_eq!((stock.stone, stock.wood), (2, 0));
    let before = g.save_json().unwrap();
    assert!(g.apply(play_mill(Space::MeetingPlace, 1)).is_err());
    assert_eq!(before, g.save_json().unwrap());
    assert!(
        browser(&g).view()["detail_hints"]["meeting_place"]["barley_mill_payments"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    reload(&g);
}

#[test]
fn a064_explicit_payment_and_growth_all_use_the_same_two_options() {
    let mut g = stone_choice();
    let stone = g.public.players[0].supply.clone();
    assert!(stone.wood >= 6 && stone.stone == 2 && stone.clay == 0);
    let view = browser(&g).view();
    let opts = &view["detail_hints"]["meeting_place"]["barley_mill_payments"];
    assert_eq!(opts.as_array().unwrap().len(), 1);
    assert_eq!(opts[0]["option"], 1);
    for invalid in [0, 2, usize::MAX] {
        let saved = g.save_json().unwrap();
        assert!(g.apply(play_mill(Space::MeetingPlace, invalid)).is_err());
        assert_eq!(saved, g.save_json().unwrap());
    }
    let mut ordinary = g.clone();
    ordinary.apply(play_mill(Space::MeetingPlace, 1)).unwrap();
    assert_eq!(ordinary.public.players[0].supply.stone, 0);
    assert_eq!(ordinary.public.players[0].supply.wood, stone.wood - 1);
    assert_eq!(ordinary.public.players[0].card_points, 1);
    reload(&ordinary);
    owner_move(
        &mut g,
        Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![1],
                stables: vec![],
            },
        },
    );
    while !g.available_spaces().contains(&Space::FamilyGrowthWithRoom) {
        assert!(g.public.round <= 7);
        let a = if g.available_spaces().contains(&Space::DayLaborer) {
            work(Space::DayLaborer)
        } else {
            work(Space::Fishing)
        };
        owner_move(&mut g, a);
    }
    let st = g.save_json().unwrap();
    assert!(g
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::GrowWithMinor {
                card_id: "A064".into()
            }
        })
        .is_err());
    assert_eq!(st, g.save_json().unwrap());
    assert!(g.apply(play_mill(Space::FamilyGrowthWithRoom, 0)).is_err());
    assert_eq!(st, g.save_json().unwrap());
    let mut major = g.clone();
    major.apply(play_mill(Space::MajorImprovement, 1)).unwrap();
    assert_eq!(major.public.players[0].supply.stone, 0);
    reload(&major);
    g.apply(play_mill(Space::FamilyGrowthWithRoom, 1)).unwrap();
    assert_eq!(g.public.players[0].family, 3);
    assert_eq!(g.public.players[0].supply.wood, stone.wood - 6);
    assert_eq!(g.public.players[0].supply.stone, 0);
    assert_eq!(g.public.players[0].card_points, 1);
    reload(&g);
}

fn clay_choice() -> Game {
    let mut g = setup(2, 0, 0);
    for a in [
        work(Space::Forest),
        Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 2 },
        },
        work(Space::ClayPit),
        work(Space::GrainSeeds),
        Action {
            space: Space::GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    extra: false,
                    cell: 2,
                    crop: Crop::Grain,
                }],
                bake: 0,
            },
        },
        work(Space::DayLaborer),
        work(Space::ClayPit),
    ] {
        owner_move(&mut g, a);
    }
    g
}
#[test]
fn a064_food_arrives_from_an_actual_harvest_before_feeding() {
    let mut g = clay_choice();
    let before = g.public.players[0].supply.clone();
    assert_eq!(g.public.round, 4);
    let mut without = g.clone();
    owner_move(&mut without, work(Space::MeetingPlace));
    owner_move(&mut g, play_mill(Space::MeetingPlace, 0));
    assert_eq!(g.public.round, 5);
    let p = &g.public.players[0];
    let other = &without.public.players[0];
    assert_eq!(p.supply.wood, before.wood - 1);
    assert_eq!(p.supply.clay, before.clay - 4);
    assert_eq!(p.supply.food, other.supply.food + 1);
    assert_eq!(p.supply.grain, other.supply.grain);
    assert_eq!(g.public.players[1], without.public.players[1]);
    reload(&g);
}
#[test]
fn a064_last_grain_counts_but_sown_vegetables_and_stored_grain_never_count() {
    let mut g = stone_choice();
    g.apply(play_mill(Space::MeetingPlace, 1)).unwrap();
    let p = &mut g.public.players[0];
    p.supply.grain = 20;
    let before = p.supply.food;
    agricola_re_ai::cards::harvest_field_rewards(&g.card_set, p).unwrap();
    assert_eq!(p.supply.food, before);
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    p.farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    p.farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    p.farm[6].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    agricola_re_ai::cards::harvest_field_rewards(&g.card_set, p).unwrap();
    assert_eq!(p.supply.food, before + 2);
    let mut card = CardField::new(CardFieldSpec::standard("D025")).unwrap();
    card.slots[0] = Some(CardFieldPlanting {
        crop: CardFieldCrop::Grain,
        remaining: 1,
    });
    p.card_fields.push(card);
    agricola_re_ai::cards::harvest_field_rewards(&g.card_set, p).unwrap();
    assert_eq!(p.supply.food, before + 2 + 3);
}
fn winter_choice(accept: bool) -> PendingResolution {
    PendingResolution::HarvestDecisionWindow {
        choice: if accept {
            HarvestDecisionChoice::Accept
        } else {
            HarvestDecisionChoice::Decline
        },
        chosen_follow_up: None,
        sites: vec![],
    }
}
fn winter_last(players: usize, owner: usize, first: usize, target: u8, potter: bool) -> Game {
    let mut g = setup(players, first, owner);
    while g.public.round < target || !g.will_harvest_after_work() {
        let turn = g.public.active_player;
        let a = if turn != owner {
            filler(&g)
        } else if g.cards.hands[turn].iter().any(|id| id == "C113") {
            teach("C113")
        } else if potter && g.public.round == 2 && g.cards.hands[turn].iter().any(|id| id == "D099")
        {
            teach("D099")
        } else if g.available_spaces().contains(&Space::DayLaborer) {
            work(Space::DayLaborer)
        } else if potter && g.available_spaces().contains(&Space::ClayPit) {
            work(Space::ClayPit)
        } else if g.available_spaces().contains(&Space::Fishing) {
            work(Space::Fishing)
        } else {
            filler(&g)
        };
        let teach_now = matches!(&a.detail,Detail::PlayOccupation{card_id} if card_id=="C113");
        let wheat = g.public.players[owner].supply.grain;
        g.apply(a).unwrap();
        if teach_now {
            assert_eq!(g.public.players[owner].supply.grain, wheat + 1);
        }
    }
    g
}
fn final_work(g: &Game) -> Action {
    if g.available_spaces().contains(&Space::Fishing) {
        work(Space::Fishing)
    } else {
        filler(g)
    }
}
#[test]
fn c113_one_purchase_or_decline_only_after_feeding_including_the_final_round() {
    for (players, owner, first, round) in [(2, 0, 0, 4), (3, 1, 2, 7), (4, 3, 0, 14)] {
        let mut g = winter_last(players, owner, first, round, false);
        let a = final_work(&g);
        let mut auto = g.clone();
        auto.apply(a.clone()).unwrap(); // deterministic refusal
        let Transition::Paused(p) = g.apply_with_decisions(a).unwrap() else {
            panic!("winter offer missing")
        };
        assert_eq!(p.player, owner);
        assert!(
            matches!(&p.kind,PendingKind::HarvestDecisionWindow(w) if w.offer.stage==HarvestSubStage::EndOfHarvest &&
            w.offer.follow_up==Some(HarvestFollowUpAction::WinterCaretaker))
        );
        let mut take = reload(&g);
        let before = take.public.players[owner].supply.clone();
        assert!(before.food >= 2);
        assert_eq!(before.food, auto.public.players[owner].supply.food);
        let mut invalid = winter_choice(true);
        if let PendingResolution::HarvestDecisionWindow { sites, .. } = &mut invalid {
            sites.push(2)
        }
        let saved = take.save_json().unwrap();
        assert!(take.resolve_pending_and_resume(invalid).is_err());
        assert_eq!(take.save_json().unwrap(), saved);
        take.resolve_pending_and_resume(winter_choice(true))
            .unwrap();
        assert!(!take.has_pending());
        assert_eq!(take.public.players[owner].supply.food, before.food - 2);
        assert_eq!(
            take.public.players[owner].supply.vegetable,
            before.vegetable + 1
        );
        assert!(take
            .resolve_pending_and_resume(winter_choice(true))
            .is_err());
        assert_eq!(take.public.finished, round == 14);
        g.resolve_pending_and_resume(winter_choice(false)).unwrap();
        assert_eq!(g.public, auto.public);
        for i in 0..players {
            if i != owner {
                assert_eq!(take.public.players[i], g.public.players[i]);
            }
        }
        reload(&take);
        reload(&g);
    }
}

#[test]
fn c113_last_worker_lesson_cannot_spend_food_already_consumed_by_feeding() {
    let mut g = setup(2, 1, 0);
    while !g.will_harvest_after_work() {
        g.apply(filler(&g)).unwrap();
    }
    assert_eq!(g.public.active_player, 0);
    assert_eq!(g.public.players[0].supply.food, 3);
    let step = g.apply_with_decisions(teach("C113")).unwrap();
    assert_eq!(step, Transition::Completed);
    assert_eq!(g.public.players[0].supply.food, 0);
    assert!(!g.has_pending());
    reload(&g);
}

#[test]
fn c113_then_d099_uses_two_distinct_real_decisions() {
    let mut g = winter_last(2, 0, 0, 14, true);
    assert!(g.public.players[0].supply.clay > 0);
    g.apply_with_decisions(final_work(&g)).unwrap();
    let id = g.pending().unwrap().id;
    g.resolve_pending_and_resume(winter_choice(true)).unwrap();
    let second = g.pending().unwrap();
    assert!(matches!(second.kind,PendingKind::FinalHarvestBonus{maximum,..} if maximum>0));
    assert!(second.id > id);
    let mut g = reload(&g);
    g.resolve_pending_and_resume(PendingResolution::FinalHarvestBonus { count: 1 })
        .unwrap();
    assert!(g.public.finished);
    assert_eq!(g.public.players[0].bonus_points, 1);
    reload(&g);
}

#[test]
fn c113_web_preserves_the_actual_owner_and_validates_the_decision_after_reload() {
    for owner in [0, 1] {
        let g = winter_last(2, owner, 1, 4, false);
        let mut s = browser(&g);
        s.play(&serde_json::to_value(final_work(&g)).unwrap())
            .unwrap();
        s.harvest(&json!({"feeding":FeedingPlan::default()}))
            .unwrap();
        s.harvest(&json!({"breeding":BreedingPlan::simple(&g.public.players[0])}))
            .unwrap();
        let view = s.view();
        if owner == 1 {
            assert!(view["decision"].is_null());
            assert_eq!(view["public"]["round"], 5);
            continue;
        }
        assert_eq!(view["decision"]["type"], "winter_caretaker");
        let id = view["decision"]["decision_id"].as_u64().unwrap();
        let saved = s.export_save().unwrap();
        for confirmed in [false, true] {
            let mut branch = browser(&g);
            branch.import_save(&saved).unwrap();
            assert!(branch
                .resolve_decision(&json!({"decision_id":id+1,"confirmed":confirmed}))
                .is_err());
            assert_eq!(branch.export_save().unwrap(), saved);
            branch
                .resolve_decision(&json!({"decision_id":id,"confirmed":confirmed}))
                .unwrap();
            let after = branch.view();
            assert_eq!(after["public"]["round"], 5);
            assert_eq!(
                after["public"]["players"][0]["supply"]["vegetable"],
                u32::from(confirmed)
            );
            let done = branch.export_save().unwrap();
            branch.import_save(&done).unwrap();
            assert_eq!(branch.export_save().unwrap(), done);
        }
    }
}
