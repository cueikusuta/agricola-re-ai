//! Drive Web final worker and harvest requests before, not after, the boundary.
use agricola_re_ai::cards::{
    card_set_for_game, CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::FeedingPlan;
use agricola_re_ai::model::{Config, Game, RoundSpaceAction, RoundSpacePayload, Space};
use agricola_re_ai::pending::PendingKind;
use agricola_re_ai::web::Session;
use serde_json::json;

fn before_last_worker(owner: usize, due: u8) -> (Game, Space) {
    let mut cards = card_set_for_game(2, true);
    assert!(cards.definition("D091").is_none());
    cards.definitions.push(CardDefinition {
        id: "D091".into(),
        kind: CardKind::Occupation,
        points: 0,
        cost: vec![],
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![CardEffect::OnPlayPlaceOnRoundSpaces {
            targets: RoundSpaceTargets::Offsets(vec![4, 7, 10]),
            payloads: vec![RoundSpacePayload::FieldTile],
            action: Some(RoundSpaceAction::Plow { food_cost: 1 }),
            from_supply: false,
        }],
    });
    let mut hands = vec![Vec::<String>::new(); 2];
    hands[owner].push("D091".into());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = cards
            .definitions
            .iter()
            .filter(|def| def.kind == kind && def.id != "D091");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                deck.by_ref()
                    .take(7 - usize::from(seat == owner && kind == CardKind::Occupation))
                    .map(|def| def.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 23,
            ..Config::default()
        },
        cards,
        hands,
        1,
    )
    .unwrap();
    let mut installed = false;
    loop {
        let legal = game.legal_spaces();
        let space = [
            Space::DayLaborer,
            Space::Fishing,
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| legal.contains(space))
        .unwrap();
        if game.public.round + 1 == due && game.public.workers_placed.iter().sum::<u8>() == 3 {
            assert_eq!(game.public.active_player, 0);
            assert!(installed);
            assert!(game.pending().is_none());
            return (game, space);
        }
        if !installed && game.public.active_player == owner {
            game.apply(Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "D091".into(),
                },
            })
            .unwrap();
            installed = true;
        } else {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
}

#[test]
fn live_web_crosses_harvest_and_normal_boundaries_with_human_or_cpu_reservation() {
    for due in [5, 11] {
        for owner in [0, 1] {
            let (game, space) = before_last_worker(owner, due);
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut wrapper = session.export_save().unwrap();
            wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
            session.import_save(&wrapper).unwrap();
            // Only the before-work state is imported. The next-round pending
            // must originate directly in Session, not in the saved fixture.
            session
                .play(&json!({"space":space,"detail":"None"}))
                .unwrap();
            if due == 5 {
                assert_eq!(session.view()["harvest"]["phase"], "feeding");
                session
                    .harvest(&json!({"feeding":FeedingPlan::default()}))
                    .unwrap();
                assert_eq!(session.view()["harvest"]["phase"], "breeding");
                session.harvest(&json!({"breeding":{"births":[]}})).unwrap();
            }
            let after = session.export_save().unwrap();
            let result = Game::load_json(&after["game"].to_string()).unwrap();
            assert_eq!(result.public.round, due);
            if owner == 0 {
                let pending = result
                    .pending()
                    .expect("human's round-space choice must not be auto-declined");
                assert_eq!(pending.player, 0);
                let PendingKind::RoundSpace { round, entries } = &pending.kind else {
                    panic!("expected round-space choice");
                };
                assert_eq!(*round, due);
                assert_eq!(entries[0].card_id, "D091");
                assert!(result.public.players[0]
                    .round_space_deliveries
                    .contains_key(&due));
            } else {
                assert!(result.pending().is_none());
                assert_eq!(result.public.active_player, 0);
                assert!(!result.public.players[1]
                    .round_space_deliveries
                    .contains_key(&due));
                assert!(result
                    .log
                    .events
                    .iter()
                    .any(|event| event.player == Some(owner)
                        && event.payload["PendingResolution"]["round_space"]["round"] == due
                        && event.payload["PendingResolution"]["round_space"]["delivery"]
                            ["card_id"]
                            == "D091"));
            }
        }
    }
}
