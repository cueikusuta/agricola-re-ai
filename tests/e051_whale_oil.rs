use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Space};

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn with_whale_oil() -> Game {
    let cards = card_set_for_game(2, true);
    let mut hands = vec![vec!["E051".to_owned(), "B121".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = cards
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !matches!(c.id.as_str(), "E051" | "B121"));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 51,
            additional_action_space_enabled: true,
        },
        cards,
        hands,
        0,
    )
    .unwrap()
}

#[test]
fn whale_oil_has_the_printed_wood_cost() {
    let set = card_set_for_game(2, true);
    assert_eq!(set.definition("E051").unwrap().cost, vec![(Good::Wood, 1)]);
}

#[test]
fn whale_oil_pays_exactly_one_wood_on_purchase() {
    let mut g = with_whale_oil();
    let buy = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E051".to_owned(),
        },
    };
    let before = g.save_json().unwrap();
    assert!(g.apply(buy.clone()).is_err());
    assert_eq!(g.save_json().unwrap(), before);
    g.apply(take(Space::Forest)).unwrap();
    g.apply(take(Space::ClayPit)).unwrap();
    let wood = g.public.players[0].supply.wood;
    g.apply(buy).unwrap();
    assert_eq!(g.public.players[0].supply.wood, wood - 1);
    let bought = g.save_json().unwrap();
    assert_eq!(
        Game::load_json(&bought).unwrap().save_json().unwrap(),
        bought
    );
}
