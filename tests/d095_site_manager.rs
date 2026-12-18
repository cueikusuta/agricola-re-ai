// D095: the regular worker action, exact major quotes and logged decisions.
use agricola_re_ai::cards::{
    verified_basic_card_set, CardDefinition, CardEffect, CardKind, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, BakeAllocation, Detail, PurchaseMode};
use agricola_re_ai::model::{Game, Good, Improvement, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, SiteManagerOption, Transition};
use agricola_re_ai::Config;

fn start() -> Game {
    start_with_seed(7)
}

fn start_with_seed(seed: u64) -> Game {
    let mut cards = verified_basic_card_set(2).unwrap();
    cards.definitions.push(
        agricola_re_ai::cards::card_set_for_game(2, true)
            .definition("B003")
            .unwrap()
            .clone(),
    );
    cards.definitions.push(CardDefinition {
        id: "D095".into(),
        kind: CardKind::Occupation,
        cost: Vec::new(),
        points: 0,
        effects: vec![CardEffect::OnPlaySiteManagerPurchase],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    });
    let ids = |kind| {
        cards
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !["D095", "B003"].contains(&c.id.as_str()))
            .map(|c| c.id.clone())
            .collect::<Vec<_>>()
    };
    let o = ids(CardKind::Occupation);
    let m = ids(CardKind::MinorImprovement);
    // Deal D095 and six other genuine occupations to the owner.
    let pool = agricola_re_ai::cards::card_set_for_game(2, true);
    let own = ["E110", "E111", "E113", "E107", "E117", "E118"];
    for id in own {
        cards
            .definitions
            .push(pool.definition(id).expect(id).clone());
    }

    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        },
        cards,
        vec![
            ["D095".to_string(), "B003".to_string()]
                .into_iter()
                .chain(own.into_iter().map(str::to_owned))
                .chain(m[..6].iter().cloned())
                .collect(),
            o[6..13].iter().chain(&m[6..13]).cloned().collect(),
        ],
        1,
    )
    .unwrap()
}

fn take(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn play() -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "D095".into(),
        },
    }
}

fn wave(game: &mut Game) -> Vec<SiteManagerOption> {
    let Transition::Paused(pending) = game.apply_with_decisions(play()).unwrap() else {
        panic!("D095 must wait for its owner when payable")
    };
    let PendingKind::SiteManagerPurchase { options } = pending.kind else {
        panic!("expected typed D095 purchase")
    };
    assert_eq!(pending.player, 0);
    options
}

fn resolve(
    game: &mut Game,
    option_index: usize,
    baking: Vec<BakeAllocation>,
) -> Result<Transition, String> {
    game.resolve_pending_and_resume(PendingResolution::SiteManagerPurchase {
        option_index,
        baking,
    })
}

fn regular() -> Game {
    let mut game = start();
    for space in [Space::ReedBank, Space::ClayPit, Space::Fishing] {
        take(&mut game, space);
    }
    game
}

#[test]
fn normal_last_worker_pays_food_for_only_one_clay_and_roundtrips() {
    let mut game = regular();
    assert!(!game.will_harvest_after_work());
    let options = wave(&mut game);
    assert_eq!(options.len(), 1);
    let only = &options[0];
    assert_eq!(only.improvement, Improvement::Fireplace2);
    assert_eq!(only.mode, PurchaseMode::Pay);
    assert_eq!(only.cost.get(&Good::Clay), Some(&1));
    assert_eq!(only.cost.get(&Good::Food), Some(&1));
    let p = game.public.players[0].supply.clone();
    let saved = game.save_json().unwrap();
    assert!(resolve(&mut game, 1, vec![]).is_err());
    assert!(resolve(
        &mut game,
        0,
        vec![BakeAllocation {
            improvement: Improvement::Fireplace2,
            grain: 1
        }]
    )
    .is_err());
    assert_eq!(game.save_json().unwrap(), saved);
    let mut restored = Game::load_json(&saved).unwrap();
    resolve(&mut game, 0, vec![]).unwrap();
    resolve(&mut restored, 0, vec![]).unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, p.food - 1);
    assert_eq!(owner.supply.clay, p.clay - 1);
    assert_eq!(owner.improvements, vec![Improvement::Fireplace2]);
    assert!(owner.cost_substitutions.is_empty());
    assert!(game.public.players[1].improvements.is_empty());
    let after = game.save_json().unwrap();
    assert_eq!(restored.save_json().unwrap(), after);
    assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
}

