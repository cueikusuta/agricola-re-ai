use agricola_re_ai::cards::{card_set_full_catalog, end_game_bonus};
use agricola_re_ai::model::{House, Player, Tile};

fn setup_player_with_rooms(house: House, rooms: usize, family: u8, cards: &[&str]) -> Player {
    let mut player = Player::new(0, 3);
    player.house = house;
    player.family = family;
    for cell in &mut player.farm {
        *cell = Default::default();
    }
    for cell in player.farm.iter_mut().take(rooms) {
        cell.tile = Tile::Room;
    }
    for &id in cards {
        player.played_cards.push(id.to_string());
    }
    player
}

#[test]
fn c030_half_timbered_house_scores_per_stone_room() {
    let set = card_set_full_catalog();
    assert!(set.definition("C030").is_some());

    let p_stone = setup_player_with_rooms(House::Stone, 3, 3, &["C030"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_stone, 0)), 3);

    let p_clay = setup_player_with_rooms(House::Clay, 3, 3, &["C030"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_clay, 0)), 0);
}

#[test]
fn c030_and_d034_arbitrate_exclusively_without_zero_point_blocking() {
    let set = card_set_full_catalog();

    // D034 alone: 4 rooms > 3 family -> +4; 3 rooms == 3 family -> 0.
    let p_d034_pass = setup_player_with_rooms(House::Stone, 4, 3, &["D034"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_d034_pass, 0)), 4);
    let p_d034_fail = setup_player_with_rooms(House::Stone, 3, 3, &["D034"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_d034_fail, 0)), 0);

    // D034 played first (0 pts) + C030 (3 pts) -> C030 still scores 3 pts.
    let p_both_d_first = setup_player_with_rooms(House::Stone, 3, 3, &["D034", "C030"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_both_d_first, 0)), 3);

    // Both qualify (4 rooms, 2 family -> D034=4, C030=4) -> at most one scores (4, never 8).
    let p_both_tie = setup_player_with_rooms(House::Stone, 4, 2, &["D034", "C030"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_both_tie, 0)), 4);

    // Both qualify (5 rooms, 2 family -> D034=4, C030=5) -> higher-scoring C030 wins (5, never 9).
    let p_both_c_wins = setup_player_with_rooms(House::Stone, 5, 2, &["D034", "C030"]);
    assert_eq!(end_game_bonus(&set, agricola_re_ai::score::ScoringInput::new(&p_both_c_wins, 0)), 5);
}
