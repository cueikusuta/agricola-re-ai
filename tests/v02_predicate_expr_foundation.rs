use agricola_re_ai::cards::{CardDefinition, CardKind, CardSet, PostPlayDestination};
use agricola_re_ai::model::{Animal, Config, Crop, Game, Good, House, Improvement, Space, Tile};
use agricola_re_ai::predicate_expr::{
    major_improvement_matches, minor_card_matches, CmpOp, CountSource, CrossPlayerMetric,
    FieldStateFilter, HistoryMetric, ImprovementFilter, ImprovementFilterKind, OrdinalScope,
    OtherPlayerScope, PlayerScope, PredicateContext, PredicateEventMetrics, V02Predicate,
    WorkerOrdinal,
};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn round_stage_resource_and_missing_material_predicates() {
    let mut game = Game::new(Config::default());
    game.public.round = 7;
    game.public.players[0].supply.food = 7;
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.clay = 0;
    game.public.players[0].supply.reed = 1;
    game.public.players[0].supply.stone = 0;

    let ctx = PredicateContext::new(&game.public, &game.card_set, 0);

    assert_eq!(CountSource::CurrentRound.eval(&ctx), 7);
    assert_eq!(CountSource::CompletedRounds.eval(&ctx), 6);
    assert_eq!(CountSource::CompletedHarvests.eval(&ctx), 1); // R4 completed
    assert_eq!(CountSource::RemainingHarvests.eval(&ctx), 5); // R7,9,11,13,14
    assert_eq!(CountSource::RemainingFutureStages.eval(&ctx), 4); // R9,11,13,14
    assert_eq!(CountSource::MissingBuildingMaterials.eval(&ctx), 2); // clay & stone

    // C111 小動物飼育員: food >= current_round
    let c111 = V02Predicate::CompareCount {
        lhs: CountSource::Resource(Good::Food),
        op: CmpOp::Gte,
        rhs: CountSource::CurrentRound,
    };
    assert!(c111.eval(&ctx));

    // B014 鷹の塔: round <= 7
    let b014 = V02Predicate::CompareCount {
        lhs: CountSource::CurrentRound,
        op: CmpOp::Lte,
        rhs: CountSource::Const(7),
    };
    assert!(b014.eval(&ctx));
}

#[test]
fn unplaced_workers_placement_ordinals_and_cross_player_comparisons() {
    let mut game = Game::new(Config {
        players: 3,
        ..Config::default()
    });
    game.public.work_quota = vec![2, 2, 2];
    game.public.workers_placed = vec![2, 1, 1];
    // C157 資源分析者: player 0 strictly leads all others in >= 2 building materials (wood & clay)
    game.public.players[0].supply.wood = 5;
    game.public.players[0].supply.clay = 4;
    game.public.players[1].supply.wood = 2;
    game.public.players[1].supply.clay = 3;
    game.public.players[2].supply.wood = 1;
    game.public.players[2].supply.clay = 2;
    // D127 稼ぎ頭: player 0 has fewer rooms than everyone else if others have 3
    game.public.players[1].farm[2].tile = Tile::Room;
    game.public.players[2].farm[2].tile = Tile::Room;

    let ctx = PredicateContext::new(&game.public, &game.card_set, 0);

    // Owner placed 2nd (and last) worker; all other players still have >= 1 unplaced
    assert!(V02Predicate::WorkerPlacementOrdinal {
        ordinal: WorkerOrdinal::Nth(2),
        scope: OrdinalScope::Owner,
    }
    .eval(&ctx));
    assert!(V02Predicate::WorkerPlacementOrdinal {
        ordinal: WorkerOrdinal::Last,
        scope: OrdinalScope::Owner,
    }
    .eval(&ctx));
    assert!(V02Predicate::HasUnplacedPerson {
        scope: PlayerScope::AllOtherPlayers,
        min: 1,
    }
    .eval(&ctx));
    assert!(!V02Predicate::HasUnplacedPerson {
        scope: PlayerScope::AllPlayers,
        min: 1,
    }
    .eval(&ctx));

    // C157: >= 2 building resource types strictly > all other players
    assert!(V02Predicate::CompareWithOtherPlayers {
        metric: CrossPlayerMetric::BuildingResourceTypes,
        op: CmpOp::Gt,
        scope: OtherPlayerScope::AllOther,
        min_distinct_types: 2,
    }
    .eval(&ctx));
    assert!(!V02Predicate::CompareWithOtherPlayers {
        metric: CrossPlayerMetric::BuildingResourceTypes,
        op: CmpOp::Gt,
        scope: OtherPlayerScope::AllOther,
        min_distinct_types: 3,
    }
    .eval(&ctx));

    // D127: owner has fewer rooms than all other players
    assert!(V02Predicate::CompareWithOtherPlayers {
        metric: CrossPlayerMetric::Rooms,
        op: CmpOp::Lt,
        scope: OtherPlayerScope::AllOther,
        min_distinct_types: 1,
    }
    .eval(&ctx));
}

