//! V09 future round-space reservation extensions and implemented cards
//! (C078, C118, D091, D111, E120), including save/load and replay integrity.

use agricola_re_ai::cards::{
    verified_band_c_cards, verified_band_d_cards, verified_band_e_cards, verified_basic_card_set,
    CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination, RoundSpaceTargets,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{
    Animal, Config, Game, Good, House, Pasture, Player, RoundCard, RoundSpacePayload, Space, Tile,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

fn v09_card_definitions() -> Vec<CardDefinition> {
    let mut cards = verified_band_c_cards();
    cards.extend(verified_band_d_cards());
    cards.extend(verified_band_e_cards());
    cards
        .into_iter()
        .filter(|card| matches!(card.id.as_str(), "C078" | "C118" | "D091" | "D111" | "E120"))
        .collect()
}

fn game_with_card(
    card_id: &str,
    seed: u64,
    extra: Vec<CardDefinition>,
) -> (Game, Vec<Vec<String>>) {
    let mut definitions = verified_basic_card_set(2)
        .expect("basic set")
        .definitions
        .into_iter()
        .filter(|c| c.id != card_id && !extra.iter().any(|e| e.id == c.id))
        .collect::<Vec<_>>();
    definitions.extend(v09_card_definitions());
    definitions.extend(extra);
    let card_set = CardSet { definitions };
    let target_kind = card_set
        .definitions
        .iter()
        .find(|c| c.id == card_id)
        .expect("target card must exist in card set")
        .kind;
    let occupations: Vec<String> = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && c.id != card_id)
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = card_set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && c.id != card_id)
        .map(|c| c.id.clone())
        .collect();
    let mut hands = vec![Vec::new(), Vec::new()];
    match target_kind {
        CardKind::Occupation => {
            hands[0].push(card_id.to_owned());
            hands[0].extend(occupations[..6].iter().cloned());
            hands[1].extend(occupations[6..13].iter().cloned());
            hands[0].extend(minors[..7].iter().cloned());
            hands[1].extend(minors[7..14].iter().cloned());
        }
        CardKind::MinorImprovement => {
            hands[0].extend(occupations[..7].iter().cloned());
            hands[1].extend(occupations[7..14].iter().cloned());
            hands[0].push(card_id.to_owned());
            hands[0].extend(minors[..6].iter().cloned());
            hands[1].extend(minors[6..13].iter().cloned());
        }
    }
    let config = Config {
        players: 2,
        seed,
        additional_action_space_enabled: false,
    };
    let game = Game::with_cards_and_hands_with_start_player(config, card_set, hands.clone(), 0)
        .expect("game must build");
    (game, hands)
}

fn apply(game: &mut Game, space: Space, detail: Detail) {
    game.apply(Action { space, detail })
        .unwrap_or_else(|e| panic!("apply({space:?}) failed: {e}"));
}

fn none() -> Detail {
    Detail::None
}

fn play_occ(card_id: &str) -> Detail {
    Detail::PlayOccupation {
        card_id: card_id.to_owned(),
    }
}

fn play_minor(card_id: &str) -> Detail {
    Detail::PlayMinor {
        card_id: card_id.to_owned(),
    }
}

fn filler_round(game: &mut Game) {
    for space in [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::GrainSeeds,
    ] {
        apply(game, space, none());
    }
}

fn scheduled_rounds(player: &Player, card_id: &str) -> Vec<u8> {
    player
        .round_space_deliveries
        .iter()
        .filter_map(|(&r, entries)| entries.iter().any(|e| e.card_id == card_id).then_some(r))
        .collect()
}

