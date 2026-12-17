use agricola_re_ai::model::{Animal, Config, Game, Good, RoundCard, Space};
use agricola_re_ai::space_accum::{
    accumulation_count, add_to_accumulation, board_accumulation_total, canonical_space_id,
    compare_accumulation_spaces, count_spaces_meeting_threshold, diff_accumulation_spaces,
    eval_board_accumulation_total, find_equal_pair_of_same_kind, is_accumulation_space,
    is_animal_accumulation, is_building_resource_accumulation, meets_per_good_thresholds,
    move_between_accumulations, parse_canonical_space_id, space_accum_kind, AccumGoodFilter,
    AccumSource, CompareOp, SpaceAccumKind, SpaceQueryContext, SpaceSelector, ALL_SPACES,
};

#[test]
fn canonical_space_ids_roundtrip_and_aliases_parse() {
    for &space in ALL_SPACES {
        let id = canonical_space_id(space);
        assert_eq!(parse_canonical_space_id(id), Some(space));
    }
    assert_eq!(
        parse_canonical_space_id("traveling_players"),
        Some(Space::TravelingPlayers)
    );
    assert_eq!(
        parse_canonical_space_id("small_theater"),
        Some(Space::TravelingPlayers)
    );
    assert_eq!(
        parse_canonical_space_id("pig_market"),
        Some(Space::PigMarket)
    );
    assert_eq!(
        parse_canonical_space_id("boar_market"),
        Some(Space::PigMarket)
    );
    assert_eq!(parse_canonical_space_id("nonexistent_space"), None);

    assert!(is_accumulation_space(Space::Forest));
    assert!(is_building_resource_accumulation(Space::WesternQuarry));
    assert!(is_animal_accumulation(Space::CattleMarket));
    assert!(!is_accumulation_space(Space::DayLaborer));
    assert_eq!(
        space_accum_kind(Space::Fishing),
        Some(SpaceAccumKind::Good(Good::Food))
    );
}

#[test]
fn space_selectors_cover_categories_revealed_rounds_pairs_and_neighbor() {
    let mut game = Game::new(Config::default());
    game.public.revealed = vec![
        RoundCard::MajorImprovement,
        RoundCard::Fencing,
        RoundCard::SheepMarket,
        RoundCard::WesternQuarry,
    ];
    let ctx = SpaceQueryContext {
        reference_space: Some(Space::WesternQuarry),
        right_neighbor_last_used: Some(Space::ClayPit),
    };

    assert!(SpaceSelector::AnyWoodAccumulation.matches(&game.public, Space::Forest, &ctx));
    assert!(SpaceSelector::AnyWoodAccumulation.matches(&game.public, Space::Copse, &ctx));
    assert!(!SpaceSelector::AnyWoodAccumulation.matches(&game.public, Space::ClayPit, &ctx));
    assert!(SpaceSelector::AnyNonAccumulation.matches(&game.public, Space::DayLaborer, &ctx));
    assert!(SpaceSelector::MostRecentlyRevealedRoundSpace.matches(
        &game.public,
        Space::WesternQuarry,
        &ctx
    ));
    assert!(SpaceSelector::RoundSlot(3).matches(&game.public, Space::SheepMarket, &ctx));
    assert!(SpaceSelector::RoundSlotRange { start: 2, end: 4 }.matches(
        &game.public,
        Space::Fencing,
        &ctx
    ));
    assert!(!SpaceSelector::RoundSlotRange { start: 2, end: 4 }.matches(
        &game.public,
        Space::MajorImprovement,
        &ctx
    ));
    assert!(
        SpaceSelector::OtherOfPair(Space::WesternQuarry, Space::EasternQuarry).matches(
            &game.public,
            Space::EasternQuarry,
            &ctx
        )
    );
    assert!(SpaceSelector::RightNeighborLastUsed.matches(&game.public, Space::ClayPit, &ctx));
}

