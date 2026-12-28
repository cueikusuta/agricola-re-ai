use super::*;

#[test]
fn b048_web_minor_cost_choice_quotes_each_branch_and_replays() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::Action;

    let cards = card_set_for_game(4, true);
    let featured = ["B048", "A101"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|card| card.id.clone()),
            );
        }
    }
    let config = Config {
        players: 4,
        seed: 48048,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), cards, hands, 0).unwrap();
    let others = |game: &mut Game| {
        for space in [Space::ClayPit, Space::Fishing, Space::ReedBank] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    };
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A101".into(),
        },
    })
    .unwrap();
    others(&mut game);
    for space in [Space::Forest, Space::Copse, Space::Grove, Space::DayLaborer] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    let mut session = Session::new(config).unwrap();
    session.game = game;
    let request = |option: usize| {
        json!({
            "kind": "work", "space": Space::MeetingPlace,
            "detail": {"PlayMinorCostOption": {"card_id": "B048", "cost_option": option}}
        })
    };
    let before = session.game.save_json().unwrap();
    assert_eq!(session.preview_action(&request(0)).unwrap()["legal"], true);
    assert_eq!(session.preview_action(&request(1)).unwrap()["legal"], false);
    assert!(session.play(&request(1)).is_err());
    assert_eq!(session.game.save_json().unwrap(), before);

    session
        .game
        .apply(Action {
            space: Space::ResourceMarket,
            detail: Detail::None,
        })
        .unwrap();
    others(&mut session.game);
    let wood = session.game.public.players[0].supply.wood;
    assert!(wood >= 2);
    assert_eq!(session.game.public.players[0].supply.stone, 1);
    for (option, expected) in [(0, (wood - 2, 1)), (1, (wood, 0))] {
        let mut branch = session.clone();
        let input = request(option);
        assert_eq!(branch.preview_action(&input).unwrap()["legal"], true);
        branch.play(&input).unwrap();
        let supply = &branch.game.public.players[0].supply;
        assert_eq!((supply.wood, supply.stone), expected);
        assert_eq!(
            branch.game.public.card_accumulations[&0]["B048"][&Good::Food],
            2
        );
        let saved = branch.export_save().unwrap();
        let mut restored = session.clone();
        restored.import_save(&saved).unwrap();
        assert_eq!(restored.game.public, branch.game.public);
    }
}