#[test]
fn round_space_targets_resolve_all_v09_variations() {
    let mut player = Player::new(0, 0);
    player.supply.wood = 4;
    player.pastures.push(Pasture {
        id: 0,
        cells: vec![1, 2],
        animal: Some(Animal::Sheep),
        quantity: 3,
    });

    // NextRounds with round > 14 truncation
    assert_eq!(
        RoundSpaceTargets::NextRounds(5).resolve(1, &player),
        vec![Some(2), Some(3), Some(4), Some(5), Some(6)]
    );
    assert_eq!(
        RoundSpaceTargets::NextRounds(5).resolve(12, &player),
        vec![Some(13), Some(14), None, None, None]
    );

    // AllRemaining
    assert_eq!(
        RoundSpaceTargets::AllRemaining.resolve(11, &player),
        vec![Some(12), Some(13), Some(14)]
    );
    assert_eq!(RoundSpaceTargets::AllRemaining.resolve(14, &player), vec![]);

    // NextFromSet (D067 pattern: next 3 among [4, 7, 9, 11, 13, 14])
    let d067 = RoundSpaceTargets::NextFromSet {
        rounds: vec![4, 7, 9, 11, 13, 14],
        count: 3,
    };
    assert_eq!(d067.resolve(1, &player), vec![Some(4), Some(7), Some(9)]);
    assert_eq!(d067.resolve(7, &player), vec![Some(9), Some(11), Some(13)]);
    assert_eq!(d067.resolve(11, &player), vec![Some(13), Some(14)]);
    assert_eq!(d067.resolve(14, &player), vec![]);

    // Absolute remaining (C065 pattern: remaining of [8, 10, 12])
    let c065 = RoundSpaceTargets::Absolute(vec![8, 10, 12]);
    assert_eq!(c065.resolve(5, &player), vec![Some(8), Some(10), Some(12)]);
    assert_eq!(c065.resolve(8, &player), vec![None, Some(10), Some(12)]);
    assert_eq!(c065.resolve(12, &player), vec![None, None, None]);

    // PerGoodInStock (D044 pattern: up to wood in stock, clamped at 14)
    assert_eq!(
        RoundSpaceTargets::PerGoodInStock(Good::Wood).resolve(12, &player),
        vec![Some(13), Some(14), None, None]
    );

    // PerAnimalOwned (D045 pattern: up to sheep owned, clamped at 14)
    assert_eq!(
        RoundSpaceTargets::PerAnimalOwned(Animal::Sheep).resolve(10, &player),
        vec![Some(11), Some(12), Some(13)]
    );
    assert_eq!(
        RoundSpaceTargets::PerAnimalOwned(Animal::Cattle).resolve(10, &player),
        vec![]
    );
}

#[test]
fn c078_reed_hatted_toad_schedules_offsets_and_drops_past_14() {
    let (mut game, _hands) = game_with_card("C078", 1, vec![]);
    // Round 1 play: offsets +5/+7/+9/+11/+13 -> rounds 6, 8, 10, 12, 14.
    game.public.players[0].supply.food = 1;
    apply(&mut game, Space::MeetingPlace, play_minor("C078"));
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "C078"),
        vec![6, 8, 10, 12, 14]
    );

    // Finish round 1 and advance through round 6 start.
    apply(&mut game, Space::Forest, none());
    apply(&mut game, Space::ClayPit, none());
    apply(&mut game, Space::GrainSeeds, none());
    assert_eq!(game.public.round, 2);

    // Give enough food so harvest after round 4 doesn't interfere.
    game.public.players[0].supply.food = 20;
    game.public.players[1].supply.food = 20;
    let reed_before = game.public.players[0].supply.reed;
    // Rounds 2..=5
    for _ in 2..=5 {
        // Use non-reed spaces for seat 0 to keep reed delta isolated.
        apply(&mut game, Space::Forest, none());
        apply(&mut game, Space::ReedBank, none());
        apply(&mut game, Space::ClayPit, none());
        apply(&mut game, Space::GrainSeeds, none());
    }
    assert_eq!(game.public.round, 6);
    assert_eq!(
        game.public.players[0].supply.reed,
        reed_before + 1,
        "C078 must deliver 1 reed at start of round 6"
    );
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "C078"),
        vec![8, 10, 12, 14]
    );

    // Late play in round 6: offsets +5/+7/+9/+11/+13 -> only 11 and 13 survive (15, 17, 19 dropped).
    let (mut late, _hands) = game_with_card("C078", 2, vec![]);
    late.public.players[0].supply.food = 20;
    late.public.players[1].supply.food = 20;
    for _ in 1..6 {
        filler_round(&mut late);
    }
    assert_eq!(late.public.round, 6);
    apply(&mut late, Space::MeetingPlace, play_minor("C078"));
    assert_eq!(
        scheduled_rounds(&late.public.players[0], "C078"),
        vec![11, 13]
    );
}

