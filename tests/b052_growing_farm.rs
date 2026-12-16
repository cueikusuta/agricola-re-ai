//! Growing Farm counts pasture spaces, not separately fenced enclosures.
#[path = "card_scenarios/harness.rs"]
mod harness;

use agricola_re_ai::cards::{can_play, card_set_for_game, verified_basic_card_set, CardKind};
use agricola_re_ai::model::{Good, Space};
use harness::Scenario;

const CARD: &str = "B052";

#[test]
fn b052_registered_only_in_experimental_pools() {
    for players in 2..=4 {
        let set = card_set_for_game(players, true);
        let card = set.definition(CARD).unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 2);
        assert_eq!(card.cost, vec![(Good::Clay, 2), (Good::Reed, 1)]);
        assert!(card_set_for_game(players, false).definition(CARD).is_none());
    }
    let normal = verified_basic_card_set(2).unwrap();
    assert_eq!(normal.definitions.len(), 59);
    assert!(normal.definition(CARD).is_none());
}

#[test]
fn b052_rules_agree_at_round_pasture_and_payment_boundaries() {
    for (round, regions, clay, reed, allowed) in [
        (1, vec![], 2, 1, true),
        (2, vec![], 2, 1, false),
        (3, vec![vec![1, 2]], 2, 1, true),
        (3, vec![vec![1], vec![2]], 2, 1, true),
        (4, vec![vec![1, 2]], 2, 1, false),
        (4, vec![vec![1, 2, 3]], 2, 1, true),
        (3, vec![vec![1, 2]], 1, 1, false),
        (3, vec![vec![1, 2]], 2, 0, false),
    ] {
        let mut s = Scenario::new(2);
        s.set_round(round)
            .give_hand_card(0, CARD)
            .set_good(0, Good::Clay, clay)
            .set_good(0, Good::Reed, reed);
        for (pos, cells) in regions.into_iter().enumerate() {
            s.add_pasture(0, (pos + 1) as u8, cells, None, 0);
        }
        let before = s.game.save_json().unwrap();
        let food = s.good(0, Good::Food);
        let meeting_food = s
            .game
            .public
            .accumulations
            .get(&Space::MeetingPlace)
            .copied()
            .unwrap_or(0);
        let set = &s.game.card_set;
        assert_eq!(
            can_play(set, set.definition(CARD).unwrap(), s.player(0), round, 0),
            allowed
        );
        assert_eq!(s.play_minor(CARD).is_ok(), allowed);
        if allowed {
            assert_eq!(
                s.good(0, Good::Food),
                food + meeting_food + u32::from(round)
            );
            assert_eq!(s.good(0, Good::Clay), 0);
            assert_eq!(s.good(0, Good::Reed), 0);
            assert_eq!(s.player(0).card_points, 2);
        } else {
            assert_eq!(s.game.save_json().unwrap(), before);
        }
    }
}

#[test]
fn b052_builds_one_three_space_pasture_then_plays_in_round_four() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::{Config, Game};

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec![CARD.to_owned()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut available = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = 7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement);
            hand.extend(available.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut g = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();
    for (first, second) in [
        (Space::Forest, Space::ClayPit),
        (Space::Forest, Space::ClayPit),
        (Space::Forest, Space::ReedBank),
    ] {
        for space in [first, Space::Fishing, second, Space::DayLaborer] {
            g.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    }
    assert_eq!(g.public.round, 4);
    g.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![1, 2, 3]],
        },
    })
    .unwrap();
    g.apply(Action {
        space: Space::Fishing,
        detail: Detail::None,
    })
    .unwrap();
    let owner = &g.public.players[0];
    assert_eq!(owner.pastures.len(), 1);
    assert_eq!(owner.pastures[0].cells.len(), 3);
    let food = owner.supply.food;
    let clay = owner.supply.clay;
    let reed = owner.supply.reed;
    let meeting_food = g
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);
    g.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    })
    .unwrap();
    let owner = &g.public.players[0];
    assert_eq!(owner.supply.food, food + meeting_food + 4);
    assert_eq!(owner.supply.clay, clay - 2);
    assert_eq!(owner.supply.reed, reed - 1);
    assert_eq!(owner.card_points, 2);
    let saved = g.save_json().unwrap();
    let replayed = Game::load_json(&saved).unwrap();
    assert_eq!(replayed.save_json().unwrap(), saved);
    assert_eq!(replayed.log.events, g.log.events);
}
