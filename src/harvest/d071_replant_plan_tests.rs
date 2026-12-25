use super::*;
use crate::model::Crop;

fn replant(cell: usize, crop: Crop) -> (usize, Crop) {
    (cell, crop)
}

// D071 植え替え plan hygiene: each field is named at most once and only
// inside the farmyard, mirroring the D070 target validation. The
// exactly-one-good and seed-payment conditions are execution checks.
#[test]
fn d071_plan_accepts_distinct_in_range_cells() {
    let plan = FeedingPlan {
        d071_replants: vec![replant(1, Crop::Grain), replant(4, Crop::Vegetable)],
        ..Default::default()
    };
    plan.validate().unwrap();
}

#[test]
fn d071_plan_rejects_duplicate_cells() {
    let plan = FeedingPlan {
        d071_replants: vec![replant(2, Crop::Grain), replant(2, Crop::Vegetable)],
        ..Default::default()
    };
    assert!(plan.validate().is_err());
}

#[test]
fn d071_cannot_replant_the_grain_e112_did_not_harvest() {
    let mut game = Game::with_cards(
        crate::model::Config::default(),
        crate::cards::card_set_for_game(2, true),
    )
    .unwrap();
    let p = &mut game.public.players[0];
    p.played_cards
        .extend(["E112".to_owned(), "D071".to_owned()]);
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    let before = game.public.clone();
    let mut plans = vec![FeedingPlan::default(); game.config.players];
    plans[0].e112_leave_crop_fields = vec![2];
    plans[0].d071_replants = vec![replant(2, Crop::Grain)];
    assert!(game
        .harvest_fields_with_plan(&plans)
        .unwrap_err()
        .contains("D071 requires an actual harvest"));
    assert_eq!(game.public, before);
    plans[0].d071_replants.clear();
    game.harvest_fields_with_plan(&plans).unwrap();
    assert_eq!(
        game.public.players[0].farm[2].tile,
        before.players[0].farm[2].tile
    );
    assert_eq!(
        game.public.players[0].supply.grain,
        before.players[0].supply.grain + 1
    );
}

#[test]
fn d071_plan_rejects_out_of_range_cells() {
    let plan = FeedingPlan {
        d071_replants: vec![replant(FARM_CELLS, Crop::Grain)],
        ..Default::default()
    };
    assert!(plan.validate().is_err());
}