#[test]
fn c118_wood_collector_schedules_next_5_rounds_and_truncates_at_14() {
    let (mut game, _hands) = game_with_card("C118", 3, vec![]);
    apply(&mut game, Space::Lessons, play_occ("C118"));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "C118"),
        vec![2, 3, 4, 5, 6]
    );
    let wood_before = game.public.players[0].supply.wood;
    // Finish round 1 without seat 0 taking wood.
    apply(&mut game, Space::Forest, none());
    apply(&mut game, Space::ClayPit, none());
    apply(&mut game, Space::ReedBank, none());
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 1,
        "C118 must deliver 1 wood at start of round 2"
    );
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "C118"),
        vec![3, 4, 5, 6]
    );

    // Late play in round 12: only rounds 13 and 14 are scheduled.
    let (mut late, _hands) = game_with_card("C118", 4, vec![]);
    late.public.players[0].supply.food = 50;
    late.public.players[1].supply.food = 50;
    for _ in 1..12 {
        filler_round(&mut late);
    }
    assert_eq!(late.public.round, 12);
    apply(&mut late, Space::Lessons, play_occ("C118"));
    assert_eq!(
        scheduled_rounds(&late.public.players[0], "C118"),
        vec![13, 14]
    );
}

#[test]
fn d091_plowman_schedules_field_tiles_and_survives_save_load_and_replay() {
    let (mut game, hands) = game_with_card("D091", 5, vec![]);

    // Play D091 in round 1 -> field tiles on rounds 5, 8, 11.
    apply(&mut game, Space::Lessons, play_occ("D091"));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "D091"),
        vec![5, 8, 11]
    );

    // Finish round 1 and advance through rounds 2..4, taking DayLaborer/Fishing
    // so seat 0 has >= 1 food left after round 4 harvest (without mutating state).
    apply(&mut game, Space::Forest, none());
    apply(&mut game, Space::DayLaborer, none());
    apply(&mut game, Space::ClayPit, none());
    for _ in 2..=3 {
        apply(&mut game, Space::DayLaborer, none());
        apply(&mut game, Space::Fishing, none());
        apply(&mut game, Space::Forest, none());
        apply(&mut game, Space::ClayPit, none());
    }
    assert_eq!(game.public.round, 4);
    apply(&mut game, Space::DayLaborer, none());
    apply(&mut game, Space::Fishing, none());
    apply(&mut game, Space::Forest, none());

    // Final worker of round 4 advances to round 5 and pauses on D091's Plow offer.
    let paused = game
        .apply_with_decisions(Action {
            space: Space::GrainSeeds,
            detail: none(),
        })
        .unwrap();
    assert!(matches!(
        paused,
        Transition::Paused(ref p) if matches!(p.kind, PendingKind::RoundSpace { round: 5, .. })
    ));
    assert_eq!(game.public.round, 5);

    // Save/load round-trip while paused.
    let saved = game.save_json().unwrap();
    let mut loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(loaded.pending(), game.pending());

    let food_before = loaded.public.players[0].supply.food;
    let fields_before = loaded.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();

    // Accept the plow offer for 1 food on cell 1.
    let res = loaded
        .resolve_pending_and_resume(PendingResolution::RoundSpace {
            entry: 0,
            detail: Some(Detail::Plow { cell: 1 }),
        })
        .unwrap();
    assert!(matches!(res, Transition::Completed));
    assert_eq!(loaded.public.players[0].supply.food, food_before - 1);
    let fields_after = loaded.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();
    assert_eq!(fields_after, fields_before + 1);
    assert_eq!(
        scheduled_rounds(&loaded.public.players[0], "D091"),
        vec![8, 11]
    );

    // Replay from scratch matches loaded state hash.
    let replay = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        Some(hands),
        Some(0),
        &loaded.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), loaded.state_hash());
}

