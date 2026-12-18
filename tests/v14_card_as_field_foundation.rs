use agricola_re_ai::card_field::{
    harvest_card_fields, register_card_field, remove_from_card_field, resow_card_field_free,
    sow_card_field, validate_card_fields, CardFieldCrop, CardFieldHookTrigger, CardFieldPlanting,
    CardFieldRemovalCause, CardFieldSpec, SowHarvestLike,
};
use agricola_re_ai::model::{Config, Crop, Game, Good, Observation, Player, Space};
use agricola_re_ai::policy::{play_to_end, GreedyPolicy, SimpleDetails, SpacePolicy};
use agricola_re_ai::score::{score, standings_with_cards};
use rand_chacha::ChaCha8Rng;

#[test]
fn vegetable_only_card_field_sows_harvests_and_triggers_hooks() {
    let mut p = Player::new(0, 2);
    p.supply.grain = 2;
    p.supply.vegetable = 2;
    register_card_field(&mut p, CardFieldSpec::vegetable_only("C070")).unwrap();

    // Disallowed crop is rejected; allowed vegetable places 2 goods (costs 1).
    assert!(sow_card_field(&mut p, "C070", 0, CardFieldCrop::Grain, false).is_err());
    sow_card_field(&mut p, "C070", 0, CardFieldCrop::Vegetable, false).unwrap();
    assert_eq!(p.supply.vegetable, 1);
    assert_eq!(p.total_crop(Crop::Vegetable), 3); // 1 in supply + 2 on C070
    assert_eq!(p.total_card_field_goods(), 2);

    // First harvest yields 1 vegetable, slot still has 1 remaining (not last good).
    let ev1 = harvest_card_fields(&mut p);
    assert_eq!(ev1.len(), 1);
    assert_eq!(ev1[0].card_id, "C070");
    assert_eq!(ev1[0].good, Good::Vegetable);
    assert!(!ev1[0].removed_last_good);
    assert!(CardFieldHookTrigger::OnCardFieldHarvest.matches_harvest_event("C070", &ev1[0]));
    assert!(
        !CardFieldHookTrigger::OnCardFieldLastGoodRemoved.matches_harvest_event("C070", &ev1[0])
    );
    assert_eq!(p.supply.vegetable, 2);

    // Second harvest removes the last vegetable and empties the slot.
    let ev2 = harvest_card_fields(&mut p);
    assert_eq!(ev2.len(), 1);
    assert!(ev2[0].removed_last_good);
    assert!(CardFieldHookTrigger::OnCardFieldHarvest.matches_harvest_event("C070", &ev2[0]));
    assert!(CardFieldHookTrigger::OnCardFieldLastGoodRemoved.matches_harvest_event("C070", &ev2[0]));
    assert_eq!(p.supply.vegetable, 3);
    assert_eq!(p.card_fields[0].sown_slots(), 0);
    assert_eq!(p.card_fields[0].empty_slots(), 1);
}

#[test]
fn wood_field_counts_as_two_fields_without_blocking_first_farmyard_plow() {
    let mut p = Player::new(0, 2);
    p.supply.wood = 2;
    let base_unused = score(&p).categories["unused"];

    // D075 樹木畑: counts_as_fields = 2, plants_as_fields = 2, wood sown like grain (3 placed).
    register_card_field(&mut p, CardFieldSpec::wood_like_grain("D075", 2, 2)).unwrap();
    assert_eq!(p.farm_fields(), 0);
    assert_eq!(p.card_field_count(), 2);
    assert_eq!(p.fields(), 2);
    assert_eq!(score(&p).categories["fields"], -1); // No farmyard tiles yet.
    assert_eq!(score(&p).categories["unused"], base_unused);

    // Having only a virtual card field must NOT block plowing the first physical farm field.
    p.plow_field().expect("first farmyard plow must succeed");
    assert_eq!(p.farm_fields(), 1);
    assert_eq!(p.fields(), 3);
    assert_eq!(score(&p).categories["fields"], -1);
    p.plow_field().expect("second farmyard plow must succeed");
    assert_eq!(p.farm_fields(), 2);
    assert_eq!(p.fields(), 4);
    assert_eq!(score(&p).categories["fields"], 1);

    // Sow wood onto both virtual slots (like grain -> 3 wood per slot).
    sow_card_field(&mut p, "D075", 0, CardFieldCrop::Wood, false).unwrap();
    sow_card_field(&mut p, "D075", 1, CardFieldCrop::Wood, false).unwrap();
    assert_eq!(p.supply.wood, 0);
    assert_eq!(p.total_card_field_goods(), 6);
    // Wood on a card field never inflates grain/vegetable scoring totals.
    assert_eq!(p.total_crop(Crop::Grain), 0);
    assert_eq!(p.total_crop(Crop::Vegetable), 0);

    let ev = harvest_card_fields(&mut p);
    assert_eq!(ev.len(), 2);
    assert_eq!(p.supply.wood, 2);
    assert_eq!(p.total_card_field_goods(), 4);
}