#[test]
fn board_totals_comparisons_equal_pairs_and_per_good_thresholds() {
    let mut game = Game::new(Config::default());
    game.public.accumulations.clear();
    game.public.animal_accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::Copse, 3);
    game.public.accumulations.insert(Space::ClayPit, 2);
    game.public.accumulations.insert(Space::ReedBank, 1);
    game.public.accumulations.insert(Space::Fishing, 2);
    game.public.accumulations.insert(Space::TravelingPlayers, 5);
    game.public.accumulations.insert(Space::WesternQuarry, 2);
    game.public.accumulations.insert(Space::EasternQuarry, 0);
    game.public
        .animal_accumulations
        .insert(Space::SheepMarket, 3);

    // B139 / C158 board-wide sums
    assert_eq!(
        board_accumulation_total(&game.public, AccumGoodFilter::Good(Good::Wood)),
        6
    );
    assert!(eval_board_accumulation_total(
        &game.public,
        AccumGoodFilter::Good(Good::Wood),
        CompareOp::Gte,
        6
    ));
    // D143 non-wood goods (clay 2 + reed 1 + fishing 2 + theater 5 + stone 2 = 12)
    assert_eq!(
        board_accumulation_total(&game.public, AccumGoodFilter::NonWoodGoods),
        12
    );

    // C159 漁師の友人: TravelingPlayers > Fishing, diff = 3
    assert!(compare_accumulation_spaces(
        &game.public,
        Space::TravelingPlayers,
        Space::Fishing,
        CompareOp::Gt
    ));
    assert_eq!(
        diff_accumulation_spaces(&game.public, Space::TravelingPlayers, Space::Fishing),
        3
    );

    // C154 双子の研究者: Forest (3 wood) and Copse (3 wood) match
    assert_eq!(
        find_equal_pair_of_same_kind(&game.public, 1),
        Some((Space::Forest, Space::Copse, 3))
    );

    // D110 養魚家: reed >= 1, clay >= 2, wood >= 3
    assert!(meets_per_good_thresholds(
        &game.public,
        &[(Good::Reed, 1), (Good::Clay, 2), (Good::Wood, 3)]
    ));
    assert!(!meets_per_good_thresholds(
        &game.public,
        &[(Good::Reed, 2), (Good::Clay, 2)]
    ));

    // E158 石材保管人: count stone accum spaces with >= 1 stone (WesternQuarry=2, EasternQuarry=0 -> 1)
    assert_eq!(
        count_spaces_meeting_threshold(
            &game.public,
            &SpaceSelector::AnyStoneAccumulation,
            1,
            &SpaceQueryContext::default()
        ),
        1
    );
}

#[test]
fn add_and_move_between_accumulations_enforce_invariants() {
    let mut game = Game::new(Config::default());
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::Fishing, 1);
    game.public.accumulations.insert(Space::TravelingPlayers, 4);
    game.public
        .animal_accumulations
        .insert(Space::CattleMarket, 1);
    game.public.players[0].supply.wood = 2;

    // B028 林学教育: return 2 wood from owner supply to Forest
    let new_forest = add_to_accumulation(
        &mut game.public,
        Space::Forest,
        2,
        AccumSource::OwnerSupply(0),
    )
    .unwrap();
    assert_eq!(new_forest, 5);
    assert_eq!(game.public.players[0].supply.wood, 0);

    // C156 装蹄師: add 1 cattle from general supply to CattleMarket
    let new_cattle = add_to_accumulation(
        &mut game.public,
        Space::CattleMarket,
        1,
        AccumSource::GeneralSupply,
    )
    .unwrap();
    assert_eq!(new_cattle, 2);
    assert_eq!(accumulation_count(&game.public, Space::CattleMarket), 2);

    // E166 肉焼き名人: move 2 food from TravelingPlayers to Fishing
    let (from_left, to_now) =
        move_between_accumulations(&mut game.public, Space::TravelingPlayers, Space::Fishing, 2)
            .unwrap();
    assert_eq!((from_left, to_now), (2, 3));

    // Rejections: non-accumulation space, mismatched kind, insufficient stock, same space
    assert!(add_to_accumulation(
        &mut game.public,
        Space::DayLaborer,
        1,
        AccumSource::GeneralSupply
    )
    .is_err());
    assert!(
        move_between_accumulations(&mut game.public, Space::Forest, Space::ClayPit, 1).is_err()
    );
    assert!(
        move_between_accumulations(&mut game.public, Space::Fishing, Space::Fishing, 1).is_err()
    );
    assert!(move_between_accumulations(
        &mut game.public,
        Space::Fishing,
        Space::TravelingPlayers,
        99
    )
    .is_err());
    assert_eq!(
        board_accumulation_total(&game.public, AccumGoodFilter::Animal(Animal::Cattle)),
        2
    );
}