#[test]
fn d111_interior_decorator_stacks_food_across_renovations() {
    let (mut game, _hands) = game_with_card("D111", 6, vec![]);
    game.public.players[0].supply.food = 30;
    game.public.players[1].supply.food = 30;
    // Resources for Wood->Clay (2 clay, 1 reed) and Clay->Stone (2 stone, 1 reed).
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.stone = 2;
    game.public.players[0].supply.reed = 2;

    // Round 1: play D111.
    apply(&mut game, Space::Lessons, play_occ("D111"));
    apply(&mut game, Space::Forest, none());
    apply(&mut game, Space::ClayPit, none());
    apply(&mut game, Space::ReedBank, none());

    // Advance until HouseRedevelopment is revealed (stage 2: rounds 5..=7).
    while !game
        .public
        .revealed
        .contains(&RoundCard::HouseRedevelopment)
    {
        filler_round(&mut game);
    }
    let r_first = game.public.round;
    assert!(r_first <= 7, "HouseRedevelopment must reveal by round 7");

    // First renovation: Wood -> Clay -> schedules 1 food on r_first+1..=r_first+6.
    apply(
        &mut game,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(game.public.players[0].house, House::Clay);
    let expected_first: Vec<u8> = ((r_first + 1)..=(r_first + 6).min(14)).collect();
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "D111"),
        expected_first
    );
    let food_before_next = game.public.players[0].supply.food;
    apply(&mut game, Space::Forest, none());
    apply(&mut game, Space::ClayPit, none());
    apply(&mut game, Space::ReedBank, none());
    // If r_first was round 7, harvest consumed 4 food before round 8 start.
    let harvest_cost = if r_first == 7 { 4 } else { 0 };
    assert_eq!(game.public.round, r_first + 1);
    assert_eq!(
        game.public.players[0].supply.food,
        food_before_next - harvest_cost + 1,
        "D111 must deliver 1 food at start of round {}",
        r_first + 1
    );

    // Second renovation on r_first + 1: Clay -> Stone -> stacks 1 food on r_first+2..=r_first+7.
    let r_second = game.public.round;
    apply(
        &mut game,
        Space::HouseRedevelopment,
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    );
    assert_eq!(game.public.players[0].house, House::Stone);
    let overlap_round = r_second + 1;
    let stacked_count = game.public.players[0]
        .round_space_deliveries
        .get(&overlap_round)
        .map(|v| v.iter().filter(|e| e.card_id == "D111").count())
        .unwrap_or(0);
    assert_eq!(
        stacked_count, 2,
        "overlapping renovations must stack 2 deliveries on round {overlap_round}"
    );

    let food_before_overlap = game.public.players[0].supply.food;
    apply(&mut game, Space::Forest, none());
    apply(&mut game, Space::ClayPit, none());
    apply(&mut game, Space::ReedBank, none());
    let harvest_cost2 = if r_second == 7 { 4 } else { 0 };
    assert_eq!(game.public.round, overlap_round);
    assert_eq!(
        game.public.players[0].supply.food,
        food_before_overlap - harvest_cost2 + 2,
        "D111 must deliver 2 stacked food at start of round {overlap_round}"
    );
}

