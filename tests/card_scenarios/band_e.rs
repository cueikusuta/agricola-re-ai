//! E-deck card scenarios.

use super::harness::Scenario;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Crop, Good, Space};

#[test]
fn e061_play_requires_two_grain_fields_and_pays_cost() {
    for grain_fields in 0..=2 {
        let mut s = Scenario::new(2);
        s.set_good(0, Good::Clay, 2)
            .set_good(0, Good::Stone, 2)
            .set_field(0, 2, Some((Crop::Vegetable, 2)))
            .give_hand_card(0, "E061");
        for i in 0..grain_fields {
            s.set_field(0, 3 + i, Some((Crop::Grain, 1)));
        }
        let result = s.play_minor("E061");
        assert_eq!(result.is_ok(), grain_fields == 2);
        if grain_fields == 2 {
            assert_eq!(s.good(0, Good::Clay), 0);
            assert_eq!(s.good(0, Good::Stone), 0);
            assert!(s.player(0).played_cards.iter().any(|id| id == "E061"));
            assert_eq!(s.game.card_set.definition("E061").unwrap().points, 1);
        }
    }
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Clay, 2)
        .set_good(0, Good::Stone, 2)
        .set_field(0, 2, Some((Crop::Grain, 2)))
        .set_field(0, 3, None)
        .give_hand_card(0, "E061");
    s.game.public.players[0].farm[3].field_stones = 1;
    assert!(s.play_minor("E061").is_err(), "stones are not grain");
}

#[test]
fn e061_harvest_start_without_fields_and_non_owner() {
    let mut s = Scenario::new(2);
    s.set_round(4)
        .set_good(0, Good::Food, 0)
        .set_good(1, Good::Food, 0)
        .place_played_card(0, "E061");
    // One worker remains; Forest adds no food. Preview stops after field phase,
    // before feeding, so the exact harvest-start gain is observable.
    s.game.public.workers_placed = s.game.public.work_quota.clone();
    s.game.public.workers_placed[0] -= 1;
    let action = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    let preview = s.game.preview_harvest(&action, None).unwrap();
    assert_eq!(preview.players[0].supply.food, 4);
    assert_eq!(preview.players[1].supply.food, 0);
    assert_eq!(s.good(0, Good::Food), 0, "preview must not commit");
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.player(0).begging, 0, "gain is available for feeding");
    assert_eq!(s.player(1).begging, 4, "unplayed card gives no food");

    s.set_round(7).set_good(0, Good::Food, 0);
    s.game.public.active_player = 0;
    s.game.public.used.clear();
    s.game.public.workers_placed = s.game.public.work_quota.clone();
    s.game.public.workers_placed[0] -= 1;
    let second = s.game.preview_harvest(&action, None).unwrap();
    assert_eq!(
        second.players[0].supply.food, 4,
        "gain repeats each harvest"
    );
}

#[test]
fn e061_does_not_trigger_in_a_non_harvest_round() {
    let mut s = Scenario::new(2);
    s.set_round(3)
        .set_good(0, Good::Food, 0)
        .place_played_card(0, "E061");
    s.game.public.workers_placed = s.game.public.work_quota.clone();
    s.game.public.workers_placed[0] -= 1;
    s.must_apply(Space::Forest, Detail::None);
    assert_eq!(s.good(0, Good::Food), 0);
}
