use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::work_phase_end_triggers::{
    active_clay_accumulation_spaces, evaluate_e143_hewer, evaluate_e158_stone_custodian,
    STONE_ACCUMULATION_SPACES,
};

#[test]
fn e143_hewer_triggers_from_round_3_when_all_clay_spaces_unoccupied() {
    let clay_2p = active_clay_accumulation_spaces(2);
    assert_eq!(clay_2p, vec![Space::ClayPit]);

    // Before round 3: does not trigger even if all clay spaces are unoccupied.
    assert!(evaluate_e143_hewer(2, &[], &clay_2p).is_empty());

    // Round 3+ with all clay spaces unoccupied: gains 1 Stone and 1 Food.
    assert_eq!(
        evaluate_e143_hewer(3, &[Space::Forest, Space::ReedBank], &clay_2p),
        vec![(Good::Stone, 1), (Good::Food, 1)]
    );

    // Occupied ClayPit blocks trigger.
    assert!(evaluate_e143_hewer(5, &[Space::ClayPit], &clay_2p).is_empty());
}

#[test]
fn e143_hewer_checks_hollow_in_3p_and_4p_games() {
    let clay_4p = active_clay_accumulation_spaces(4);
    assert_eq!(clay_4p, vec![Space::ClayPit, Space::Hollow]);

    // Hollow occupied blocks E143 in 4-player game.
    assert!(evaluate_e143_hewer(4, &[Space::Hollow], &clay_4p).is_empty());

    // Both unoccupied triggers E143.
    assert_eq!(
        evaluate_e143_hewer(14, &[Space::WesternQuarry], &clay_4p),
        vec![(Good::Stone, 1), (Good::Food, 1)]
    );
}

#[test]
fn e158_stone_custodian_counts_stone_spaces_not_stones() {
    assert_eq!(
        STONE_ACCUMULATION_SPACES,
        [Space::WesternQuarry, Space::EasternQuarry]
    );

    // E158-none
    assert_eq!(
        evaluate_e158_stone_custodian(&[(Space::WesternQuarry, 0), (Space::EasternQuarry, 0)]),
        0
    );

    // E158-one-space
    assert_eq!(
        evaluate_e158_stone_custodian(&[(Space::WesternQuarry, 1), (Space::EasternQuarry, 0)]),
        1
    );

    // E158-two-spaces
    assert_eq!(
        evaluate_e158_stone_custodian(&[(Space::WesternQuarry, 2), (Space::EasternQuarry, 1)]),
        2
    );

    // E158-multiple-stones-one-space: 3 stones on WesternQuarry still yields 1 food.
    assert_eq!(
        evaluate_e158_stone_custodian(&[(Space::WesternQuarry, 3), (Space::EasternQuarry, 0)]),
        1
    );

    // Non-stone spaces and duplicate entries are ignored/deduplicated.
    assert_eq!(
        evaluate_e158_stone_custodian(&[
            (Space::Forest, 5),
            (Space::WesternQuarry, 2),
            (Space::WesternQuarry, 4),
        ]),
        1
    );
}