#[test]
fn e120_scrap_collector_alternates_wood_and_clay_and_survives_save_load() {
    let (mut game, hands) = game_with_card("E120", 7, vec![]);

    // Play E120 in round 1 -> alternating Wood/Clay on rounds 2..=7.
    apply(&mut game, Space::Lessons, play_occ("E120"));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "E120"),
        vec![2, 3, 4, 5, 6, 7]
    );
    let expected = [
        (2, Good::Wood),
        (3, Good::Clay),
        (4, Good::Wood),
        (5, Good::Clay),
        (6, Good::Wood),
        (7, Good::Clay),
    ];
    for (r, good) in expected {
        let entries = game.public.players[0]
            .round_space_deliveries
            .get(&r)
            .unwrap();
        assert_eq!(
            entries[0].payload,
            RoundSpacePayload::Good { good, amount: 1 }
        );
    }

    // Save/load round-trip preserves scheduled alternating deliveries.
    let saved = game.save_json().unwrap();
    let mut loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.state_hash(), game.state_hash());

    let wood_r1 = loaded.public.players[0].supply.wood;
    let clay_r1 = loaded.public.players[0].supply.clay;

    // Finish round 1 without seat 0 taking wood/clay -> round 2 start gives +1 Wood.
    apply(&mut loaded, Space::Forest, none());
    apply(&mut loaded, Space::GrainSeeds, none());
    apply(&mut loaded, Space::ClayPit, none());
    assert_eq!(loaded.public.round, 2);
    assert_eq!(loaded.public.players[0].supply.wood, wood_r1 + 1);
    assert_eq!(loaded.public.players[0].supply.clay, clay_r1);

    // Finish round 2 without seat 0 taking wood/clay -> round 3 start gives +1 Clay.
    apply(&mut loaded, Space::GrainSeeds, none());
    apply(&mut loaded, Space::Forest, none());
    apply(&mut loaded, Space::ReedBank, none());
    apply(&mut loaded, Space::ClayPit, none());
    assert_eq!(loaded.public.round, 3);
    assert_eq!(loaded.public.players[0].supply.wood, wood_r1 + 1);
    assert_eq!(loaded.public.players[0].supply.clay, clay_r1 + 1);

    // Replay matches loaded state hash.
    let replay = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        Some(hands),
        Some(0),
        &loaded.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), loaded.state_hash());

    // Late play in round 11 -> rounds 12 (Wood), 13 (Clay), 14 (Wood) only.
    let (mut late, _hands) = game_with_card("E120", 8, vec![]);
    late.public.players[0].supply.food = 50;
    late.public.players[1].supply.food = 50;
    for _ in 1..11 {
        filler_round(&mut late);
    }
    assert_eq!(late.public.round, 11);
    apply(&mut late, Space::Lessons, play_occ("E120"));
    assert_eq!(
        scheduled_rounds(&late.public.players[0], "E120"),
        vec![12, 13, 14]
    );
    assert_eq!(
        late.public.players[0].round_space_deliveries[&12][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1
        }
    );
    assert_eq!(
        late.public.players[0].round_space_deliveries[&13][0].payload,
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1
        }
    );
    assert_eq!(
        late.public.players[0].round_space_deliveries[&14][0].payload,
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount: 1
        }
    );
}

#[test]
fn alternating_all_remaining_with_animals_delivers_and_survives_save_load() {
    // Fixture verifying AllRemaining + repeat_payloads + RoundSpacePayload::Animal
    // (the D040/D041/C166 engine capability).
    let fixture = CardDefinition {
        use_limit: None,
        id: "FIXTURE_V09_ANIMAL".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::AllRemaining,
                payloads: vec![
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1,
                    },
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1,
                    },
                ],
                action: None,
                from_supply: false,
                repeat_payloads: true,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    };

    let (mut game, hands) = game_with_card("FIXTURE_V09_ANIMAL", 9, vec![fixture]);

    apply(&mut game, Space::Lessons, play_occ("FIXTURE_V09_ANIMAL"));
    assert_eq!(
        scheduled_rounds(&game.public.players[0], "FIXTURE_V09_ANIMAL"),
        (2..=14).collect::<Vec<u8>>()
    );
    assert_eq!(
        game.public.players[0].round_space_deliveries[&2][0].payload,
        RoundSpacePayload::Good {
            good: Good::Clay,
            amount: 1
        }
    );
    assert_eq!(
        game.public.players[0].round_space_deliveries[&3][0].payload,
        RoundSpacePayload::Animal {
            animal: Animal::Boar,
            amount: 1
        }
    );

    // Save/load round-trip with Animal payload in round_space_deliveries.
    let saved = game.save_json().unwrap();
    let mut loaded = Game::load_json(&saved).unwrap();
    assert_eq!(loaded.state_hash(), game.state_hash());

    let clay_before = loaded.public.players[0].supply.clay;
    apply(&mut loaded, Space::Forest, none());
    apply(&mut loaded, Space::GrainSeeds, none());
    apply(&mut loaded, Space::ClayPit, none());
    assert_eq!(loaded.public.round, 2);
    assert_eq!(loaded.public.players[0].supply.clay, clay_before + 1);
    assert_eq!(loaded.public.players[0].animal_count(Animal::Boar), 0);

    // Advance to round 3 -> receives 1 Boar into pasture!
    apply(&mut loaded, Space::GrainSeeds, none());
    apply(&mut loaded, Space::Forest, none());
    apply(&mut loaded, Space::ReedBank, none());
    apply(&mut loaded, Space::ClayPit, none());
    assert_eq!(loaded.public.round, 3);
    assert_eq!(loaded.public.players[0].animal_count(Animal::Boar), 1);

    let replay = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        Some(hands),
        Some(0),
        &loaded.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), loaded.state_hash());
}
