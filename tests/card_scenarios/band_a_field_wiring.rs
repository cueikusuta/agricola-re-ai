//! Scenario regressions for field-gain wiring on A019 and A020.
//!
//! The lower-level event probes live beside the dispatcher; these scenarios
//! exercise each card's public Game path and the resulting farm state.

use super::harness::Scenario;
use agricola_re_ai::model::{Good, RoundSpacePayload, FARM_CELLS};

#[test]
fn a019_scheduled_field_tile_is_plowed_at_round_start() {
    let mut scenario = Scenario::new(2);
    scenario.place_played_card(0, "A019");
    scenario.game.public.players[0].schedule_round_space_delivery(
        2,
        "A019",
        RoundSpacePayload::FieldTile,
    );

    scenario
        .game
        .start_round()
        .expect("A019's scheduled field delivery resolves");

    assert_eq!(scenario.game.public.round, 2);
    assert_eq!(scenario.player(0).fields(), 1);
    assert!(!scenario.player(0).round_space_deliveries.contains_key(&2));
}

#[test]
fn a020_plows_only_the_one_remaining_legal_field() {
    let mut scenario = Scenario::new(2);
    for cell in 0..(FARM_CELLS - 1) {
        scenario.set_field(0, cell, None);
    }
    scenario
        .set_good(0, Good::Grain, 1)
        .give_hand_card(0, "A020");

    scenario.play_minor("A020").expect("A020 is affordable");

    assert_eq!(
        scenario.player(0).fields(),
        FARM_CELLS,
        "A020's up-to-2 placement stops at the single remaining legal site"
    );
}
