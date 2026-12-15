use agricola_re_ai::model::Space;
use agricola_re_ai::worker_placement_ops::{
    can_play_e021_sheep_rug, e021_can_ignore_occupation, e150_can_ignore_occupation,
    e150_stone_room_cost, PlacedWorkerToken, SpaceOccupancyLedger, WorkerTokenKind,
    E021_PRINTED_POINTS,
};

fn place_regular(ledger: &mut SpaceOccupancyLedger, space: Space, player: usize) {
    ledger.place_worker(
        space,
        PlacedWorkerToken {
            player,
            kind: WorkerTokenKind::Regular,
        },
        true,
    );
}

#[test]
fn e021_sheep_rug_prereq_cost_and_occupation_ignore() {
    // E021-prereq-rejected
    assert!(can_play_e021_sheep_rug(3).is_err());

    // E021-prereq-and-cost-ok
    assert_eq!(can_play_e021_sheep_rug(4), Ok(3));
    assert_eq!(E021_PRINTED_POINTS, 1);

    let mut ledger = SpaceOccupancyLedger::new();
    // E021-occupied (by another player)
    place_regular(&mut ledger, Space::FamilyGrowthWithRoom, 1);
    assert!(e021_can_ignore_occupation(
        &ledger,
        0,
        Space::FamilyGrowthWithRoom
    ));

    // E021-other-space
    place_regular(&mut ledger, Space::Forest, 1);
    assert!(!e021_can_ignore_occupation(&ledger, 0, Space::Forest));

    // E021-own-person-rejected
    let mut own_ledger = SpaceOccupancyLedger::new();
    place_regular(&mut own_ledger, Space::FamilyGrowthWithRoom, 0);
    assert!(!e021_can_ignore_occupation(
        &own_ledger,
        0,
        Space::FamilyGrowthWithRoom
    ));
}

#[test]
fn e150_rock_beater_stone_room_discount_and_resource_market_ignore() {
    // E150-stone-room-discount: 5 stone + 2 reed -> 3 stone + 2 reed
    assert_eq!(e150_stone_room_cost(5, 2), (3, 2));

    // E150-occupied-resource-market (by another player)
    let mut ledger = SpaceOccupancyLedger::new();
    place_regular(&mut ledger, Space::ResourceMarket, 1);
    assert!(e150_can_ignore_occupation(
        &ledger,
        0,
        Space::ResourceMarket
    ));

    // Own person on ResourceMarket is not ignored
    let mut own_ledger = SpaceOccupancyLedger::new();
    place_regular(&mut own_ledger, Space::ResourceMarket, 0);
    assert!(!e150_can_ignore_occupation(
        &own_ledger,
        0,
        Space::ResourceMarket
    ));

    // Other spaces (e.g., WesternQuarry provides stone only) are not eligible
    place_regular(&mut ledger, Space::WesternQuarry, 1);
    assert!(!e150_can_ignore_occupation(
        &ledger,
        0,
        Space::WesternQuarry
    ));
}