#[test]
fn real_match_standings_exclude_card_fields_but_keep_their_crops() {
    struct NoPlow;
    impl SpacePolicy for NoPlow {
        fn select(
            &self,
            obs: &Observation,
            legal: &[Space],
            rng: &mut ChaCha8Rng,
        ) -> Option<Space> {
            let legal: Vec<_> = legal
                .iter()
                .copied()
                .filter(|s| !matches!(s, Space::Farmland | Space::Cultivation))
                .collect();
            GreedyPolicy.select(obs, &legal, rng)
        }
    }

    let mut game = Game::new(Config {
        players: 2,
        seed: 17,
        additional_action_space_enabled: false,
    });
    let p = &mut game.public.players[0];
    // The virtual zones are fixture setup only. Every match turn uses the engine.
    register_card_field(p, CardFieldSpec::standard("grain-field")).unwrap();
    register_card_field(p, CardFieldSpec::vegetable_only("vegetable-field")).unwrap();
    resow_card_field_free(p, "grain-field", 0, CardFieldCrop::Grain).unwrap();
    resow_card_field_free(p, "vegetable-field", 0, CardFieldCrop::Vegetable).unwrap();
    let planted = score(p);
    assert_eq!(planted.categories["grain"], 1);
    assert_eq!(planted.categories["vegetables"], 2);
    assert_eq!(p.fields(), 2);
    assert_eq!(game.public.players[1].fields(), 0);

    play_to_end(&mut game, &NoPlow, &SimpleDetails).unwrap();
    assert!(game.public.finished);
    assert_eq!(game.public.round, 14);
    game.validate().unwrap();

    let p = &game.public.players[0];
    assert_eq!(p.farm_fields(), 0);
    assert_eq!(p.fields(), 2);
    let standings = standings_with_cards(&game.public.players, &game.card_set);
    assert_eq!(standings.scores[0].categories["fields"], -1);
    assert_eq!(standings.scores[1].categories["fields"], -1);
}

#[test]
fn c017_requires_exactly_three_physical_tiles_after_real_plowing() {
    use agricola_re_ai::cards::{can_play, card_set_for_game, CardKind};
    use agricola_re_ai::engine::{Action, Detail};
    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["C017".into()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut choices = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C017");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                choices
                    .by_ref()
                    .take(7 - usize::from(seat == 0 && kind == CardKind::MinorImprovement))
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 17,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    // Set up the virtual field only. Every physical field below is plowed
    // by a real worker action, and C017 is played from the regular hand.
    register_card_field(
        &mut game.public.players[0],
        CardFieldSpec::standard("declared-field"),
    )
    .unwrap();

    let advance_to_owner = |game: &mut Game, round: u8| {
        while game.public.round < round || game.public.active_player != 0 {
            let legal = game.legal_spaces();
            let space = [
                Space::Fishing,
                Space::DayLaborer,
                Space::Forest,
                Space::GrainSeeds,
            ]
            .into_iter()
            .find(|space| legal.contains(space))
            .unwrap();
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
    };
    let play_c017 = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "C017".into(),
        },
    };
    let offered = |game: &Game| {
        can_play(
            &game.card_set,
            game.card_set.definition("C017").unwrap(),
            &game.public.players[0],
            game.public.round,
            0,
        )
    };
    for (round, cell) in [(1, 2), (2, 3)] {
        advance_to_owner(&mut game, round);
        game.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell },
        })
        .unwrap();
    }
    advance_to_owner(&mut game, 3);
    assert_eq!(game.public.players[0].farm_fields(), 2);
    assert_eq!(game.public.players[0].fields(), 3);
    let mut two = game.clone();
    let before = two.state_hash();
    let two_result = (
        offered(&two),
        two.apply(play_c017.clone()).is_ok(),
        two.state_hash() == before,
    );

    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell: 4 },
    })
    .unwrap();
    advance_to_owner(&mut game, 4);
    assert_eq!(game.public.players[0].farm_fields(), 3);
    assert_eq!(game.public.players[0].fields(), 4);
    let three_result = (offered(&game), game.apply(play_c017).is_ok());
    assert_eq!(
        (two_result, three_result),
        ((false, false, true), (true, true))
    );
    assert_eq!(game.public.players[0].farm_fields(), 4);
}

#[test]
fn rock_garden_counts_as_one_field_but_plants_as_three_stone_slots() {
    let mut p = Player::new(0, 2);
    p.supply.stone = 3;

    // E080 石の庭: counts_as_fields = 1, plants_as_fields = 3, stone sown like vegetable (2 placed).
    register_card_field(&mut p, CardFieldSpec::stone_like_vegetable("E080", 1, 3)).unwrap();
    assert_eq!(p.fields(), 1);
    assert_eq!(p.card_fields[0].plants_as_fields(), 3);

    for slot in 0..3 {
        sow_card_field(&mut p, "E080", slot, CardFieldCrop::Stone, false).unwrap();
    }
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.total_card_field_goods(), 6);

    // Two harvests clear all 3 slots and yield 6 stone total.
    let ev1 = harvest_card_fields(&mut p);
    assert_eq!(ev1.len(), 3);
    assert!(ev1.iter().all(|e| !e.removed_last_good));
    let ev2 = harvest_card_fields(&mut p);
    assert_eq!(ev2.len(), 3);
    assert!(ev2.iter().all(|e| e.removed_last_good));
    assert_eq!(p.supply.stone, 6);
    assert_eq!(p.total_card_field_goods(), 0);
}