#[test]
fn job_still_plays_with_no_affordable_major_and_cpu_chooses_an_offered_one() {
    let mut game = start();
    take(&mut game, Space::Fishing);
    assert!(matches!(
        game.apply_with_decisions(play()).unwrap(),
        Transition::Completed
    ));
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "D095"));
    assert!(game.public.players[0].improvements.is_empty());
    let mut game = regular();
    game.apply(play()).unwrap();
    assert_eq!(
        game.public.players[0].improvements,
        vec![Improvement::Fireplace2]
    );
}

#[test]
fn two_material_types_may_be_replaced_but_neither_twice() {
    // Deliberately set up a small arithmetic fixture; actual work and market
    // purchase still go through the formal engine.
    let mut game = regular();
    let owner = &mut game.public.players[0];
    owner.supply.wood = 1;
    owner.supply.stone = 1;
    owner.supply.food = 2;
    let options = wave(&mut game);
    let (i, o) = options
        .iter()
        .enumerate()
        .find(|(_, o)| o.improvement == Improvement::Joinery)
        .unwrap();
    assert_eq!(o.cost.get(&Good::Food), Some(&2));
    assert_eq!(o.cost.get(&Good::Stone), Some(&1));
    assert_eq!(o.cost.get(&Good::Wood), Some(&1));
    assert_eq!(o.plan.substitutions.len(), 2);
    assert!(options
        .iter()
        .all(|o| o.plan.substitutions.iter().all(|s| s.amount == 1)));
    assert!(!options.iter().any(|o| o.improvement == Improvement::Well));
    resolve(&mut game, i, vec![]).unwrap();
    assert_eq!(
        game.public.players[0].improvements,
        vec![Improvement::Joinery]
    );
    assert!(game.public.players[0].cost_substitutions.is_empty());
}

fn harvest_before_play() -> Game {
    let mut game = start();
    while game.public.round < 4 {
        let turn = game.public.active_player;
        let spaces = game.available_spaces();
        let options = if turn == 0 {
            [
                Space::ClayPit,
                Space::Forest,
                Space::Fishing,
                Space::GrainSeeds,
            ]
        } else {
            [
                Space::ReedBank,
                Space::Fishing,
                Space::Forest,
                Space::DayLaborer,
            ]
        };
        let choice = options.into_iter().find(|s| spaces.contains(s)).unwrap();
        take(&mut game, choice);
    }
    assert_eq!(game.public.start_player, 1);
    for space in [Space::ReedBank, Space::ClayPit, Space::Fishing] {
        take(&mut game, space);
    }
    assert!(game.will_harvest_after_work());
    game
}

#[test]
fn last_worker_market_purchase_precedes_feeding() {
    let mut game = harvest_before_play();
    let options = wave(&mut game);
    let (i, o) = options
        .iter()
        .enumerate()
        .find(|(_, op)| {
            op.improvement == Improvement::Fireplace2 && op.cost.get(&Good::Food) == Some(&1)
        })
        .unwrap();
    assert_eq!(o.cost.get(&Good::Clay), Some(&1));
    resolve(&mut game, i, vec![]).unwrap();
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    assert!(game.public.players[0].cost_substitutions.is_empty());
    let after = game.save_json().unwrap();
    assert_eq!(Game::load_json(&after).unwrap().save_json().unwrap(), after);
}

#[test]
fn oven_uses_the_canonical_baking_allocation_inside_the_purchase() {
    let mut game = regular();
    let supply = &mut game.public.players[0].supply;
    supply.clay = 2;
    supply.stone = 1;
    supply.grain = 1;
    let before_food = supply.food;
    let options = wave(&mut game);
    let i = options
        .iter()
        .position(|o| o.improvement == Improvement::ClayOven && o.cost.get(&Good::Food) == Some(&1))
        .unwrap();
    resolve(
        &mut game,
        i,
        vec![BakeAllocation {
            improvement: Improvement::ClayOven,
            grain: 1,
        }],
    )
    .unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.grain, 0);
    assert_eq!(owner.supply.food, before_food + 4);
    assert!(owner.improvements.contains(&Improvement::ClayOven));
    assert!(owner.cost_substitutions.is_empty());
}