#[test]
fn field_states_improvements_occupations_and_event_history_predicates() {
    let mut defs = Vec::new();
    let occ1 = CardDefinition {
        id: "OCC1".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let occ2 = CardDefinition {
        id: "OCC2".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    let minor1 = CardDefinition {
        id: "MIN1".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 2)],
        points: 1,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
    };
    defs.push(occ1);
    defs.push(occ2);
    defs.push(minor1.clone());
    let card_set = CardSet { definitions: defs };

    let mut game = Game::new(Config::default());
    game.public.players[0].played_cards = vec!["OCC1".into()];
    game.public.players[1].played_cards = vec!["OCC2".into()];
    game.public.players[0].improvements = vec![Improvement::ClayOven, Improvement::Well];
    game.public.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    game.public.players[0].farm[4].stable = true;
    game.public.players[0].house = House::Clay;
    game.public.players[0].farm[1].tile = Tile::Room; // 3 clay rooms, family=2 -> 1 empty clay room
    game.public.used_by_player = vec![
        BTreeSet::from([Space::Forest, Space::DayLaborer]),
        BTreeSet::new(),
    ];

    let mut ctx = PredicateContext::new(&game.public, &card_set, 0);
    ctx.source_card_id = Some("OCC1");
    ctx.event = PredicateEventMetrics {
        fences_built_this_event: 4,
        rooms_renovated_this_event: 3,
        stables_built_this_turn: 1,
        baby_animals_gained: 2,
        grain_converted_in_bake: 2,
        animal_types_bred: 2,
        farmyard_goods_placed_this_phase: 3,
        renovation_target: Some(House::Stone),
        stable_ordinal_built: Some(4),
        is_last_stable: true,
        sheep_acquired_non_breeding: 1,
        sheep_cooked: 0,
        space_use_counts_this_game: BTreeMap::from([(Space::Forest, 3)]),
        used_space_this_round: BTreeSet::from([Space::Forest]),
    };

    // E111: 0 minor improvements (major improvements excluded!)
    assert_eq!(CountSource::MinorImprovementsInPlay.eval(&ctx), 0);
    // D154/E157: all occupations excluding OCC1 -> 1 (OCC2 on player 1)
    assert_eq!(CountSource::AllOccupationsInPlayExcludingThis.eval(&ctx), 1);
    assert_eq!(CountSource::BakingImprovementsInPlay.eval(&ctx), 1);
    assert_eq!(CountSource::CookingImprovementsInPlay.eval(&ctx), 0);
    assert_eq!(
        CountSource::EmptyRoomsOfHouseType(House::Clay).eval(&ctx),
        1
    );
    assert_eq!(
        CountSource::EmptyRoomsOfHouseType(House::Wood).eval(&ctx),
        0
    );
    assert_eq!(CountSource::UnfencedStables.eval(&ctx), 1);
    assert_eq!(
        CountSource::FieldsByState(FieldStateFilter::Empty).eval(&ctx),
        1
    );
    assert_eq!(
        CountSource::FieldsByState(FieldStateFilter::ExactGoods(1)).eval(&ctx),
        1
    );
    assert_eq!(CountSource::PersonOnAccumulationSpace.eval(&ctx), 1);
    assert_eq!(
        CountSource::SpaceUseCountThisGame(Space::Forest).eval(&ctx),
        3
    );

    assert!(V02Predicate::NoLivestockOnFarm.eval(&ctx));
    assert!(V02Predicate::NoAnimalsInHome.eval(&ctx));
    assert!(V02Predicate::RenovationTargetIs(House::Stone).eval(&ctx));
    assert!(V02Predicate::AnimalTypesBredAtLeast(2).eval(&ctx));
    assert!(V02Predicate::GrainConvertedAtLeast(1).eval(&ctx));
    assert!(V02Predicate::GameHistoryConstraint {
        metric: HistoryMetric::UsedSpaceThisRound(Space::MeetingPlace),
        op: CmpOp::Eq,
        value: 0,
    }
    .eval(&ctx));

    // Improvement filters (C137 baking, D080 clay >= 2)
    let clay_2_filter = ImprovementFilter {
        kind: None,
        cost_includes_good: Some(Good::Clay),
        cost_min_amount: Some(2),
    };
    assert!(major_improvement_matches(
        Improvement::ClayOven,
        &clay_2_filter
    ));
    assert!(!major_improvement_matches(
        Improvement::Well,
        &clay_2_filter
    ));
    assert!(minor_card_matches(&minor1, &clay_2_filter));

    let baking_filter = ImprovementFilter {
        kind: Some(ImprovementFilterKind::Baking),
        ..ImprovementFilter::default()
    };
    assert!(major_improvement_matches(
        Improvement::ClayOven,
        &baking_filter
    ));
    assert!(!major_improvement_matches(
        Improvement::Well,
        &baking_filter
    ));
    let _ = Animal::Sheep;
}