#[test]
fn crop_rotation_non_harvest_last_removal_and_free_resow() {
    let mut p = Player::new(0, 2);
    p.supply.grain = 1;
    register_card_field(&mut p, CardFieldSpec::standard("E070")).unwrap();
    sow_card_field(&mut p, "E070", 0, CardFieldCrop::Grain, false).unwrap();

    // Remove 2 via card effect -> still 1 left, not last good.
    let r1 =
        remove_from_card_field(&mut p, "E070", 0, 2, CardFieldRemovalCause::CardEffect).unwrap();
    assert!(!r1.removed_last_good);
    assert!(!CardFieldHookTrigger::OnCardFieldHarvest.matches_removal_event("E070", &r1));
    assert!(!CardFieldHookTrigger::OnCardFieldLastGoodRemoved.matches_removal_event("E070", &r1));

    // Remove final 1 via card effect -> triggers OnCardFieldLastGoodRemoved (not Harvest).
    let r2 =
        remove_from_card_field(&mut p, "E070", 0, 1, CardFieldRemovalCause::CardEffect).unwrap();
    assert!(r2.removed_last_good);
    assert!(!CardFieldHookTrigger::OnCardFieldHarvest.matches_removal_event("E070", &r2));
    assert!(CardFieldHookTrigger::OnCardFieldLastGoodRemoved.matches_removal_event("E070", &r2));

    // Auto-resow opposite standard crop (Vegetable) without charging player supply.
    let opposite = r2.crop.opposite_standard_crop().unwrap();
    assert_eq!(opposite, CardFieldCrop::Vegetable);
    resow_card_field_free(&mut p, "E070", 0, opposite).unwrap();
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.total_crop(Crop::Vegetable), 2);
}

#[test]
fn empty_card_fields_preserve_v5_state_hash_and_validation_catches_tampering() {
    let game = Game::new(Config::default());
    let json = serde_json::to_string(&game.public.players[0]).unwrap();
    assert!(
        !json.contains("\"card_fields\""),
        "empty card_fields must be omitted from JSON for LOG_VERSION=5 compatibility"
    );
    let _hash = game.state_hash();
    game.validate().unwrap();

    // Duplicate registration is rejected.
    let mut p = Player::new(0, 2);
    register_card_field(&mut p, CardFieldSpec::standard("E072")).unwrap();
    assert!(register_card_field(&mut p, CardFieldSpec::standard("E072")).is_err());

    // Invalid spec (is_farmyard_tile = true or StandardCrop with Wood) is rejected.
    let mut bad_spec = CardFieldSpec::standard("BAD1");
    bad_spec.is_farmyard_tile = true;
    assert!(register_card_field(&mut p, bad_spec).is_err());

    let bad_wood = CardFieldSpec {
        card_id: "BAD2".into(),
        counts_as_fields: 1,
        plants_as_fields: 1,
        allowed_crops: vec![CardFieldCrop::Wood],
        sow_harvest_like: SowHarvestLike::StandardCrop,
        is_farmyard_tile: false,
    };
    assert!(register_card_field(&mut p, bad_wood).is_err());

    // Tampered slot with remaining == 0 fails validate_card_fields.
    p.card_fields[0].slots[0] = Some(CardFieldPlanting {
        crop: CardFieldCrop::Grain,
        remaining: 0,
    });
    assert!(validate_card_fields(&p).is_err());
}

#[test]
fn save_load_requires_card_fields_to_match_the_recorded_game() {
    use agricola_re_ai::engine::{Action, Detail};
    use agricola_re_ai::model::Space;

    let mut game = Game::new(Config::default());
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    let honest = game.save_json().unwrap();
    assert_eq!(
        Game::load_json(&honest).unwrap().save_json().unwrap(),
        honest
    );

    for seat in 0..game.public.players.len() {
        for planted in [false, true] {
            let mut inconsistent = game.clone();
            let player = &mut inconsistent.public.players[seat];
            register_card_field(player, CardFieldSpec::vegetable_only("C070")).unwrap();
            if planted {
                player.card_fields[0].slots[0] = Some(CardFieldPlanting {
                    crop: CardFieldCrop::Vegetable,
                    remaining: 2,
                });
            }
            validate_card_fields(player).unwrap();
            let saved = inconsistent.save_json().unwrap();
            let Err(error) = Game::load_json(&saved) else {
                panic!("a structurally valid field without a recorded action must not load");
            };
            assert!(
                error.contains("card fields differ from logged action replay"),
                "{error}"
            );
        }
    }
}
