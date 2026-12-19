//! Up-to field placement (`auto_plow_up_to_fields`): the shared helper
//! behind A020's 「畑2つまで」 on-play plow and the action-less
//! round-start field-tile deliveries (A019/B020). Ported from PR #813's
//! branch tests to main's engine test modules; the field-gain dispatch
//! probes of the original branch stay with the branch-only dispatcher
//! subsystem and are not re-created here.

use super::*;

fn fill_fields(player: &mut Player, cells: usize) {
    for cell in player.farm.iter_mut().take(cells) {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        cell.stable = false;
    }
}

#[test]
fn auto_plow_up_to_fields_places_requested_number_when_space_allows() {
    let mut player = Player::new(0, 0);
    let placed = auto_plow_up_to_fields(&mut player, 2, true).expect("legal cells remain");
    assert_eq!(placed, 2);
    assert_eq!(player.fields(), 2);
}

#[test]
fn auto_plow_up_to_fields_places_only_the_remaining_legal_field() {
    let mut player = Player::new(0, 0);
    fill_fields(&mut player, FARM_CELLS - 1);
    let placed = auto_plow_up_to_fields(&mut player, 2, true).expect("up-to never errors");
    assert_eq!(placed, 1);
    assert_eq!(player.fields(), FARM_CELLS);
}

#[test]
fn auto_plow_up_to_fields_places_nothing_on_a_full_farm_without_error() {
    let mut player = Player::new(0, 0);
    fill_fields(&mut player, FARM_CELLS);
    let placed = auto_plow_up_to_fields(&mut player, 1, true).expect("up-to never errors");
    assert_eq!(placed, 0);
    assert_eq!(player.fields(), FARM_CELLS);
}