#[test]
fn visiting_major_market_later_cannot_reuse_site_managers_food_payment() {
    let mut game = regular();
    let i = wave(&mut game)
        .iter()
        .position(|o| o.improvement == Improvement::Fireplace2)
        .unwrap();
    resolve(&mut game, i, vec![]).unwrap();
    let owner = &game.public.players[0];
    assert!(owner.cost_substitutions.is_empty());
    let supply = &owner.supply;
    assert_eq!(supply.clay, 0);
    assert!(supply.food >= 1);
    // The other fireplace still needs all three clay; D095 didn't add a
    // passive rule. Use the public cost semantics, not a card report count.
    assert!(owner
        .resolve_cost_with_substitutions(
            agricola_re_ai::model::CostSubstitutionScope::ImprovementCost,
            &Improvement::Fireplace3.cost().into_iter().collect(),
        )
        .is_none());
}

#[test]
fn playing_site_manager_through_moonshine_still_grants_the_purchase() {
    // In this legal deal seed 2 draws D095 on the owner's second placement.
    let mut game = start_with_seed(2);
    for space in [Space::ReedBank, Space::ClayPit, Space::Fishing] {
        take(&mut game, space);
    }
    let tr = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B003".into(),
            },
        })
        .unwrap();
    let Transition::Paused(offer) = tr else {
        panic!("Moonshine waits for the owner");
    };
    let PendingKind::Custom {
        source_card,
        payload,
    } = &offer.kind
    else {
        panic!("expected the private drawn occupation");
    };
    assert_eq!(source_card, "B003");
    assert_eq!(payload["draw"]["card_id"], "D095");
    let saved_offer = game.save_json().unwrap();
    game = Game::load_json(&saved_offer).unwrap();
    let tr = game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"pay":true}),
        })
        .unwrap();
    assert!(
        matches!(tr, Transition::Paused(p) if matches!(p.kind, PendingKind::SiteManagerPurchase { .. }))
    );
    let saved_purchase = game.save_json().unwrap();
    game = Game::load_json(&saved_purchase).unwrap();
    resolve(&mut game, 0, vec![]).unwrap();
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "D095"));
    assert_eq!(
        game.public.players[0].improvements,
        vec![Improvement::Fireplace2]
    );
    assert!(game.cards.hands[1].iter().any(|id| id == "B003"));
    let bytes = game.save_json().unwrap();
    assert_eq!(Game::load_json(&bytes).unwrap().save_json().unwrap(), bytes);
}

#[test]
fn experimental_registration_plays_and_replays_at_two_three_and_four_seats() {
    use agricola_re_ai::cards::card_set_for_game;
    use Space::{Copse, DayLaborer, Fishing, Forest, GrainSeeds, Grove, ReedBank, ResourceMarket};
    assert!(verified_basic_card_set(2)
        .unwrap()
        .definition("D095")
        .is_none());
    for players in 2..=4 {
        assert!(card_set_for_game(players, false)
            .definition("D095")
            .is_none());
        let cards = card_set_for_game(players, true);
        let mut occ = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "D095");
        let mut minor = cards
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement);
        let hands = (0..players)
            .map(|seat| {
                let mut hand: Vec<_> = occ
                    .by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .chain(minor.by_ref().take(7))
                    .map(|c| c.id.clone())
                    .collect();
                if seat == 0 {
                    hand.push("D095".into());
                }
                hand
            })
            .collect();
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 7,
                additional_action_space_enabled: false,
            },
            cards,
            hands,
            1,
        )
        .unwrap();
        while game.public.active_player != 0 || game.public.workers_placed[0] == 0 {
            let spaces = game.available_spaces();
            let space = if game.public.active_player == 0 {
                Space::ClayPit
            } else {
                [
                    Forest,
                    Fishing,
                    ReedBank,
                    DayLaborer,
                    GrainSeeds,
                    Copse,
                    Grove,
                    ResourceMarket,
                ]
                .into_iter()
                .find(|s| spaces.contains(s))
                .expect("one legal non-clay space per opponent worker")
            };
            take(&mut game, space);
        }
        let offers = wave(&mut game);
        let i = offers
            .iter()
            .position(|o| {
                o.improvement == Improvement::Fireplace2 && o.cost.get(&Good::Food) == Some(&1)
            })
            .unwrap();
        resolve(&mut game, i, vec![]).unwrap();
        assert_eq!(
            game.public.players[0].improvements,
            vec![Improvement::Fireplace2]
        );
        assert!(game
            .public
            .players
            .iter()
            .skip(1)
            .all(|p| p.improvements.is_empty()));
        let save = game.save_json().unwrap();
        assert_eq!(Game::load_json(&save).unwrap().save_json().unwrap(), save);
    }
}
